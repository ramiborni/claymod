//! `host` (Chrome starts it) and `mcp` (an agent starts it).

use super::install::wants_help;
use crate::config::read_config;
use crate::context::Context;
use crate::host::agent_link::{AgentLink, agent_call_timeout};
use crate::host::dispatch::Dispatcher;
use crate::host::host_loop::run_host;
use crate::link::client::{Call, call_link};
use crate::link::paths::link_paths;
use crate::mcp::server::{CallClaymod, ClaymodServer};
use crate::runners::run_agent::AgentDeps;
use rmcp::ServiceExt;
use std::sync::Arc;

pub const HOST_HELP: &str = "Usage: claymod-bridge host

The native messaging host. Your browser starts it (with the extension's origin as the only
argument); you don't run it yourself. Use 'claymod-bridge doctor' to check the setup.";

pub const MCP_HELP: &str = "Usage: claymod-bridge mcp

An MCP server (stdio) that lets an agent read the page open in Chrome, list mods, and ask you to
preview or save a mod. Turn on “Let agents use Claymod (MCP)” in Claymod settings first.

  Claude Code:  claude mcp add claymod -- claymod-bridge mcp
  Codex:        codex mcp add claymod -- claymod-bridge mcp
  OpenCode:     see docs/mcp.md";

/// Chrome checks allowed_origins before starting the host; checking the origin again here means
/// a manifest edited by hand can't widen access without `install`.
pub async fn host(args: &[String], context: &Context) -> i32 {
    if wants_help(args) {
        context.console.out(HOST_HELP);
        return 0;
    }
    let config = read_config(&context.machine.config_dir());
    if let Some(origin) = args.iter().find(|arg| arg.starts_with("chrome-extension://")) {
        let allowed = config
            .as_ref()
            .is_some_and(|config| config.extension_ids.iter().any(|id| *origin == format!("chrome-extension://{id}/")));
        if !allowed {
            context.console.err(&format!(
                "Refusing {origin}: run 'claymod-bridge install --extension-id <id>' for this extension."
            ));
            return 1;
        }
    }
    let agents = AgentDeps {
        machine: context.machine.clone(),
        saved_path: config.and_then(|config| config.path),
        tmp_root: context.tmp_root.clone(),
        spawn: context.spawn.clone(),
        which: context.which.clone(),
        keys: context.keys.clone(),
    };
    let paths = link_paths(&context.machine);
    let version = context.version.clone();
    let console = context.console.clone();
    run_host(
        tokio::io::stdin(),
        tokio::io::stdout(),
        move |push| {
            let link = AgentLink::new(paths, Box::new(move |message| push.send(message)), agent_call_timeout());
            Arc::new(Dispatcher::new(agents, version, Some(Arc::new(link))))
        },
        move |line| console.err(line),
    )
    .await;
    0
}

/// Runs until the agent closes stdin. stdout carries MCP messages only; logs go to stderr.
pub async fn mcp(args: &[String], context: &Context) -> i32 {
    if wants_help(args) {
        context.console.out(MCP_HELP);
        return 0;
    }
    let paths = link_paths(&context.machine);
    let call: CallClaymod = Arc::new(move |tool, args, client| {
        let paths = paths.clone();
        Box::pin(async move { call_link(&paths, Call { tool, args, client }, agent_call_timeout()).await })
    });
    let server = ClaymodServer { call, version: context.version.clone() };
    match server.serve(rmcp::transport::stdio()).await {
        Ok(running) => {
            let _ = running.waiting().await;
            0
        }
        Err(error) => {
            context.console.err(&format!("The MCP connection failed to start ({error}). Restart the agent."));
            1
        }
    }
}
