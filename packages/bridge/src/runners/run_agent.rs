//! Runs one agent in a fresh temporary folder, with a timeout, and parses its answer.

use super::command_line::{CommandLineError, command_line};
use super::locate::{common_bin_dirs, search_path};
use super::spawn::{Spawn, SpawnRequest};
use super::{AgentOutput, Parsed, RunContext, RunInput, Runner, path_string};
use crate::env::{AgentEnv, Env, agent_env, path_key};
use crate::keys::{KEYCHAIN_HELP, KeyStore};
use crate::platform::Machine;
use crate::protocol::{Auth, BridgeError, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub type Which = Arc<dyn Fn(&str, &str) -> Option<String> + Send + Sync>;

#[derive(Clone)]
pub struct AgentDeps {
    pub machine: Machine,
    /// PATH saved by `claymod-bridge install`, searched first.
    pub saved_path: Option<String>,
    pub tmp_root: PathBuf,
    pub spawn: Spawn,
    pub which: Which,
    pub keys: Arc<dyn KeyStore>,
}

pub fn agent_search_path(machine: &Machine, saved_path: Option<&str>) -> String {
    let mut parts = vec![saved_path.map(String::from), machine.env.get(&path_key(&machine.env)).cloned()];
    parts.extend(common_bin_dirs(machine).iter().map(|d| Some(path_string(d))));
    search_path(&parts, machine.platform)
}

fn not_found(runner: &Runner) -> BridgeError {
    BridgeError::new(
        ErrorKind::AgentNotFound,
        format!(
            "Couldn't find {} ('{cmd}'). Install it, then run 'claymod-bridge install' again from a terminal where '{cmd}' works, so the bridge remembers that PATH.",
            runner.id.label(),
            cmd = runner.command
        ),
    )
}

async fn api_key_for(runner: &Runner, deps: &AgentDeps) -> Result<String, BridgeError> {
    let keys = deps.keys.clone();
    let id = runner.id;
    let stored = tokio::task::spawn_blocking(move || keys.get(id)).await.unwrap_or(Err(crate::keys::KeychainError));
    let keychain_failed = stored.is_err();
    if let Some(key) = stored.ok().flatten().or_else(|| deps.machine.env.get(runner.key_env).cloned()) {
        return Ok(key);
    }
    if keychain_failed {
        return Err(BridgeError::new(ErrorKind::Keychain, KEYCHAIN_HELP));
    }
    Err(BridgeError::new(
        ErrorKind::Auth,
        format!(
            "No API key saved for {}. Add one in Claymod settings (Local agent), or run 'claymod-bridge keys set {}'.",
            runner.id.label(),
            runner.id.as_str()
        ),
    ))
}

fn command_error(runner: &Runner, error: CommandLineError) -> BridgeError {
    let label = runner.id.label();
    match error {
        CommandLineError::UnsafeForCmd => BridgeError::new(
            ErrorKind::BadRequest,
            format!(
                "{label} is installed as a .cmd script, which can't be started safely with this request. Install its native .exe build instead."
            ),
        ),
        CommandLineError::TooLong => BridgeError::new(
            ErrorKind::TooLarge,
            format!("This page is too large to send to {label}. Pick an element to focus on, or use another agent."),
        ),
    }
}

/// Removes the temporary folder however the run ends.
struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub async fn run_agent(runner: &Runner, input: &RunInput, deps: &AgentDeps, cancel: &CancellationToken) -> Parsed {
    let path = agent_search_path(&deps.machine, deps.saved_path.as_deref());
    let executable = (deps.which)(runner.command, &path).ok_or_else(|| not_found(runner))?;
    let key = match input.auth {
        Auth::ApiKey => Some(api_key_for(runner, deps).await?),
        Auth::Cli => None,
    };
    let work =
        TempDir(crate::fsutil::make_temp_dir(&deps.tmp_root, "claymod-agent-").map_err(|e| {
            BridgeError::new(ErrorKind::AgentFailed, format!("Couldn't create a temporary folder: {e}"))
        })?);
    let home_dir = work.0.join("home");
    let invocation = (runner.invocation)(input, &RunContext { work_dir: &work.0, home_dir: &home_dir });
    write_files(&work.0, &home_dir, &invocation.files)
        .map_err(|e| BridgeError::new(ErrorKind::AgentFailed, format!("Couldn't prepare the agent's files: {e}")))?;
    let command =
        command_line(&executable, &invocation.args, deps.machine.platform).map_err(|e| command_error(runner, e))?;

    let mut extra: Env = invocation.env.clone();
    if let Some(key) = key {
        extra.insert(runner.key_env.into(), key);
    }
    let home = path_string(&home_dir);
    let env =
        agent_env(AgentEnv { base: &deps.machine.env, auth: input.auth, home_dir: &home, path: &path, extra: &extra });
    let request = SpawnRequest { command, cwd: work.0.clone(), env, stdin: invocation.stdin.clone() };

    let run = CancellationToken::new();
    let process = (deps.spawn)(request, run.clone());
    tokio::pin!(process);
    let timeout = tokio::time::sleep(Duration::from_millis(input.timeout_ms));
    let output = tokio::select! {
        output = &mut process => output,
        _ = cancel.cancelled() => {
            run.cancel();
            process.await;
            return Err(BridgeError::new(ErrorKind::Cancelled, "Cancelled."));
        }
        _ = timeout => {
            run.cancel();
            process.await;
            return Err(BridgeError::new(
                ErrorKind::Timeout,
                format!(
                    "{} didn't answer within {} seconds. Try again, or ask for a smaller change.",
                    runner.id.label(),
                    (input.timeout_ms as f64 / 1000.0).round()
                ),
            ));
        }
    };
    let output_file = invocation.output_file.and_then(|file| std::fs::read_to_string(work.0.join(file)).ok());
    (runner.parse)(
        &AgentOutput { exit_code: output.exit_code, stdout: output.stdout, stderr: output.stderr, output_file },
        input,
    )
}

fn write_files(
    work_dir: &Path,
    home_dir: &Path,
    files: &std::collections::BTreeMap<String, String>,
) -> std::io::Result<()> {
    std::fs::create_dir(home_dir)?;
    crate::fsutil::set_mode(home_dir, 0o700)?;
    for (relative, content) in files {
        crate::fsutil::write_private(&work_dir.join(relative), content)?;
    }
    Ok(())
}
