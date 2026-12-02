//! The CLI's commands. Chrome starts the host with the extension's origin as first argument.

pub mod doctor;
pub mod host;
pub mod install;
pub mod install_plan;
pub mod keys;

use crate::context::Context;

const COMMANDS: [(&str, &str); 6] = [
    ("install", "Register the bridge with your browsers for the Claymod extension"),
    ("uninstall", "Remove the registration, settings and saved keys"),
    ("doctor", "Check the setup and which agent CLIs can run"),
    ("keys", "Save or delete agent API keys in the system keychain"),
    ("host", "Native messaging host (the browser starts it)"),
    ("mcp", "MCP server: lets agents read the page and propose mods (you approve)"),
];

pub fn usage() -> String {
    let width = COMMANDS.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    let mut lines = vec!["Usage: claymod-bridge <command>".to_string(), String::new(), "Commands:".into()];
    lines.extend(COMMANDS.iter().map(|(name, summary)| format!("  {name:<width$}  {summary}")));
    lines.push(String::new());
    lines.push("Run 'claymod-bridge <command> --help' for details.".into());
    lines.join("\n")
}

pub async fn run(args: &[String], context: &Context) -> i32 {
    let Some((command, rest)) = args.split_first() else {
        context.console.out(&usage());
        return 0;
    };
    match command.as_str() {
        "--help" | "-h" => {
            context.console.out(&usage());
            0
        }
        "--version" | "-v" => {
            context.console.out(&context.version);
            0
        }
        origin if origin.starts_with("chrome-extension://") => host::host(args, context).await,
        "install" => install::install(rest, context).await,
        "uninstall" => install::uninstall(rest, context).await,
        "doctor" => doctor::doctor(rest, context).await,
        "keys" => keys::keys(rest, context).await,
        "host" => host::host(rest, context).await,
        "mcp" => host::mcp(rest, context).await,
        unknown => {
            context.console.err(&format!(
                "Unknown command \"{unknown}\". Run 'claymod-bridge --help' to see the available commands."
            ));
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::test_support::{TempHome, test_context};

    #[tokio::test]
    async fn prints_usage_version_and_rejects_unknown_commands() {
        let home = TempHome::new();
        let context = test_context(&home.0);
        assert_eq!(run(&[], &context).await, 0);
        assert_eq!(run(&["--version".into()], &context).await, 0);
        assert_eq!(run(&["frobnicate".into()], &context).await, 2);
        let text = context.console.text();
        assert!(text.contains("  install    Register the bridge"), "{text}");
        assert!(text.contains("9.9.9"));
        assert!(text.contains("Unknown command \"frobnicate\""));
    }

    #[tokio::test]
    async fn the_host_refuses_extensions_that_were_not_installed() {
        let home = TempHome::new();
        let context = test_context(&home.0);
        assert_eq!(run(&["chrome-extension://zzzz/".into()], &context).await, 1);
        assert!(context.console.text().contains("Refusing chrome-extension://zzzz/"));
    }
}
