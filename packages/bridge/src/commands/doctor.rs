//! `doctor`: checks the browser registration, the keychain and which agent CLIs can run.

use super::install::wants_help;
use super::install_plan::manifest_paths;
use crate::browsers::Browser;
use crate::config::read_config;
use crate::context::Context;
use crate::env::{AgentEnv, agent_env};
use crate::link::paths::link_paths;
use crate::protocol::{AgentId, Auth};
use crate::runners::run_agent::agent_search_path;
use crate::runners::spawn::SpawnRequest;
use crate::runners::{Runner, path_string, runner};
use crate::sandboxed::{has_host_access, override_command, snap_browsers, snap_warning};
use serde_json::Value;
use std::path::Path;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub const DOCTOR_HELP: &str = "Usage: claymod-bridge doctor

Checks the browser registration, the system keychain, and which agent CLIs the bridge can run.
Never prints API keys.";

const FIX_INSTALL: &str = "Fix: claymod-bridge install --extension-id <id> (Claymod settings > Local agent shows it)";

fn check_manifest(browser: Browser, path: &Path, context: &Context) -> Result<Vec<String>, String> {
    let label = browser.label();
    let shown = path_string(path);
    let manifest: Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| format!("✗ {label}: {shown} isn't valid JSON. {FIX_INSTALL}"))?;
    let program = manifest.get("path").and_then(Value::as_str).unwrap_or_default();
    if program.is_empty() || !Path::new(program).exists() {
        return Err(format!("✗ {label}: the registered program is missing ({program}). {FIX_INSTALL}"));
    }
    if let Some(app) = browser.flatpak()
        && !has_host_access(browser, &context.machine)
    {
        return Err(format!(
            "✗ {label}: can't start programs outside its sandbox. Fix: {}, then restart the browser.",
            override_command(app.app_id)
        ));
    }
    let origins: Vec<&str> = manifest
        .get("allowed_origins")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let allowed = if origins.is_empty() { "none".to_string() } else { origins.join(", ") };
    Ok(vec![format!("✓ {label}: registered ({shown})"), format!("    allowed: {allowed}")])
}

fn registration(context: &Context) -> (Vec<String>, bool) {
    let mut lines = Vec::new();
    let mut ok = false;
    for browser in Browser::available(context.machine.platform) {
        let paths = manifest_paths(browser, &context.machine);
        let Some(path) = paths.iter().find(|path| path.exists()) else {
            lines.push(format!("– {}: not registered", browser.label()));
            continue;
        };
        match check_manifest(browser, path, context) {
            Ok(found) => {
                ok = true;
                lines.extend(found);
            }
            Err(problem) => lines.push(problem),
        }
    }
    lines.extend(snap_browsers(&context.machine).into_iter().map(snap_warning));
    if !ok {
        lines.push(format!("✗ Not registered with any browser. {FIX_INSTALL}"));
    }
    (lines, ok)
}

async fn signed_in(runner: &Runner, executable: &str, path: &str, context: &Context) -> String {
    let Some(check) = runner.sign_in_check else {
        return "sign-in: run it once to check".into();
    };
    let mut command = vec![executable.to_string()];
    command.extend(check.iter().map(|arg| arg.to_string()));
    let home = path_string(&context.machine.home);
    let env = agent_env(AgentEnv {
        base: &context.machine.env,
        auth: Auth::Cli,
        home_dir: &home,
        path,
        extra: &Default::default(),
    });
    let request = SpawnRequest { command, cwd: context.tmp_root.clone(), env, stdin: String::new() };
    let cancel = CancellationToken::new();
    let exit_code = match tokio::time::timeout(Duration::from_secs(15), (context.spawn)(request, cancel.clone())).await
    {
        Ok(result) => result.exit_code,
        Err(_) => {
            cancel.cancel();
            -1
        }
    };
    if exit_code == 0 { "signed in".into() } else { format!("not signed in ({})", runner.sign_in_hint) }
}

async fn agents(context: &Context, saved_path: Option<&str>) -> (Vec<String>, usize) {
    let path = agent_search_path(&context.machine, saved_path);
    let keys = context.keys.clone();
    let saved = tokio::task::spawn_blocking(move || {
        let keychain = keys.available();
        let saved: Vec<bool> = AgentId::ALL.iter().map(|id| keychain && matches!(keys.get(*id), Ok(Some(_)))).collect();
        (keychain, saved)
    })
    .await
    .unwrap_or((false, vec![false; AgentId::ALL.len()]));
    let mut lines = vec![if saved.0 {
        "✓ System keychain available".to_string()
    } else {
        "✗ System keychain unavailable: API keys can only come from environment variables.".to_string()
    }];
    let mut found = 0;
    for (id, key_saved) in AgentId::ALL.into_iter().zip(saved.1) {
        let runner = runner(id);
        let Some(executable) = (context.which)(runner.command, &path) else {
            lines.push(format!("– {}: '{}' not found", id.label(), runner.command));
            continue;
        };
        found += 1;
        let key_note = if key_saved {
            "API key saved".to_string()
        } else if context.machine.env.contains_key(runner.key_env) {
            format!("{} set", runner.key_env)
        } else {
            "no API key".to_string()
        };
        let sign_in = signed_in(runner, &executable, &path, context).await;
        lines.push(format!("✓ {}: {executable} · {sign_in} · {key_note}", id.label()));
    }
    if found == 0 {
        lines.push(
            "✗ No agent CLI found. Install one, then run 'claymod-bridge install' again from that terminal.".into(),
        );
    }
    (lines, found)
}

pub async fn doctor(args: &[String], context: &Context) -> i32 {
    if wants_help(args) {
        context.console.out(DOCTOR_HELP);
        return 0;
    }
    let config = read_config(&context.machine.config_dir());
    let saved_path = config.as_ref().and_then(|c| c.path.as_deref());
    context.console.out(&format!("claymod-bridge {}", context.version));
    let (registered, ok) = registration(context);
    let (agent_lines, found) = agents(context, saved_path).await;
    for line in registered.iter().chain([String::new()].iter()).chain(agent_lines.iter()) {
        context.console.out(line);
    }
    let link = link_paths(&context.machine);
    context.console.out(&if link.token.exists() {
        format!("✓ Agents (MCP): Claymod is listening ({})", link.socket)
    } else {
        "– Agents (MCP): off. Turn on “Let agents use Claymod (MCP)” in Claymod settings to use 'claymod-bridge mcp'."
            .into()
    });
    if saved_path.is_none() {
        context.console.out("! No saved PATH: run 'claymod-bridge install' from a terminal where your agents work.");
    }
    if !context.cleared_tracing.is_empty() {
        context
            .console
            .out(&format!("! Cleared {}: the bridge never sends traces.", context.cleared_tracing.join(", ")));
    }
    if ok && found > 0 { 0 } else { 1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::install::install;
    use crate::context::test_support::{TempHome, test_context};
    use std::sync::Arc;

    #[tokio::test]
    async fn reports_a_missing_setup_and_fails() {
        let home = TempHome::new();
        let context = test_context(&home.0);
        assert_eq!(doctor(&[], &context).await, 1);
        let text = context.console.text();
        assert!(text.contains("– Brave: not registered"), "{text}");
        assert!(text.contains("✗ Not registered with any browser."), "{text}");
        assert!(text.contains("✗ No agent CLI found."), "{text}");
    }

    #[tokio::test]
    async fn reports_a_working_setup() {
        let home = TempHome::new();
        let mut context = test_context(&home.0);
        std::fs::create_dir_all(home.0.join("bin")).unwrap();
        std::fs::write(&context.exec_path, "").unwrap();
        context.which = Arc::new(|command: &str, _: &str| (command == "codex").then(|| "/usr/bin/codex".to_string()));
        let id = "abcdefghijklmnopabcdefghijklmnop".to_string();
        install(&["--extension-id".into(), id, "--browser".into(), "brave".into()], &context).await;
        assert_eq!(doctor(&[], &context).await, 0);
        let text = context.console.text();
        assert!(text.contains("✓ Brave: registered"), "{text}");
        assert!(text.contains("✓ Codex: /usr/bin/codex · signed in · no API key"), "{text}");
    }
}
