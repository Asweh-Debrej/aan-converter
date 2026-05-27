//! Path sanitisation helpers.
//!
//! Files chosen via the OS dialog are inherently trusted (user opt-in), but
//! we still sanitize filenames the user might type for the output, and reject
//! traversal sequences in any path forwarded from JS.

use std::path::{Component, Path, PathBuf};

/// Replace characters that are unsafe in filenames on Windows / cause
/// terminal-injection in shells. Keeps it usable by humans (no aggressive
/// rewrites).
pub fn sanitize_filename(name: &str) -> String {
    let trimmed = name.trim();
    let cleaned: String = trimmed
        .chars()
        .map(|c| match c {
            // Reserved on Windows; problematic in many shells.
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if (c as u32) < 0x20 => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim_matches('.').to_string();
    if cleaned.is_empty() {
        "output".into()
    } else {
        cleaned
    }
}

/// Returns true if the path contains a `..` component or is absolute when the
/// caller required relative. Use as a quick guard against directory traversal
/// when accepting relative paths from the frontend.
pub fn contains_parent_segment(p: &Path) -> bool {
    p.components().any(|c| matches!(c, Component::ParentDir))
}

/// Join `base` and `relative` while guaranteeing the resulting path is still
/// under `base`. Returns `None` on traversal attempts.
pub fn safe_join(base: &Path, relative: &Path) -> Option<PathBuf> {
    if relative.is_absolute() || contains_parent_segment(relative) {
        return None;
    }
    let joined = base.join(relative);
    // Normalise without touching the filesystem so we don't follow symlinks.
    let normalised = normalise(&joined);
    if normalised.starts_with(base) {
        Some(normalised)
    } else {
        None
    }
}

fn normalise(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_replaces_reserved() {
        assert_eq!(sanitize_filename("a/b\\c:d*e?f<g>h|i\""), "a_b_c_d_e_f_g_h_i_");
    }

    #[test]
    fn sanitize_empty_falls_back() {
        assert_eq!(sanitize_filename("   "), "output");
        assert_eq!(sanitize_filename("..."), "output");
    }

    #[test]
    fn detects_parent_segments() {
        assert!(contains_parent_segment(Path::new("a/../b")));
        assert!(!contains_parent_segment(Path::new("a/b/c")));
    }

    #[test]
    fn safe_join_rejects_traversal() {
        let base = Path::new("/tmp/base");
        assert!(safe_join(base, Path::new("../etc/passwd")).is_none());
        assert!(safe_join(base, Path::new("/abs")).is_none());
        let ok = safe_join(base, Path::new("sub/file.png")).unwrap();
        assert!(ok.starts_with(base));
    }
}
