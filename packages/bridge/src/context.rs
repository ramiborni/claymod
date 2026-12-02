//! Everything a command touches outside its own logic, so commands are tested in-process.

use crate::env::{Env, clear_tracing};
use crate::keys::{EnvOnlyKeyStore, KeyStore, OsKeyStore};
use crate::platform::{Machine, Platform};
use crate::runners::run_agent::Which;
use crate::runners::spawn::{Spawn, system_spawn};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Where command output goes: the terminal, or a buffer in tests.
#[derive(Clone, Default)]
pub struct Console {
    captured: Option<Arc<Mutex<Vec<String>>>>,
}

impl Console {
    #[cfg(test)]
    pub fn capture() -> Self {
        Self { captured: Some(Arc::default()) }
    }

    fn push(&self, line: &str, error: bool) {
        match &self.captured {
            Some(lines) => lines.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(line.to_string()),
            None if error => eprintln!("{line}"),
            None => println!("{line}"),
        }
    }

    pub fn out(&self, line: &str) {
        self.push(line, false);
    }

    pub fn err(&self, line: &str) {
        self.push(line, true);
    }

    /// Captured lines (stdout and stderr together), for tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn text(&self) -> String {
        self.captured
            .as_ref()
            .map(|lines| lines.lock().unwrap_or_else(std::sync::PoisonError::into_inner).join("\n"))
            .unwrap_or_default()
    }
}

pub type ReadSecret = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

#[derive(Clone)]
pub struct Context {
    pub machine: Machine,
    pub console: Console,
    pub keys: Arc<dyn KeyStore>,
    pub spawn: Spawn,
    pub which: Which,
    pub tmp_root: PathBuf,
    /// The running executable, which browsers start as the native host.
    pub exec_path: PathBuf,
    /// Reads a secret typed by the user (hidden) or piped in.
    pub read_secret: ReadSecret,
    pub version: String,
    /// Tracing variables removed at startup (reported by doctor).
    pub cleared_tracing: Vec<String>,
}

fn read_secret(prompt: &str) -> Option<String> {
    use std::io::{IsTerminal, Read};
    if std::io::stdin().is_terminal() {
        return rpassword::prompt_password(prompt).ok();
    }
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).ok()?;
    Some(text)
}

/// The real machine: environment (with tracing cleared), keychain, processes, stdio.
pub fn system_context() -> Context {
    let mut env: Env = std::env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
        .collect();
    let cleared_tracing = clear_tracing(&mut env);
    let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let keys: Arc<dyn KeyStore> = match env.get("CLAYMOD_BRIDGE_NO_KEYCHAIN").map(String::as_str) {
        Some("1") => Arc::new(EnvOnlyKeyStore),
        _ => Arc::new(OsKeyStore),
    };
    let exec_path = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("claymod-bridge"));
    Context {
        machine: Machine { platform: Platform::current(), home, env },
        console: Console::default(),
        keys,
        spawn: system_spawn(),
        which: Arc::new(|command: &str, path: &str| crate::runners::locate::system_which(command, path)),
        tmp_root: std::env::temp_dir(),
        exec_path: std::fs::canonicalize(&exec_path).unwrap_or(exec_path),
        read_secret: Arc::new(read_secret),
        version: env!("CARGO_PKG_VERSION").to_string(),
        cleared_tracing,
    }
}

#[cfg(test)]
pub mod test_support {
    use super::*;
    use crate::keys::MemoryKeyStore;
    use crate::runners::spawn::SpawnResult;

    /// A machine under a temporary home, with no agents and an in-memory keychain.
    pub fn test_context(home: &std::path::Path) -> Context {
        let env: Env = [("PATH".to_string(), "/usr/bin".to_string())].into();
        Context {
            machine: Machine { platform: Platform::Linux, home: home.to_path_buf(), env },
            console: Console::capture(),
            keys: Arc::new(MemoryKeyStore::default()),
            spawn: Arc::new(|_, _| Box::pin(async { SpawnResult::default() })),
            which: Arc::new(|_: &str, _: &str| None),
            tmp_root: home.to_path_buf(),
            exec_path: home.join("bin").join("claymod-bridge"),
            read_secret: Arc::new(|_: &str| None),
            version: "9.9.9".into(),
            cleared_tracing: vec![],
        }
    }

    /// A fresh temporary folder, removed when dropped.
    pub struct TempHome(pub PathBuf);

    impl TempHome {
        pub fn new() -> Self {
            let dir = crate::fsutil::make_temp_dir(&std::env::temp_dir(), "claymod-test-").unwrap();
            Self(dir)
        }
    }

    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}
