//! The machine the bridge runs on, as data, so path logic is tested for every OS on any OS.

use crate::env::Env;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Linux,
    MacOs,
    Windows,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub platform: Platform,
    pub home: PathBuf,
    pub env: Env,
}

impl Machine {
    pub fn var(&self, key: &str) -> Option<PathBuf> {
        self.env.get(key).filter(|v| !v.is_empty()).map(PathBuf::from)
    }

    /// $XDG_CONFIG_HOME, or ~/.config.
    pub fn xdg_config(&self) -> PathBuf {
        self.var("XDG_CONFIG_HOME").unwrap_or_else(|| self.home.join(".config"))
    }

    /// ~/Library/Application Support on macOS.
    pub fn app_support(&self) -> PathBuf {
        self.home.join("Library").join("Application Support")
    }

    /// %LOCALAPPDATA% on Windows.
    pub fn local_app_data(&self) -> PathBuf {
        self.var("LOCALAPPDATA").unwrap_or_else(|| self.home.join("AppData").join("Local"))
    }

    /// %APPDATA% on Windows.
    pub fn app_data(&self) -> PathBuf {
        self.var("APPDATA").unwrap_or_else(|| self.home.join("AppData").join("Roaming"))
    }

    /// Claymod's own settings folder (bridge.json, the MCP socket and token, Windows manifests).
    pub fn config_dir(&self) -> PathBuf {
        match self.platform {
            Platform::MacOs => self.app_support().join("Claymod"),
            Platform::Windows => self.app_data().join("Claymod"),
            Platform::Linux => self.xdg_config().join("claymod"),
        }
    }
}
