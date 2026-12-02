//! Pure: the files and registry entries `install` writes, so it is tested without touching disk.

use crate::browsers::Browser;
use crate::platform::{Machine, Platform};
use crate::runners::path_string;
use crate::sandboxed::{wrapper_path, wrapper_script};
use crate::shared::SHARED;
use serde_json::json;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct InstallFile {
    pub path: PathBuf,
    pub content: String,
    pub mode: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RegistryEntry {
    pub key: String,
    pub manifest: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstallPlan {
    pub files: Vec<InstallFile>,
    /// Windows only: registry keys whose default value points at a manifest.
    pub registry: Vec<RegistryEntry>,
}

/// A Chrome extension ID: 32 letters a–p.
pub fn is_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

fn manifest_name() -> String {
    format!("{}.json", SHARED.host_name)
}

/// Every manifest a browser reads. On Windows one file in Claymod's folder, found via the registry.
pub fn manifest_paths(browser: Browser, machine: &Machine) -> Vec<PathBuf> {
    if machine.platform == Platform::Windows {
        return vec![machine.config_dir().join(format!("{}.{}.json", SHARED.host_name, browser.id()))];
    }
    browser
        .manifest_dirs(machine)
        .into_iter()
        .map(|dir| dir.join("NativeMessagingHosts").join(manifest_name()))
        .collect()
}

pub fn registry_key(browser: Browser) -> String {
    format!("HKCU\\{}\\NativeMessagingHosts\\{}", browser.registry_vendor_key(), SHARED.host_name)
}

fn manifest(path: &str, extension_ids: &[String]) -> String {
    let origins: Vec<String> = extension_ids.iter().map(|id| format!("chrome-extension://{id}/")).collect();
    let manifest = json!({
        "name": SHARED.host_name,
        "description": "Claymod bridge: runs local AI agents for the Claymod extension",
        "path": path,
        "type": "stdio",
        "allowed_origins": origins,
    });
    serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n"
}

pub fn plan_install(machine: &Machine, host_path: &str, browsers: &[Browser], extension_ids: &[String]) -> InstallPlan {
    let mut files = Vec::new();
    for browser in browsers {
        // A Flatpak browser starts a wrapper in its own folder, which leaves the sandbox.
        let mut path = host_path.to_string();
        if let Some(app) = browser.flatpak() {
            let wrapper = wrapper_path(app.app_id, &machine.home);
            path = path_string(&wrapper);
            files.push(InstallFile { path: wrapper, content: wrapper_script(host_path), mode: 0o755 });
        }
        for manifest_path in manifest_paths(*browser, machine) {
            if !files.iter().any(|file| file.path == manifest_path) {
                files.push(InstallFile { path: manifest_path, content: manifest(&path, extension_ids), mode: 0o644 });
            }
        }
    }
    let registry = match machine.platform {
        Platform::Windows => browsers
            .iter()
            .map(|browser| RegistryEntry {
                key: registry_key(*browser),
                manifest: manifest_paths(*browser, machine).remove(0),
            })
            .collect(),
        _ => vec![],
    };
    InstallPlan { files, registry }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::Env;
    use serde_json::Value;

    fn machine(platform: Platform) -> Machine {
        let env: Env = [("APPDATA".to_string(), "C:\\Users\\ada\\AppData\\Roaming".to_string())].into();
        Machine { platform, home: PathBuf::from("/home/ada"), env }
    }

    const ID: &str = "abcdefghijklmnopabcdefghijklmnop";

    #[test]
    fn validates_extension_ids() {
        assert!(is_extension_id(ID));
        assert!(!is_extension_id("abcdefghijklmnopabcdefghijklmnoq"));
        assert!(!is_extension_id("abc"));
    }

    #[test]
    fn writes_a_manifest_that_allows_only_the_given_extensions() {
        let plan = plan_install(&machine(Platform::Linux), "/usr/bin/claymod-bridge", &[Browser::Chrome], &[ID.into()]);
        assert_eq!(plan.files.len(), 1);
        let file = &plan.files[0];
        assert_eq!(
            file.path,
            PathBuf::from("/home/ada/.config/google-chrome/NativeMessagingHosts/claymod.bridge.json")
        );
        let manifest: Value = serde_json::from_str(&file.content).unwrap();
        assert_eq!(manifest["path"], "/usr/bin/claymod-bridge");
        assert_eq!(manifest["type"], "stdio");
        assert_eq!(manifest["allowed_origins"], json!([format!("chrome-extension://{ID}/")]));
        assert!(plan.registry.is_empty());
    }

    #[test]
    fn registers_brave_in_its_own_folder_on_linux() {
        let plan = plan_install(&machine(Platform::Linux), "/b", &[Browser::Brave], &[ID.into()]);
        assert_eq!(
            plan.files[0].path,
            PathBuf::from("/home/ada/.config/BraveSoftware/Brave-Browser/NativeMessagingHosts/claymod.bridge.json")
        );
    }

    #[test]
    fn flatpak_browsers_start_a_wrapper_inside_their_folder() {
        let plan =
            plan_install(&machine(Platform::Linux), "/usr/bin/claymod-bridge", &[Browser::BraveFlatpak], &[ID.into()]);
        let wrapper = &plan.files[0];
        assert_eq!(
            wrapper.path,
            PathBuf::from("/home/ada/.var/app/com.brave.Browser/data/claymod/claymod-bridge-host")
        );
        assert_eq!(wrapper.mode, 0o755);
        assert!(wrapper.content.contains("flatpak-spawn --host --watch-bus '/usr/bin/claymod-bridge'"));
        let manifest: Value = serde_json::from_str(&plan.files[1].content).unwrap();
        assert_eq!(manifest["path"], path_string(&wrapper.path));
    }

    #[test]
    fn windows_points_registry_keys_at_manifests_in_claymods_folder() {
        let plan =
            plan_install(&machine(Platform::Windows), "C:\\c.exe", &[Browser::Edge, Browser::Brave], &[ID.into()]);
        let keys: Vec<&str> = plan.registry.iter().map(|entry| entry.key.as_str()).collect();
        assert_eq!(
            keys,
            vec![
                "HKCU\\Software\\Microsoft\\Edge\\NativeMessagingHosts\\claymod.bridge",
                "HKCU\\Software\\Google\\Chrome\\NativeMessagingHosts\\claymod.bridge"
            ]
        );
        assert!(path_string(&plan.registry[0].manifest).ends_with("claymod.bridge.edge.json"));
    }
}
