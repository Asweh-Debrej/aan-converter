//! Atomic file write helpers.
//!
//! Writing to `final.ext.partial.ext` and renaming on success means we never
//! leave a partially written file under the user's expected name.

use std::fs;
use std::io::Write;
use std::path::Path;

pub fn ensure_parent_dir(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

/// Write `data` to `final_path` atomically (within the same filesystem).
pub fn atomic_write(final_path: &Path, data: &[u8]) -> std::io::Result<()> {
    ensure_parent_dir(final_path)?;
    let mut tmp = final_path.to_path_buf();
    let new_name = match final_path.file_name().and_then(|n| n.to_str()) {
        Some(n) => format!(".{n}.partial"),
        None => ".output.partial".into(),
    };
    tmp.set_file_name(new_name);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, final_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_renames() {
        let dir = tempfile::tempdir().unwrap();
        let final_path = dir.path().join("nested/out.bin");
        atomic_write(&final_path, b"hello").unwrap();
        assert_eq!(std::fs::read(&final_path).unwrap(), b"hello");
    }
}
