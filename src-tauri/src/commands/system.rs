//! System / diagnostic commands exposed to the frontend.

use tauri::AppHandle;
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

/// Probe the bundled FFmpeg sidecar by running `ffmpeg -version` and returning
/// the first line (e.g. `"ffmpeg version 6.1 built with …"`).
///
/// Returns `Ok(version_line)` on success, or an `Err` message if the sidecar
/// is missing or cannot be spawned.
#[tauri::command]
pub async fn check_ffmpeg_version(app: AppHandle) -> Result<String, String> {
    let (mut rx, _child) = app
        .shell()
        .sidecar("ffmpeg")
        .map_err(|e| format!("FFmpeg sidecar not found: {e}"))?
        .args(["-version"])
        .spawn()
        .map_err(|e| format!("Failed to start FFmpeg: {e}"))?;

    let mut version = String::new();
    while let Some(event) = rx.recv().await {
        match event {
            CommandEvent::Stdout(bytes) => {
                if version.is_empty() {
                    let line = String::from_utf8_lossy(&bytes);
                    // First line: "ffmpeg version 6.1.2 ..." — strip build details.
                    version = line
                        .trim()
                        .splitn(3, ' ')
                        .take(3)
                        .collect::<Vec<_>>()
                        .join(" ");
                    break;
                }
            }
            CommandEvent::Terminated(_) => break,
            _ => {}
        }
    }

    if version.is_empty() {
        Err("FFmpeg responded with no output".into())
    } else {
        Ok(version)
    }
}
