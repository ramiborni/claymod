//! Browsers in a Flatpak or Snap sandbox can't start a native messaging host on the host system
//! directly. A Flatpak browser starts the bridge through a wrapper in its own folder that runs
//! `flatpak-spawn --host`, which needs permission to talk to org.freedesktop.Flatpak. A Snap
//! browser can't run outside programs at all, so Claymod only warns about it.

use crate::browsers::{Browser, SNAP_BROWSERS, flatpak_app_dir};
use crate::platform::{Machine, Platform};
use std::path::{Path, PathBuf};

fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Inside the app's own folder, so the sandboxed browser can execute it.
pub fn wrapper_path(app_id: &str, home: &Path) -> PathBuf {
    flatpak_app_dir(app_id, home).join("data").join("claymod").join("claymod-bridge-host")
}

/// The manifest's path must be the wrapper itself: Flatpak browsers break on manifest "args".
/// --watch-bus stops the bridge when the browser ends the flatpak-spawn process.
pub fn wrapper_script(host_path: &str) -> String {
    format!("#!/bin/sh\nexec flatpak-spawn --host --watch-bus {} \"$@\"\n", sh_quote(host_path))
}

pub fn override_command(app_id: &str) -> String {
    format!("flatpak override --user --talk-name=org.freedesktop.Flatpak {app_id}")
}

/// Whether a user or system override lets the browser run `flatpak-spawn --host`.
pub fn has_host_access(browser: Browser, machine: &Machine) -> bool {
    let Some(app) = browser.flatpak() else { return true };
    let data_home = machine.var("XDG_DATA_HOME").unwrap_or_else(|| machine.home.join(".local").join("share"));
    [data_home.join("flatpak/overrides").join(app.app_id), PathBuf::from("/var/lib/flatpak/overrides").join(app.app_id)]
        .iter()
        .filter_map(|file| std::fs::read_to_string(file).ok())
        .any(|text| text.lines().any(|line| line.trim() == "org.freedesktop.Flatpak=talk"))
}

/// Snap browsers found in the user's home, for the warning below.
pub fn snap_browsers(machine: &Machine) -> Vec<&'static str> {
    if machine.platform != Platform::Linux {
        return vec![];
    }
    SNAP_BROWSERS
        .iter()
        .filter(|(name, _)| machine.home.join("snap").join(name).exists())
        .map(|(_, label)| *label)
        .collect()
}

pub fn snap_warning(label: &str) -> String {
    format!(
        "! {label} from Snap can't start claymod-bridge: Snap blocks programs outside the snap. Install {label} from its own website (.deb/.rpm) or from Flathub instead, then run 'claymod-bridge install' again."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wrapper_starts_the_bridge_outside_the_sandbox() {
        assert_eq!(
            wrapper_script("/opt/claymod's/claymod-bridge"),
            "#!/bin/sh\nexec flatpak-spawn --host --watch-bus '/opt/claymod'\\''s/claymod-bridge' \"$@\"\n"
        );
    }
}
