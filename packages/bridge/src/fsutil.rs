//! Small file helpers: user-only files, executables, random names.

use std::io;
use std::path::{Path, PathBuf};

/// Writes a file readable only by the user (0600 on Unix).
pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    write_with_mode(path, text, 0o600)
}

pub fn write_with_mode(path: &Path, text: &str, mode: u32) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    set_mode(path, mode)
}

#[cfg(unix)]
pub fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
pub fn set_mode(_path: &Path, _mode: u32) -> io::Result<()> {
    Ok(())
}

/// Random bytes from the OS, as lowercase hex.
pub fn random_hex(bytes: usize) -> String {
    let mut buffer = vec![0u8; bytes];
    // Why: without OS randomness the bridge can't make safe tokens; there is no fallback.
    getrandom::fill(&mut buffer).expect("the OS random number generator is unavailable");
    buffer.iter().map(|b| format!("{b:02x}")).collect()
}

/// A fresh, empty folder `<root>/<prefix><random>`, user-only.
pub fn make_temp_dir(root: &Path, prefix: &str) -> io::Result<PathBuf> {
    let dir = root.join(format!("{prefix}{}", random_hex(8)));
    std::fs::create_dir(&dir)?;
    set_mode(&dir, 0o700)?;
    Ok(dir)
}
