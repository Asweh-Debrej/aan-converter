/// Locate a system-installed executable by name.
///
/// Strategy:
///  1. Walk every directory in the `PATH` environment variable.
///  2. If not found, check each caller-supplied `fallback_dirs`.
///
/// On Windows the function appends `.exe` automatically when the name does
/// not already end with that suffix.  Returns the first path whose target
/// is a regular file (not a directory/symlink to nothing).
///
/// The returned path is either an absolute path (from fallback dirs) or the
/// bare executable name as resolved from PATH — both are valid as the first
/// argument to [`std::process::Command::new`].
///
/// This function performs synchronous filesystem I/O and should be called
/// from a `spawn_blocking` context or at converter-startup time.
pub fn find_system_tool(exe_name: &str, fallback_dirs: &[&str]) -> Option<std::path::PathBuf> {
    let with_ext = platform_exe_name(exe_name);

    // 1. Search PATH
    if let Ok(path_var) = std::env::var("PATH") {
        let separator = if cfg!(target_os = "windows") { ';' } else { ':' };
        for dir in path_var.split(separator) {
            let candidate = std::path::PathBuf::from(dir).join(&with_ext);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // 2. Fallback to well-known installation directories
    for &dir in fallback_dirs {
        let candidate = std::path::PathBuf::from(dir).join(&with_ext);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

fn platform_exe_name(name: &str) -> String {
    if cfg!(target_os = "windows") && !name.ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_exe_name_adds_exe_on_windows() {
        let result = platform_exe_name("ffmpeg");
        if cfg!(target_os = "windows") {
            assert_eq!(result, "ffmpeg.exe");
        } else {
            assert_eq!(result, "ffmpeg");
        }
    }

    #[test]
    fn platform_exe_name_does_not_double_ext() {
        let result = platform_exe_name("tool.exe");
        if cfg!(target_os = "windows") {
            assert_eq!(result, "tool.exe");
        } else {
            assert_eq!(result, "tool.exe");
        }
    }

    #[test]
    fn find_system_tool_returns_none_for_nonexistent() {
        let result = find_system_tool("__this_binary_does_not_exist_zzzz__", &[]);
        assert!(result.is_none());
    }
}
