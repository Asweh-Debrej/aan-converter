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
    /// 1 when output_path is a directory containing multiple output files.
    pub output_is_dir: i64,
    /// JSON array of extra input paths used for multi-file archive compress.
    pub additional_inputs: Option<String>,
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
    output_is_dir: bool,
    additional_inputs: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO jobs (id, kind, input_path, output_path, preset_id, status, output_is_dir, additional_inputs) \
         VALUES (?, ?, ?, ?, ?, 'queued', ?, ?)",
    )
    .bind(id)
    .bind(kind.as_str())
    .bind(input_path)
    .bind(output_path)
    .bind(preset_id)
    .bind(output_is_dir as i64)
    .bind(additional_inputs)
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

pub async fn set_output_is_dir(
    pool: &SqlitePool,
    id: &str,
    is_dir: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE jobs SET output_is_dir = ? WHERE id = ?")
        .bind(is_dir as i64)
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

/// Delete terminal-state jobs whose `finished_at` is older than `days` days.
///
/// Running/queued jobs are never touched here; those are handled by
/// [`mark_orphans_failed`] at startup before this is called.
/// Returns the number of rows deleted.
pub async fn delete_older_than(pool: &SqlitePool, days: i64) -> Result<u64, sqlx::Error> {
    let modifier = format!("-{days} days");
    let res = sqlx::query(
        "DELETE FROM jobs WHERE status IN ('success','failed','cancelled') \
         AND finished_at < datetime('now', ?)",
    )
    .bind(&modifier)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    async fn in_memory_pool() -> SqlitePool {
        let pool = SqlitePool::connect(":memory:").await.unwrap();
        db::migrate(&pool).await.unwrap();
        pool
    }

    #[tokio::test]
    async fn delete_older_than_removes_old_finished_jobs() {
        let pool = in_memory_pool().await;
        // Old success job – 10 days ago
        sqlx::query(
            "INSERT INTO jobs (id, kind, input_path, output_path, status, progress, output_is_dir, \
             created_at, finished_at) VALUES \
             (?, 'image', '/a.png', '/b.png', 'success', 1.0, 0, \
             datetime('now','-10 days'), datetime('now','-10 days'))",
        )
        .bind("old-job")
        .execute(&pool)
        .await
        .unwrap();
        // Recent success job
        sqlx::query(
            "INSERT INTO jobs (id, kind, input_path, output_path, status, progress, output_is_dir, \
             created_at, finished_at) VALUES \
             (?, 'image', '/c.png', '/d.png', 'success', 1.0, 0, \
             datetime('now'), datetime('now'))",
        )
        .bind("new-job")
        .execute(&pool)
        .await
        .unwrap();

        let deleted = delete_older_than(&pool, 7).await.unwrap();
        assert_eq!(deleted, 1, "only the 10-day-old job should be deleted");
        let remaining = list(&pool, 100).await.unwrap();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, "new-job");
    }

    #[tokio::test]
    async fn delete_older_than_does_not_touch_running_jobs() {
        let pool = in_memory_pool().await;
        sqlx::query(
            "INSERT INTO jobs (id, kind, input_path, output_path, status, progress, output_is_dir, \
             created_at) VALUES \
             (?, 'image', '/a.png', '/b.png', 'running', 0.5, 0, datetime('now','-10 days'))",
        )
        .bind("running-job")
        .execute(&pool)
        .await
        .unwrap();

        let deleted = delete_older_than(&pool, 7).await.unwrap();
        assert_eq!(deleted, 0, "in-flight jobs must not be pruned");
    }
}

/// Parse the RFC3339 column back to a typed timestamp. Useful in tests.
pub fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.with_timezone(&Utc))
}
