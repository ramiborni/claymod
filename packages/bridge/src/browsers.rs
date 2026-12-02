//! Where each Chromium-based browser looks for user-level native messaging hosts.
//!
//! Sources: Chrome https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging,
//! Edge https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging,
//! Brave brave-core app/brave_main_delegate.cc (on macOS it reads Chrome's folder; on Linux its
//! own profile folder), Chromium launch_context_win.cc (on Windows every non-Edge Chromium
//! browser reads HKCU Chromium, then HKCU Google\Chrome), Opera
//! https://help.opera.com/en/extensions/message-passing/ (Chrome's locations), and KeePassXC's
//! NativeMessageInstaller.cpp as a cross-check for Vivaldi.

use crate::platform::{Machine, Platform};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    Chrome,
    Chromium,
    ChromeForTesting,
    Brave,
    Edge,
    Vivaldi,
    Opera,
    ChromeFlatpak,
    ChromiumFlatpak,
    BraveFlatpak,
    EdgeFlatpak,
    VivaldiFlatpak,
}

pub struct FlatpakApp {
    pub app_id: &'static str,
    /// The browser's profile folder inside ~/.var/app/<id>/config.
    pub profile: &'static str,
}

const CHROME_KEY: &str = "Software\\Google\\Chrome";

impl Browser {
    pub const ALL: [Browser; 12] = [
        Self::Chrome,
        Self::Chromium,
        Self::ChromeForTesting,
        Self::Brave,
        Self::Edge,
        Self::Vivaldi,
        Self::Opera,
        Self::ChromeFlatpak,
        Self::ChromiumFlatpak,
        Self::BraveFlatpak,
        Self::EdgeFlatpak,
        Self::VivaldiFlatpak,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Chrome => "chrome",
            Self::Chromium => "chromium",
            Self::ChromeForTesting => "chrome-for-testing",
            Self::Brave => "brave",
            Self::Edge => "edge",
            Self::Vivaldi => "vivaldi",
            Self::Opera => "opera",
            Self::ChromeFlatpak => "chrome-flatpak",
            Self::ChromiumFlatpak => "chromium-flatpak",
            Self::BraveFlatpak => "brave-flatpak",
            Self::EdgeFlatpak => "edge-flatpak",
            Self::VivaldiFlatpak => "vivaldi-flatpak",
        }
    }

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Chrome => "Chrome",
            Self::Chromium => "Chromium",
            Self::ChromeForTesting => "Chrome for Testing",
            Self::Brave => "Brave",
            Self::Edge => "Edge",
            Self::Vivaldi => "Vivaldi",
            Self::Opera => "Opera",
            Self::ChromeFlatpak => "Chrome (Flatpak)",
            Self::ChromiumFlatpak => "Chromium (Flatpak)",
            Self::BraveFlatpak => "Brave (Flatpak)",
            Self::EdgeFlatpak => "Edge (Flatpak)",
            Self::VivaldiFlatpak => "Vivaldi (Flatpak)",
        }
    }

    pub fn flatpak(self) -> Option<FlatpakApp> {
        let (app_id, profile) = match self {
            Self::ChromeFlatpak => ("com.google.Chrome", "google-chrome"),
            Self::ChromiumFlatpak => ("org.chromium.Chromium", "chromium"),
            Self::BraveFlatpak => ("com.brave.Browser", "BraveSoftware/Brave-Browser"),
            Self::EdgeFlatpak => ("com.microsoft.Edge", "microsoft-edge"),
            Self::VivaldiFlatpak => ("com.vivaldi.Vivaldi", "vivaldi"),
            _ => return None,
        };
        Some(FlatpakApp { app_id, profile })
    }

    /// Browsers offered on this OS. Chrome for Testing has no documented Windows registry key.
    pub fn available(platform: Platform) -> Vec<Browser> {
        Self::ALL
            .into_iter()
            .filter(|b| match platform {
                Platform::Linux => true,
                Platform::MacOs => b.flatpak().is_none(),
                Platform::Windows => b.flatpak().is_none() && *b != Self::ChromeForTesting,
            })
            .collect()
    }

    /// The browser's own data folder; when it exists, the browser is installed.
    pub fn profile_dir(self, machine: &Machine) -> PathBuf {
        if let Some(app) = self.flatpak() {
            return flatpak_app_dir(app.app_id, &machine.home).join("config").join(app.profile);
        }
        match machine.platform {
            Platform::Linux => machine.xdg_config().join(match self {
                Self::Chrome => "google-chrome",
                Self::Chromium => "chromium",
                Self::ChromeForTesting => "google-chrome-for-testing",
                Self::Brave => "BraveSoftware/Brave-Browser",
                Self::Edge => "microsoft-edge",
                Self::Vivaldi => "vivaldi",
                _ => "opera",
            }),
            Platform::MacOs => machine.app_support().join(match self {
                Self::Chrome => "Google/Chrome",
                Self::Chromium => "Chromium",
                Self::ChromeForTesting => "Google/ChromeForTesting",
                Self::Brave => "BraveSoftware/Brave-Browser",
                Self::Edge => "Microsoft Edge",
                Self::Vivaldi => "Vivaldi",
                _ => "com.operasoftware.Opera",
            }),
            Platform::Windows => match self {
                Self::Opera => machine.app_data().join("Opera Software").join("Opera Stable"),
                _ => machine.local_app_data().join(match self {
                    Self::Chrome => "Google\\Chrome\\User Data",
                    Self::Chromium => "Chromium\\User Data",
                    Self::Brave => "BraveSoftware\\Brave-Browser\\User Data",
                    Self::Edge => "Microsoft\\Edge\\User Data",
                    _ => "Vivaldi\\User Data",
                }),
            },
        }
    }

    /// Folders whose NativeMessagingHosts subfolder gets the manifest (macOS and Linux).
    /// Brave on macOS and Opera read Chrome's folder; both are written to be safe.
    pub fn manifest_dirs(self, machine: &Machine) -> Vec<PathBuf> {
        let own = self.profile_dir(machine);
        let chrome = Self::Chrome.profile_dir(machine);
        match (machine.platform, self) {
            (Platform::MacOs, Self::Brave | Self::Opera) => vec![chrome, own],
            (Platform::Linux, Self::Opera) => vec![own, chrome],
            _ => vec![own],
        }
    }

    /// Windows: the HKCU key (under ...\NativeMessagingHosts\<host>) the browser reads.
    pub fn registry_vendor_key(self) -> &'static str {
        match self {
            Self::Chromium => "Software\\Chromium",
            Self::Edge => "Software\\Microsoft\\Edge",
            _ => CHROME_KEY,
        }
    }
}

/// The Flatpak app's own folder, which it can read from inside its sandbox at the same path.
pub fn flatpak_app_dir(app_id: &str, home: &Path) -> PathBuf {
    home.join(".var").join("app").join(app_id)
}

/// Snap browsers can't start programs outside the snap, so they're detected only to warn.
pub const SNAP_BROWSERS: [(&str, &str); 4] =
    [("chromium", "Chromium"), ("brave", "Brave"), ("opera", "Opera"), ("vivaldi", "Vivaldi")];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Env;

    fn machine(platform: Platform, home: &str) -> Machine {
        Machine { platform, home: PathBuf::from(home), env: Env::new() }
    }

    #[test]
    fn brave_on_linux_uses_its_own_profile_folder() {
        let m = machine(Platform::Linux, "/home/me");
        assert_eq!(
            Browser::Brave.manifest_dirs(&m),
            vec![PathBuf::from("/home/me/.config/BraveSoftware/Brave-Browser")]
        );
    }

    #[test]
    fn brave_on_macos_reads_chromes_folder() {
        let m = machine(Platform::MacOs, "/Users/me");
        let dirs = Browser::Brave.manifest_dirs(&m);
        assert_eq!(dirs[0], PathBuf::from("/Users/me/Library/Application Support/Google/Chrome"));
    }

    #[test]
    fn windows_keys_follow_chromium_lookup() {
        assert_eq!(Browser::Edge.registry_vendor_key(), "Software\\Microsoft\\Edge");
        assert_eq!(Browser::Brave.registry_vendor_key(), "Software\\Google\\Chrome");
        assert_eq!(Browser::Chromium.registry_vendor_key(), "Software\\Chromium");
    }

    #[test]
    fn flatpak_browsers_are_linux_only() {
        assert!(Browser::available(Platform::Linux).contains(&Browser::BraveFlatpak));
        assert!(!Browser::available(Platform::MacOs).contains(&Browser::BraveFlatpak));
        assert!(!Browser::available(Platform::Windows).contains(&Browser::ChromeForTesting));
    }

    #[test]
    fn every_id_round_trips() {
        for browser in Browser::ALL {
            assert_eq!(Browser::parse(browser.id()), Some(browser));
        }
    }
}
