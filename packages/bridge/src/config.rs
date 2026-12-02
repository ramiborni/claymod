//! What `install` remembers, so `host`, `doctor` and `uninstall` see the same setup.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BridgeConfig {
    pub extension_ids: Vec<String>,
    pub browsers: Vec<String>,
    /// The PATH of the terminal `install` ran in; Chrome's own PATH often lacks per-user tools.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Absolute path the browser starts.
    pub host_path: String,
}

pub fn config_file(dir: &Path) -> PathBuf {
    dir.join("bridge.json")
}

/// A missing or unreadable file means "not installed".
pub fn read_config(dir: &Path) -> Option<BridgeConfig> {
    serde_json::from_str(&std::fs::read_to_string(config_file(dir)).ok()?).ok()
}

pub fn write_config(dir: &Path, config: &BridgeConfig) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(config).map_err(io::Error::other)? + "\n";
    crate::fsutil::write_private(&config_file(dir), &text)
}
