use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct FileProbe {
    pub path: String,
    pub size: u64,
    pub mime: Option<String>,
    pub kind: Option<String>,
    pub ext: Option<String>,
}

/// Reveal a file in the system file explorer (Finder / Explorer / xdg).
#[tauri::command]
pub async fn reveal_in_explorer(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err("Path does not exist".into());
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", p.to_string_lossy()))
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &p.to_string_lossy()])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let parent = p.parent().unwrap_or(&p);
        std::process::Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Inspect a file: size, MIME guess (magic bytes), kind classification.
#[tauri::command]
pub async fn probe_file(path: String) -> Result<FileProbe, String> {
    let p = PathBuf::from(&path);
    let meta = std::fs::metadata(&p).map_err(|e| format!("metadata: {e}"))?;

    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    let mime = infer::get_from_path(&p).ok().flatten().map(|t| t.mime_type().to_string());

    let kind = ext.as_deref().and_then(crate::queue::classify_by_extension);

    Ok(FileProbe {
        path,
        size: meta.len(),
        mime,
        kind: kind.map(|k| k.as_str().into()),
        ext,
    })
}
