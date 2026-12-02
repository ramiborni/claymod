//! `install` and `uninstall`: register the bridge with every browser, or remove it.

use super::install_plan::{is_extension_id, manifest_paths, plan_install, registry_key};
use crate::browsers::Browser;
use crate::config::{BridgeConfig, read_config, write_config};
use crate::context::Context;
use crate::env::path_key;
use crate::platform::Platform;
use crate::protocol::AgentId;
use crate::runners::path_string;
use crate::runners::spawn::SpawnRequest;
use crate::sandboxed::{has_host_access, override_command, snap_browsers, snap_warning, wrapper_path};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub const INSTALL_HELP: &str = "Usage: claymod-bridge install --extension-id <id> [--browser <browser>|all]

Registers claymod-bridge with your browsers so the Claymod extension can run local agents.
  --extension-id  Claymod's extension ID (shown in Claymod settings > Local agent). Repeatable.
  --browser       One of the browsers below, or all. Repeatable.
                  Default: every installed one (or Chrome).

Browsers: chrome, chromium, brave, edge, vivaldi, opera, chrome-for-testing, and on Linux
the Flatpak builds: chrome-flatpak, chromium-flatpak, brave-flatpak, edge-flatpak,
vivaldi-flatpak. Snap browsers can't run the bridge.

Run it from a terminal where your agent CLIs (claude, codex, gemini, agy) work: the bridge
remembers this terminal's PATH, because browsers often start with a shorter one.";

pub const UNINSTALL_HELP: &str = "Usage: claymod-bridge uninstall

Removes the native messaging registration from every browser, Claymod's bridge settings and
the API keys saved in the system keychain.";

pub fn wants_help(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--help" || arg == "-h")
}

/// Runs `reg` (Windows only) with a time limit; true when it succeeded.
async fn reg(context: &Context, args: &[&str]) -> bool {
    let mut command = vec!["reg".to_string()];
    command.extend(args.iter().map(|arg| arg.to_string()));
    let request =
        SpawnRequest { command, cwd: context.tmp_root.clone(), env: context.machine.env.clone(), stdin: String::new() };
    let cancel = CancellationToken::new();
    let run = (context.spawn)(request, cancel.clone());
    match tokio::time::timeout(Duration::from_secs(15), run).await {
        Ok(result) => result.exit_code == 0,
        Err(_) => {
            cancel.cancel();
            false
        }
    }
}

struct Options {
    extension_ids: Vec<String>,
    browsers: Vec<String>,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options { extension_ids: vec![], browsers: vec![] };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        let target = match name {
            "--extension-id" => &mut options.extension_ids,
            "--browser" => &mut options.browsers,
            _ => return Err(format!("Unknown option \"{arg}\". Run 'claymod-bridge install --help'.")),
        };
        let value = inline.or_else(|| rest.next().cloned()).ok_or_else(|| format!("{name} needs a value."))?;
        target.push(value);
    }
    Ok(options)
}

fn choose_browsers(requested: &[String], context: &Context) -> Result<Vec<Browser>, String> {
    let supported = Browser::available(context.machine.platform);
    if requested.iter().any(|b| b == "all") {
        return Ok(supported);
    }
    if !requested.is_empty() {
        let ids: Vec<&str> = supported.iter().map(|b| b.id()).collect();
        return requested
            .iter()
            .map(|id| {
                Browser::parse(id)
                    .filter(|b| supported.contains(b))
                    .ok_or_else(|| format!("Unknown browser \"{id}\". Use {} or all.", ids.join(", ")))
            })
            .collect();
    }
    // Chrome for Testing is only for automated tests; its folder is often left behind by them.
    let installed: Vec<Browser> = supported
        .into_iter()
        .filter(|b| *b != Browser::ChromeForTesting && b.profile_dir(&context.machine).exists())
        .collect();
    Ok(if installed.is_empty() { vec![Browser::Chrome] } else { installed })
}

/// What a Flatpak or Snap browser still needs before it can start the bridge.
fn report_sandboxes(browsers: &[Browser], context: &Context) {
    for browser in browsers {
        let Some(app) = browser.flatpak() else { continue };
        if has_host_access(*browser, &context.machine) {
            continue;
        }
        context
            .console
            .out(&format!("! {} needs permission to start programs outside its sandbox. Run:", browser.label()));
        context.console.out(&format!("    {}", override_command(app.app_id)));
        context.console.out("  then restart the browser.");
    }
    for label in snap_browsers(&context.machine) {
        context.console.out(&snap_warning(label));
    }
}

fn write_files(plan: &super::install_plan::InstallPlan) -> std::io::Result<()> {
    for file in &plan.files {
        crate::fsutil::write_with_mode(&file.path, &file.content, file.mode)?;
    }
    Ok(())
}

pub async fn install(args: &[String], context: &Context) -> i32 {
    if wants_help(args) {
        context.console.out(INSTALL_HELP);
        return 0;
    }
    let options = match parse_options(args) {
        Ok(options) => options,
        Err(message) => {
            context.console.err(&message);
            return 2;
        }
    };
    let config_dir = context.machine.config_dir();
    let previous = read_config(&config_dir);
    let extension_ids = match (options.extension_ids.is_empty(), &previous) {
        (false, _) => options.extension_ids,
        (true, Some(previous)) => previous.extension_ids.clone(),
        (true, None) => vec![],
    };
    if extension_ids.is_empty() {
        context.console.err("Pass --extension-id <id>. Claymod settings > Local agent shows the exact command.");
        return 2;
    }
    if let Some(bad) = extension_ids.iter().find(|id| !is_extension_id(id)) {
        context.console.err(&format!(
            "\"{bad}\" isn't a Chrome extension ID (32 letters a–p). Copy it from Claymod settings > Local agent."
        ));
        return 2;
    }
    let browsers = match choose_browsers(&options.browsers, context) {
        Ok(browsers) => browsers,
        Err(message) => {
            context.console.err(&message);
            return 2;
        }
    };
    let host_path = path_string(&context.exec_path);
    let plan = plan_install(&context.machine, &host_path, &browsers, &extension_ids);
    if let Err(error) = write_files(&plan) {
        context.console.err(&format!(
            "Couldn't write the browser registration ({error}). Check the folder's permissions and try again."
        ));
        return 1;
    }
    for entry in &plan.registry {
        let manifest = path_string(&entry.manifest);
        if !reg(context, &["add", &entry.key, "/ve", "/t", "REG_SZ", "/d", &manifest, "/f"]).await {
            context.console.err(&format!(
                "Couldn't write the registry key {}. Run the command again from a normal (non-admin) terminal.",
                entry.key
            ));
            return 1;
        }
    }
    let config = BridgeConfig {
        extension_ids: extension_ids.clone(),
        browsers: browsers.iter().map(|b| b.id().to_string()).collect(),
        path: context.machine.env.get(&path_key(&context.machine.env)).cloned(),
        host_path,
    };
    if let Err(error) = write_config(&config_dir, &config) {
        context.console.err(&format!(
            "Couldn't save Claymod's bridge settings ({error}). Check the folder's permissions and try again."
        ));
        return 1;
    }
    for browser in &browsers {
        let paths: Vec<String> = manifest_paths(*browser, &context.machine).iter().map(|p| path_string(p)).collect();
        context.console.out(&format!("✓ Registered with {}: {}", browser.label(), paths.join(", ")));
    }
    context.console.out(&format!("  Allowed extension: {}", extension_ids.join(", ")));
    report_sandboxes(&browsers, context);
    context.console.out("Next: open Claymod settings, choose Local agent and click Test connection.");
    0
}

pub async fn uninstall(args: &[String], context: &Context) -> i32 {
    if wants_help(args) {
        context.console.out(UNINSTALL_HELP);
        return 0;
    }
    let machine = &context.machine;
    for browser in Browser::available(machine.platform) {
        for path in manifest_paths(browser, machine) {
            if path.exists() && std::fs::remove_file(&path).is_ok() {
                context.console.out(&format!("✓ Removed {} registration: {}", browser.label(), path_string(&path)));
            }
        }
        if let Some(app) = browser.flatpak() {
            let _ = std::fs::remove_file(wrapper_path(app.app_id, &machine.home));
        }
        if machine.platform == Platform::Windows {
            reg(context, &["delete", &registry_key(browser), "/f"]).await;
        }
    }
    for agent in AgentId::ALL {
        let keys = context.keys.clone();
        if let Ok(Ok(true)) = tokio::task::spawn_blocking(move || keys.delete(agent)).await {
            context.console.out(&format!("✓ Deleted the saved {} key", agent.as_str()));
        }
    }
    let _ = std::fs::remove_dir_all(machine.config_dir());
    context.console.out("claymod-bridge is unregistered. You can remove the claymod-bridge program now.");
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::test_support::{TempHome, test_context};

    const ID: &str = "abcdefghijklmnopabcdefghijklmnop";

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[tokio::test]
    async fn needs_an_extension_id() {
        let home = TempHome::new();
        let context = test_context(&home.0);
        assert_eq!(install(&[], &context).await, 2);
        assert!(context.console.text().contains("Pass --extension-id"));
        assert_eq!(install(&args(&["--extension-id", "nope"]), &context).await, 2);
    }

    #[tokio::test]
    async fn registers_every_installed_browser_but_not_chrome_for_testing() {
        let home = TempHome::new();
        for dir in [".config/BraveSoftware/Brave-Browser", ".config/google-chrome-for-testing", ".config/vivaldi"] {
            std::fs::create_dir_all(home.0.join(dir)).unwrap();
        }
        let context = test_context(&home.0);
        assert_eq!(install(&args(&["--extension-id", ID]), &context).await, 0);
        let text = context.console.text();
        assert!(text.contains("✓ Registered with Brave"), "{text}");
        assert!(text.contains("✓ Registered with Vivaldi"), "{text}");
        assert!(!text.contains("Chrome for Testing"), "{text}");
        assert!(home.0.join(".config/BraveSoftware/Brave-Browser/NativeMessagingHosts/claymod.bridge.json").exists());
        let config = read_config(&context.machine.config_dir()).unwrap();
        assert_eq!(config.browsers, vec!["brave", "vivaldi"]);
        assert_eq!(config.path.as_deref(), Some("/usr/bin"));
    }

    #[tokio::test]
    async fn falls_back_to_chrome_and_remembers_the_extension_id() {
        let home = TempHome::new();
        let context = test_context(&home.0);
        assert_eq!(install(&args(&[&format!("--extension-id={ID}")]), &context).await, 0);
        assert!(context.console.text().contains("✓ Registered with Chrome:"));
        assert_eq!(install(&args(&["--browser", "brave"]), &context).await, 0);
        assert_eq!(read_config(&context.machine.config_dir()).unwrap().extension_ids, vec![ID]);
    }

    #[tokio::test]
    async fn rejects_unknown_browsers_and_warns_about_snaps_and_flatpak_permissions() {
        let home = TempHome::new();
        std::fs::create_dir_all(home.0.join("snap/brave")).unwrap();
        let context = test_context(&home.0);
        assert_eq!(install(&args(&["--extension-id", ID, "--browser", "netscape"]), &context).await, 2);
        assert_eq!(install(&args(&["--extension-id", ID, "--browser", "brave-flatpak"]), &context).await, 0);
        let text = context.console.text();
        assert!(
            text.contains("flatpak override --user --talk-name=org.freedesktop.Flatpak com.brave.Browser"),
            "{text}"
        );
        assert!(text.contains("! Brave from Snap can't start claymod-bridge"), "{text}");
    }

    #[tokio::test]
    async fn uninstall_removes_registrations_keys_and_settings() {
        let home = TempHome::new();
        let context = test_context(&home.0);
        install(&args(&["--extension-id", ID, "--browser", "all"]), &context).await;
        context.keys.set(AgentId::Codex, "sk-test").unwrap();
        assert_eq!(uninstall(&[], &context).await, 0);
        let text = context.console.text();
        assert!(text.contains("✓ Removed Brave registration"), "{text}");
        assert!(text.contains("✓ Deleted the saved codex key"), "{text}");
        assert!(!context.machine.config_dir().exists());
        assert!(!home.0.join(".var/app/com.brave.Browser/data/claymod/claymod-bridge-host").exists());
    }
}
