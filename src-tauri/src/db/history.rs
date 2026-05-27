//! Job persistence: insert, update, and query rows in the `jobs` table.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};

use crate::converters::JobKind;

/// Persistent row in `jobs`. Mirrors what the frontend renders in history.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct JobRow {
    pub id: String,
    pub kind: String,
    pub input_path: String,
    pub output_path: String,
    pub preset_id: Option<String>,
    pub status: String,
    pub progress: f64,
    pub error: Option<String>,
    pub bytes_in: Option<i64>,
    pub bytes_out: Option<i64>,
    pub duration_ms: Option<i64>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

/// Lifecycle status of a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Queued,
    Running,
    Success,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            JobStatus::Queued => "queued",
            JobStatus::Running => "running",
            JobStatus::Success => "success",
            JobStatus::Failed => "failed",
            JobStatus::Cancelled => "cancelled",
        }
    }
}

pub async fn insert(
    pool: &SqlitePool,
    id: &str,
    kind: JobKind,
    input_path: &str,
    output_path: &str,
    preset_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO jobs (id, kind, input_path, output_path, preset_id, status) \
         VALUES (?, ?, ?, ?, ?, 'queued')",
    )
    .bind(id)
    .bind(kind.as_str())
    .bind(input_path)
    .bind(output_path)
    .bind(preset_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_status(
    pool: &SqlitePool,
    id: &str,
    status: JobStatus,
    error: Option<&str>,
) -> Result<(), sqlx::Error> {
    let now = Utc::now().to_rfc3339();
    match status {
        JobStatus::Running => {
            sqlx::query("UPDATE jobs SET status = ?, started_at = ? WHERE id = ?")
                .bind(status.as_str())
                .bind(&now)
                .bind(id)
                .execute(pool)
                .await?;
        }
        JobStatus::Success | JobStatus::Failed | JobStatus::Cancelled => {
            sqlx::query(
                "UPDATE jobs SET status = ?, finished_at = ?, error = ?, \
                 duration_ms = CAST((julianday(?) - julianday(COALESCE(started_at, created_at))) * 86400000 AS INTEGER) \
                 WHERE id = ?",
            )
            .bind(status.as_str())
            .bind(&now)
            .bind(error)
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
        }
        JobStatus::Queued => {
            sqlx::query("UPDATE jobs SET status = 'queued', error = NULL, finished_at = NULL WHERE id = ?")
                .bind(id)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

pub async fn set_progress(pool: &SqlitePool, id: &str, progress: f64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE jobs SET progress = ? WHERE id = ?")
        .bind(progress.clamp(0.0, 1.0))
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn set_sizes(
    pool: &SqlitePool,
    id: &str,
    bytes_in: Option<i64>,
    bytes_out: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE jobs SET bytes_in = ?, bytes_out = ? WHERE id = ?")
        .bind(bytes_in)
        .bind(bytes_out)
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool, limit: i64) -> Result<Vec<JobRow>, sqlx::Error> {
    sqlx::query_as::<_, JobRow>(
        "SELECT * FROM jobs ORDER BY created_at DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<JobRow>, sqlx::Error> {
    sqlx::query_as::<_, JobRow>("SELECT * FROM jobs WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn delete_finished(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        "DELETE FROM jobs WHERE status IN ('success','failed','cancelled')",
    )
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

/// On startup, any job left in `queued` or `running` is from a previous
/// process. Mark them failed with a clear reason instead of pretending they
/// might still be in flight. Avoids "ghost jobs" in the UI.
pub async fn mark_orphans_failed(pool: &SqlitePool) -> Result<u64, sqlx::Error> {
    let res = sqlx::query(
        "UPDATE jobs SET status = 'failed', error = 'Interrupted by app restart', \
         finished_at = ?, progress = 0 WHERE status IN ('queued','running')",
    )
    .bind(Utc::now().to_rfc3339())
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

/// Parse the RFC3339 column back to a typed timestamp. Useful in tests.
pub fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}
