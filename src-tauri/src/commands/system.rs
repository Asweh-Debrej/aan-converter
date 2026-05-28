//! System / diagnostic commands exposed to the frontend.

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_shell::process::CommandEvent;
use tauri_plugin_shell::ShellExt;

use crate::util::system_tools::find_system_tool;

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

/// Probe the bundled Pandoc sidecar by running `pandoc --version`.
///
/// Returns `Ok("pandoc X.Y.Z")` on success, or an `Err` message if Pandoc is
/// missing.  Used by the Settings page to surface sidecar status to the user.
#[tauri::command]
pub async fn check_pandoc_version(app: AppHandle) -> Result<String, String> {
    let (mut rx, _child) = app
        .shell()
        .sidecar("pandoc")
        .map_err(|_| "Pandoc sidecar not found. Run `pnpm fetch-binaries` to install.".to_string())?
        .args(["--version"])
        .spawn()
        .map_err(|e| format!("Failed to start Pandoc: {e}"))?;

    let mut version = String::new();
    while let Some(event) = rx.recv().await {
        match event {
            CommandEvent::Stdout(bytes) => {
                if version.is_empty() {
                    let line = String::from_utf8_lossy(&bytes);
                    // First line: "pandoc 3.1.2" or "pandoc 3.1.2\n..."
                    version = line
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    break;
                }
            }
            CommandEvent::Terminated(_) => break,
            _ => {}
        }
    }

    if version.is_empty() {
        Err("Pandoc responded with no output".into())
    } else {
        Ok(version)
    }
}

// ---------------------------------------------------------------------------
// System tools diagnostics  (Fase 14)
// ---------------------------------------------------------------------------

/// Status of an optional system tool (LibreOffice, Calibre, Inkscape, 7-Zip).
///
/// Returned as a list by [`check_system_tools`] and displayed on the Settings
/// page so users know which optional converters are available.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemToolStatus {
    /// Human-readable display name.
    pub name: String,
    /// Short identifier used by the frontend to key the result.
    pub key: String,
    /// Absolute path to the executable, if found.
    pub path: Option<String>,
    /// Whether the tool was found on the system.
    pub available: bool,
    /// Download page URL shown to the user when the tool is missing.
    pub install_url: String,
    /// One-line description of what the tool is used for.
    pub description: String,
}

/// Probe the system for optional tools used by aan-converter converters and
/// return their availability status.
///
/// This command is intentionally fast: it only does filesystem lookups (no
/// process spawning). The result is used by the Settings page to show green /
/// red status indicators with install links.
#[tauri::command]
pub async fn check_system_tools() -> Vec<SystemToolStatus> {
    let tools: Vec<(&str, &str, &[&str], &str, &str)> = vec![
        // (key, exe, fallback_dirs, install_url, description)
        (
            "libreoffice",
            "soffice",
            &[
                "C:\\Program Files\\LibreOffice\\program",
                "C:\\Program Files (x86)\\LibreOffice\\program",
                "/usr/bin",
                "/usr/local/bin",
                "/Applications/LibreOffice.app/Contents/MacOS",
            ],
            "https://www.libreoffice.org/download/download-libreoffice/",
            "Used for Presentation (PPTX/ODP) to PDF/image conversion",
        ),
        (
            "calibre",
            "ebook-convert",
            &[
                "C:\\Program Files\\Calibre2",
                "C:\\Program Files (x86)\\Calibre2",
                "/usr/bin",
                "/usr/local/bin",
                "/Applications/calibre.app/Contents/MacOS",
            ],
            "https://calibre-ebook.com/download",
            "Used for eBook format conversion (EPUB, MOBI, AZW3)",
        ),
        (
            "inkscape",
            "inkscape",
            &[
                "C:\\Program Files\\Inkscape\\bin",
                "C:\\Program Files (x86)\\Inkscape\\bin",
                "/usr/bin",
                "/usr/local/bin",
                "/Applications/Inkscape.app/Contents/MacOS",
            ],
            "https://inkscape.org/release/",
            "Used for vector graphics conversion (SVG, EMF, WMF, AI, EPS)",
        ),
        (
            "7zip",
            "7z",
            &[
                "C:\\Program Files\\7-Zip",
                "C:\\Program Files (x86)\\7-Zip",
                "/usr/bin",
                "/usr/local/bin",
            ],
            "https://www.7-zip.org/download.html",
            "Used for 7z archive creation and extraction",
        ),
    ];

    tools
        .into_iter()
        .map(|(key, exe, fallback_dirs, install_url, description)| {
            let path = find_system_tool(exe, fallback_dirs);
            let available = path.is_some();
            let display_name = match key {
                "libreoffice" => "LibreOffice",
                "calibre" => "Calibre",
                "inkscape" => "Inkscape",
                "7zip" => "7-Zip",
                _ => key,
            };
            SystemToolStatus {
                name: display_name.to_string(),
                key: key.to_string(),
                path: path.map(|p| p.to_string_lossy().into_owned()),
                available,
                install_url: install_url.to_string(),
                description: description.to_string(),
            }
        })
        .collect()
}
