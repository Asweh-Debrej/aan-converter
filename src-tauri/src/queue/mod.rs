//! Concurrent job queue with cancellation.
//!
//! - Submission inserts a row in `jobs` (status: queued) and queues an async
//!   task gated by a `Semaphore` (max in-flight = CPU-count, configurable).
//! - The task picks a converter from the registry, spawns it, and forwards
//!   progress events to the frontend through `app.emit`.
//! - Cancellation: each job owns a `CancellationToken`. `cancel_job` triggers
//!   it; converters cooperatively bail out.
//!
//! State is intentionally local to this module. Higher layers see commands
//! only, not the queue internals.

use std::sync::Arc;

use dashmap::DashMap;
use serde::Serialize;
use sqlx::SqlitePool;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, Semaphore};
use tokio_util::sync::CancellationToken;
use tracing::{error, info};

use crate::converters::{
    ConversionError, ConversionOutput, JobKind, JobSpec, Progress, ProgressSink, Registry,
};
use crate::db::history::{self, JobStatus};

const PROGRESS_EVENT: &str = "job://progress";
const STATUS_EVENT: &str = "job://status";

/// Emitted alongside progress events so the UI doesn't have to refetch.
#[derive(Debug, Clone, Serialize)]
pub struct StatusEvent {
    pub job_id: String,
    pub status: String,
    pub error: Option<String>,
}

pub struct JobQueue {
    pool: SqlitePool,
    registry: Arc<Registry>,
    app: AppHandle,
    semaphore: Arc<Semaphore>,
    cancels: Arc<DashMap<String, CancellationToken>>,
}

impl JobQueue {
    pub fn new(pool: SqlitePool, registry: Arc<Registry>, app: AppHandle) -> Self {
        let concurrency = std::thread::available_parallelism()
            .map(|n| n.get().clamp(2, 8))
            .unwrap_or(4);
        Self::new_with_concurrency(pool, registry, app, concurrency)
    }

    /// Create a queue with an explicit worker concurrency limit (1–32).
    /// Use this when the user has configured a custom value via settings.
    pub fn new_with_concurrency(
        pool: SqlitePool,
        registry: Arc<Registry>,
        app: AppHandle,
        concurrency: usize,
    ) -> Self {
        let concurrency = concurrency.clamp(1, 32);
        Self {
            pool,
            registry,
            app,
            semaphore: Arc::new(Semaphore::new(concurrency)),
            cancels: Arc::new(DashMap::new()),
        }
    }

    /// Persist a job, register cancellation, and spawn a worker.
    pub async fn submit(&self, spec: JobSpec, preset_id: Option<String>) -> Result<String, String> {
        let id = spec.id.clone();
        let input = spec.input_path.to_string_lossy().to_string();
        let output = spec.output_path.to_string_lossy().to_string();
        let extra_json = if spec.extra_inputs.is_empty() {
            None
        } else {
            let paths: Vec<_> = spec.extra_inputs.iter().map(|p| p.to_string_lossy().to_string()).collect();
            Some(serde_json::to_string(&paths).unwrap_or_default())
        };

        history::insert(
            &self.pool, &id, spec.kind, &input, &output, preset_id.as_deref(),
            spec.output_is_dir, extra_json.as_deref(),
        )
        .await
        .map_err(|e| format!("db insert: {e}"))?;

        let cancel = CancellationToken::new();
        self.cancels.insert(id.clone(), cancel.clone());

        let pool = self.pool.clone();
        let registry = self.registry.clone();
        let app = self.app.clone();
        let semaphore = self.semaphore.clone();
        let cancels = self.cancels.clone();

        tokio::spawn(async move {
            let _permit = semaphore.acquire_owned().await.expect("semaphore alive");

            if cancel.is_cancelled() {
                let _ = history::set_status(&pool, &spec.id, JobStatus::Cancelled, None).await;
                emit_status(&app, &spec.id, "cancelled", None);
                cancels.remove(&spec.id);
                return;
            }

            run_one(pool, registry, app.clone(), spec.clone(), cancel.clone()).await;
            cancels.remove(&spec.id);
        });

        Ok(id)
    }

    pub fn cancel(&self, id: &str) -> bool {
        if let Some(token) = self.cancels.get(id) {
            token.cancel();
            true
        } else {
            false
        }
    }
}

async fn run_one(
    pool: SqlitePool,
    registry: Arc<Registry>,
    app: AppHandle,
    spec: JobSpec,
    cancel: CancellationToken,
) {
    let id = spec.id.clone();
    info!(job = %id, kind = ?spec.kind, "starting job");
    let _ = history::set_status(&pool, &id, JobStatus::Running, None).await;
    emit_status(&app, &id, "running", None);

    let Some(conv) = registry.pick(&spec) else {
        let msg = format!("No converter available for {}", spec.kind.as_str());
        error!(job = %id, "{}", msg);
        let _ = history::set_status(&pool, &id, JobStatus::Failed, Some(&msg)).await;
        emit_status(&app, &id, "failed", Some(msg));
        return;
    };

    // Progress channel: bounded to avoid backpressure issues.
    let (tx, mut rx) = mpsc::channel::<Progress>(64);
    let sink = ProgressSink::new(tx, id.clone());

    let pool_for_progress = pool.clone();
    let app_for_progress = app.clone();
    let id_for_progress = id.clone();
    let progress_task = tokio::spawn(async move {
        let mut last_persisted = 0.0_f64;
        while let Some(p) = rx.recv().await {
            // Forward to UI on every sample (already throttled by sender).
            let _ = app_for_progress.emit(PROGRESS_EVENT, &p);
            // Persist coarsely to keep DB writes cheap.
            if (p.fraction - last_persisted).abs() >= 0.05 || p.fraction >= 1.0 {
                last_persisted = p.fraction;
                let _ = history::set_progress(&pool_for_progress, &id_for_progress, p.fraction).await;
            }
        }
    });

    let result = conv.convert(spec, sink, cancel).await;
    drop(progress_task); // detached, fine to drop the JoinHandle

    match result {
        Ok(ConversionOutput { bytes_in, bytes_out, output_is_dir, .. }) => {
            let _ = history::set_sizes(&pool, &id, Some(bytes_in as i64), Some(bytes_out as i64)).await;
            if output_is_dir {
                let _ = history::set_output_is_dir(&pool, &id, true).await;
            }
            let _ = history::set_status(&pool, &id, JobStatus::Success, None).await;
            emit_status(&app, &id, "success", None);
            info!(job = %id, "completed");
        }
        Err(ConversionError::Cancelled) => {
            let _ = history::set_status(&pool, &id, JobStatus::Cancelled, None).await;
            emit_status(&app, &id, "cancelled", None);
        }
        Err(e) => {
            let msg = e.to_string();
            error!(job = %id, error = %msg, "failed");
            let _ = history::set_status(&pool, &id, JobStatus::Failed, Some(&msg)).await;
            emit_status(&app, &id, "failed", Some(msg));
        }
    }
}

fn emit_status(app: &AppHandle, job_id: &str, status: &str, error: Option<String>) {
    let _ = app.emit(
        STATUS_EVENT,
        &StatusEvent {
            job_id: job_id.into(),
            status: status.into(),
            error,
        },
    );
}

/// Re-classify a file by its extension alone.
///
/// Used when the UI drops files without an explicit `JobKind`. The order of
/// matches matters: image extensions are checked before A/V so that e.g.
/// `.ico` is not misclassified as a video container.
pub fn classify_by_extension(ext: &str) -> Option<JobKind> {
    use crate::converters::ffmpeg::classify_av;
    if matches!(ext,
        // Standard raster
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "tiff" | "tif"
        | "ico" | "hdr" | "tga" | "pnm" | "pgm" | "pbm" | "ppm" | "exr"
        // Modern compressed
        | "webp" | "avif"
        // Vector
        | "svg"
        // JPEG XL
        | "jxl"
        // RAW camera
        | "cr2" | "nef" | "arw" | "dng" | "raf" | "rw2" | "orf" | "raw"
        // Additional RAW cameras (Phase 22)
        | "cr3" | "pef" | "srw" | "iiq" | "fff" | "3fr" | "mrw" | "x3f"
        | "erf" | "kdc" | "dcr" | "k25" | "mef" | "mos" | "sr2" | "srf"
        // Apple image container (HEVC-compressed)
        | "heic" | "heif"
        // Photoshop
        | "psd" | "psb"
    ) {
        Some(JobKind::Image)
    } else if matches!(ext, "pdf") {
        Some(JobKind::Pdf)
    } else if matches!(ext, "zip" | "tar" | "gz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "lzh" | "cab" | "iso") {
        Some(JobKind::Archive)
    } else if matches!(ext, "ttf" | "otf" | "woff" | "woff2" | "eot") {
        Some(JobKind::Font)
    } else if matches!(ext, "xlsx" | "xlsm" | "xls" | "ods" | "csv" | "tsv") {
        Some(JobKind::Spreadsheet)
    } else if matches!(ext, "ppt" | "pptx" | "pptm" | "odp" | "key" | "pps" | "ppsx" | "potx" | "sda") {
        Some(JobKind::Presentation)
    } else if matches!(ext, "epub" | "mobi" | "azw" | "azw3" | "azw4" | "fb2" | "lit" | "chm" | "cbr" | "cbz" | "pdb" | "htmlz" | "djvu") {
        Some(JobKind::Ebook)
    } else if matches!(ext, "ai" | "eps" | "emf" | "wmf" | "svgz") {
        // Note: "svg" classified as Image above (rasterisation via image_native).
        // ai/eps/emf/wmf/svgz → Vector (requires Inkscape)
        Some(JobKind::Vector)
    } else if matches!(
        ext,
        "md" | "markdown" | "rst" | "docx" | "odt" | "html" | "htm"
        | "tex" | "latex" | "org" | "adoc" | "asciidoc"
        | "ipynb" | "textile" | "mediawiki" | "txt"
    ) {
        Some(JobKind::Document)
    } else {
        classify_av(ext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_by_extension_recognises_kinds() {
        // Legacy image formats
        assert_eq!(classify_by_extension("png"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("gif"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("bmp"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("tiff"), Some(JobKind::Image));
        // New image formats
        assert_eq!(classify_by_extension("svg"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("jxl"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("exr"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("hdr"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("tga"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("ico"),  Some(JobKind::Image));
        // RAW camera
        assert_eq!(classify_by_extension("cr2"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("nef"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("arw"),  Some(JobKind::Image));
        assert_eq!(classify_by_extension("dng"),  Some(JobKind::Image));
        // HEIC
        assert_eq!(classify_by_extension("heic"), Some(JobKind::Image));
        assert_eq!(classify_by_extension("heif"), Some(JobKind::Image));
        // Photoshop
        assert_eq!(classify_by_extension("psd"),  Some(JobKind::Image));
        // A/V
        assert_eq!(classify_by_extension("mp4"),  Some(JobKind::Video));
        assert_eq!(classify_by_extension("wmv"),  Some(JobKind::Video));
        assert_eq!(classify_by_extension("flv"),  Some(JobKind::Video));
        assert_eq!(classify_by_extension("mp3"),  Some(JobKind::Audio));
        assert_eq!(classify_by_extension("wma"),  Some(JobKind::Audio));
        assert_eq!(classify_by_extension("flac"), Some(JobKind::Audio));
        // New kinds
        assert_eq!(classify_by_extension("pdf"),  Some(JobKind::Pdf));
        assert_eq!(classify_by_extension("zip"),  Some(JobKind::Archive));
        assert_eq!(classify_by_extension("7z"),   Some(JobKind::Archive));
        assert_eq!(classify_by_extension("rar"),  Some(JobKind::Archive));
        assert_eq!(classify_by_extension("ttf"),  Some(JobKind::Font));
        assert_eq!(classify_by_extension("woff"), Some(JobKind::Font));
        assert_eq!(classify_by_extension("eot"),  Some(JobKind::Font));
        assert_eq!(classify_by_extension("xlsx"), Some(JobKind::Spreadsheet));
        assert_eq!(classify_by_extension("xlsm"), Some(JobKind::Spreadsheet));
        assert_eq!(classify_by_extension("csv"),  Some(JobKind::Spreadsheet));
        assert_eq!(classify_by_extension("pptx"), Some(JobKind::Presentation));
        assert_eq!(classify_by_extension("odp"),  Some(JobKind::Presentation));
        assert_eq!(classify_by_extension("epub"), Some(JobKind::Ebook));
        assert_eq!(classify_by_extension("mobi"), Some(JobKind::Ebook));
        assert_eq!(classify_by_extension("cbz"),  Some(JobKind::Ebook));
        assert_eq!(classify_by_extension("ai"),   Some(JobKind::Vector));
        assert_eq!(classify_by_extension("eps"),  Some(JobKind::Vector));
        assert_eq!(classify_by_extension("md"),        Some(JobKind::Document));
        assert_eq!(classify_by_extension("docx"),      Some(JobKind::Document));
        assert_eq!(classify_by_extension("tex"),       Some(JobKind::Document));
        assert_eq!(classify_by_extension("org"),       Some(JobKind::Document));
        assert_eq!(classify_by_extension("adoc"),      Some(JobKind::Document));
        assert_eq!(classify_by_extension("ipynb"),     Some(JobKind::Document));
        assert_eq!(classify_by_extension("textile"),   Some(JobKind::Document));
        assert_eq!(classify_by_extension("mediawiki"), Some(JobKind::Document));
        assert_eq!(classify_by_extension("txt"),       Some(JobKind::Document));
        // Unknown
        assert_eq!(classify_by_extension("xyz"),  None);
    }
}
