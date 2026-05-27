//! Progress reporting plumbing shared by all converters.

use std::sync::Arc;

use serde::Serialize;
use tokio::sync::mpsc;

/// A single progress sample emitted during a conversion.
#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub job_id: String,
    /// Overall fraction complete `0.0..=1.0`. Required.
    pub fraction: f64,
    /// Optional human-readable detail line ("12.4 MB / 90.0 MB", "120 fps").
    pub detail: Option<String>,
    /// Estimated time remaining in seconds, when computable.
    pub eta_seconds: Option<u64>,
}

/// Cheap, clone-friendly handle that converters push progress through. The
/// queue worker consumes the receiver and forwards events to the frontend +
/// the database. Bounded so a runaway converter can't OOM.
#[derive(Clone)]
pub struct ProgressSink {
    inner: Arc<mpsc::Sender<Progress>>,
    job_id: String,
}

impl ProgressSink {
    pub fn new(tx: mpsc::Sender<Progress>, job_id: String) -> Self {
        Self {
            inner: Arc::new(tx),
            job_id,
        }
    }

    /// Try to send. Drops the sample silently if the channel is full or
    /// closed — progress is best-effort and must never stall the converter.
    pub fn send(&self, fraction: f64, detail: Option<String>, eta_seconds: Option<u64>) {
        let _ = self.inner.try_send(Progress {
            job_id: self.job_id.clone(),
            fraction: fraction.clamp(0.0, 1.0),
            detail,
            eta_seconds,
        });
    }

    pub fn job_id(&self) -> &str {
        &self.job_id
    }
}
