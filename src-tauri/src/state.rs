//! Application-wide state stored in Tauri's managed state container.

use std::path::PathBuf;
use std::sync::Arc;

use sqlx::SqlitePool;

use crate::converters::Registry;
use crate::queue::JobQueue;

/// Aggregate of long-lived handles passed to every command via `State`.
pub struct AppState {
    pub db: SqlitePool,
    pub queue: Arc<JobQueue>,
    pub registry: Arc<Registry>,
    pub temp_dir: PathBuf,
    /// Held to keep the runtime alive for the program's lifetime.
    pub runtime: Arc<tokio::runtime::Runtime>,
}
