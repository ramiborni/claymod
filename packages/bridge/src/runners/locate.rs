//! Finding agent CLIs. A browser started from the Dock or a desktop launcher doesn't get the
//! shell's PATH, so the PATH saved by `install` comes first, then the current PATH, then the
//! usual per-user install folders.

use crate::platform::{Machine, Platform};
use std::path::{Path, PathBuf};

pub fn common_bin_dirs(machine: &Machine) -> Vec<PathBuf> {
    let home = &machine.home;
    if machine.platform == Platform::Windows {
        return vec![
            machine.app_data().join("npm"),
            home.join(".local").join("bin"),
            machine.local_app_data().join("Programs"),
        ];
    }
    let mut dirs: Vec<PathBuf> = [".local/bin", ".claude/local", ".bun/bin", ".npm-global/bin", ".antigravity/bin"]
        .iter()
        .map(|d| home.join(d))
        .collect();
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    dirs
}

pub fn delimiter(platform: Platform) -> char {
    if platform == Platform::Windows { ';' } else { ':' }
}

/// Joins PATH lists in order, dropping empty and repeated entries.
pub fn search_path(parts: &[Option<String>], platform: Platform) -> String {
    let separator = delimiter(platform);
    let mut seen: Vec<&str> = Vec::new();
    for part in parts.iter().flatten() {
        for dir in part.split(separator).filter(|d| !d.is_empty()) {
            if !seen.contains(&dir) {
                seen.push(dir);
            }
        }
    }
    seen.join(&separator.to_string())
}

/// Finds `command` on `path` the way the OS would start it.
pub fn system_which(command: &str, path: &str) -> Option<String> {
    let extensions: Vec<String> = if cfg!(windows) {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        std::iter::once(String::new()).chain(pathext.split(';').map(str::to_lowercase)).collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(path)
        .find_map(|dir| {
            extensions.iter().map(|ext| dir.join(format!("{command}{ext}"))).find(|candidate| is_executable(candidate))
        })
        .map(|found| found.to_string_lossy().into_owned())
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_path_lists_in_order_without_repeats() {
        let joined =
            search_path(&[Some("/saved/bin:/usr/bin".into()), None, Some("/usr/bin::/opt".into())], Platform::Linux);
        assert_eq!(joined, "/saved/bin:/usr/bin:/opt");
    }
}
