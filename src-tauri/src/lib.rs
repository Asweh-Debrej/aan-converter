//! # aan-converter library entry point.
//!
//! Wires up:
//! - Tracing for structured logs
//! - SQLite database via `sqlx`
//! - Tauri plugin set
//! - The job queue worker pool
//! - The converter registry (image-native + ffmpeg sidecar)
//! - Tauri commands exposed to the frontend
//!
//! Public surface is intentionally small: external callers should only need
//! [`run`].

#![deny(rust_2018_idioms)]

use std::sync::Arc;

use tauri::Manager;
use tracing::info;

pub mod commands;
pub mod converters;
pub mod db;
pub mod presets;
pub mod queue;
pub mod security;
pub mod state;
pub mod util;

/// Application entry point. Blocks until the Tauri event loop exits.
///
/// # Panics
/// Panics on unrecoverable startup failure (db open, migration, tauri builder).
/// Recoverable errors should be surfaced through Tauri commands instead.
pub fn run() {
    init_tracing();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();

            // Resolve and ensure the app data directory exists.
            let app_data_dir = handle
                .path()
                .app_data_dir()
                .expect("resolve app data dir");
            std::fs::create_dir_all(&app_data_dir).ok();
            let temp_dir = app_data_dir.join("tmp");
            std::fs::create_dir_all(&temp_dir).ok();

            // Block on async init: database, queue, registry. Done once at
            // startup so commands can rely on populated state.
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("build tokio runtime");
            let db_path = app_data_dir.join("data.db");
            info!(db = %db_path.display(), "opening database");

            let (db_pool, queue, registry) = rt.block_on(async {
                let pool = db::open(&db_path).await.expect("open db");
                db::migrate(&pool).await.expect("run migrations");
                presets::seed_builtins(&pool).await.expect("seed presets");

                // Recover from previous crash: anything left "running" or
                // "queued" before is marked failed so the UI is honest.
                db::history::mark_orphans_failed(&pool)
                    .await
                    .expect("mark orphan jobs");

                // Prune old finished jobs according to the user's retention
                // setting. Non-fatal: a failure here should not prevent startup.
                if let Some(days) = db::settings::get(&pool, "history_retention_days")
                    .await
                    .ok()
                    .flatten()
                    .and_then(|s| s.parse::<i64>().ok())
                    .filter(|&d| d > 0)
                {
                    db::history::delete_older_than(&pool, days).await.ok();
                }

                let registry = Arc::new(converters::Registry::with_defaults(handle.clone()));

                // Read user-configured concurrency (falls back to CPU-count if unset).
                let concurrency = db::settings::get(&pool, "max_concurrency")
                    .await
                    .ok()
                    .flatten()
                    .and_then(|s| s.parse::<usize>().ok())
                    .map(|n| n.clamp(1, 32))
                    .unwrap_or_else(|| {
                        std::thread::available_parallelism()
                            .map(|n| n.get().clamp(2, 8))
                            .unwrap_or(4)
                    });

                let queue = Arc::new(queue::JobQueue::new_with_concurrency(
                    pool.clone(),
                    registry.clone(),
                    handle.clone(),
                    concurrency,
                ));
                (pool, queue, registry)
            });

            app.manage(state::AppState {
                db: db_pool,
                queue,
                registry,
                temp_dir,
                runtime: Arc::new(rt),
            });

            // Register a global keyboard shortcut (Ctrl+Shift+O) that focuses
            // the main window and tells the renderer to open the file picker.
            // If registration fails (e.g. the shortcut is taken by another
            // app), we log a warning and continue; the feature is non-critical.
            {
                use tauri::Emitter;
                use tauri_plugin_global_shortcut::{
                    Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
                };
                let shortcut =
                    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyO);
                if let Err(e) =
                    app.handle()
                        .global_shortcut()
                        .on_shortcut(shortcut, |app_handle, _shortcut, event| {
                            if event.state() == ShortcutState::Pressed {
                                let _ = app_handle.emit("global://open-files", ());
                                if let Some(win) = app_handle.get_webview_window("main") {
                                    let _ = win.set_focus();
                                }
                            }
                        })
                {
                    tracing::warn!("Failed to register global shortcut Ctrl+Shift+O: {e}");
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::jobs::submit_job,
            commands::jobs::cancel_job,
            commands::jobs::retry_job,
            commands::jobs::list_jobs,
            commands::jobs::clear_history,
            commands::jobs::prune_history,
            commands::presets::list_presets,
            commands::presets::create_preset,
            commands::presets::update_preset,
            commands::presets::delete_preset,
            commands::presets::import_presets,
            commands::settings::get_setting,
            commands::settings::set_setting,
            commands::settings::get_all_settings,
            commands::system::check_ffmpeg_version,
            commands::system::check_pandoc_version,
            commands::system::check_system_tools,
            commands::fs::reveal_in_explorer,
            commands::fs::probe_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn init_tracing() {
    use tracing_subscriber::{fmt, EnvFilter};
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,aan_converter_lib=debug"));
    let _ = fmt().with_env_filter(filter).with_target(false).try_init();
}
