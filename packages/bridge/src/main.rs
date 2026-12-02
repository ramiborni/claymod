//! claymod-bridge: lets the Claymod extension run local AI agents (native messaging host), and
//! lets agents use Claymod (MCP server). See docs/bridge.md.

mod browsers;
mod commands;
mod config;
mod context;
mod env;
mod fsutil;
mod host;
mod keys;
mod link;
mod mcp;
mod platform;
mod protocol;
mod runners;
mod sandboxed;
mod shared;

fn main() {
    // The context reads the environment with LANGSMITH_* / LANGCHAIN_* already removed, so no
    // agent this bridge starts can send traces.
    let context = context::system_context();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!(
                "claymod-bridge couldn't start ({error}). Check that your system isn't out of memory or threads."
            );
            std::process::exit(1);
        }
    };
    let code = runtime.block_on(commands::run(&args, &context));
    // Don't wait for blocked stdin readers (the host's or MCP's) once the command is done.
    runtime.shutdown_timeout(std::time::Duration::from_millis(100));
    std::process::exit(code);
}
