//! `keys`: save, list or delete agent API keys in the system keychain.

use crate::context::Context;
use crate::keys::KEYCHAIN_HELP;
use crate::protocol::AgentId;
use crate::runners::runner;

pub fn keys_help() -> String {
    let ids: Vec<&str> = AgentId::ALL.iter().map(|id| id.as_str()).collect();
    format!(
        "Usage: claymod-bridge keys <list | set <agent> | delete <agent>>

Manages API keys for agents in API-key mode, stored in the system keychain.
Agents: {}
'set' asks for the key without showing it, or reads it from stdin when piped.",
        ids.join(", ")
    )
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

pub async fn keys(args: &[String], context: &Context) -> i32 {
    let action = args.first().map(String::as_str);
    let agent = args.get(1).and_then(|id| AgentId::parse(id));
    if action == Some("list") {
        for id in AgentId::ALL {
            let store = context.keys.clone();
            let saved = matches!(blocking(move || store.get(id)).await, Some(Ok(Some(_))));
            context.console.out(&format!(
                "{} ({}): {}",
                id.label(),
                id.as_str(),
                if saved { "saved" } else { "not saved" }
            ));
        }
        return 0;
    }
    let (Some(action @ ("set" | "delete")), Some(agent)) = (action, agent) else {
        context.console.out(&keys_help());
        return if matches!(action, None | Some("--help" | "-h")) { 0 } else { 2 };
    };
    let store = context.keys.clone();
    if action == "delete" {
        return match blocking(move || store.delete(agent)).await {
            Some(Ok(deleted)) => {
                context.console.out(&if deleted {
                    format!("✓ Deleted the {} key.", agent.label())
                } else {
                    "No key was saved.".into()
                });
                0
            }
            _ => {
                context.console.err(KEYCHAIN_HELP);
                1
            }
        };
    }
    let prompt = format!("{} API key ({}): ", agent.label(), runner(agent).key_env);
    let read = context.read_secret.clone();
    let key = blocking(move || read(&prompt)).await.flatten().unwrap_or_default().trim().to_string();
    if key.is_empty() {
        context.console.err("No key entered; nothing saved.");
        return 2;
    }
    match blocking(move || store.set(agent, &key)).await {
        Some(Ok(())) => {
            context.console.out(&format!("✓ Saved the {} key in the system keychain.", agent.label()));
            0
        }
        _ => {
            context.console.err(KEYCHAIN_HELP);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::test_support::{TempHome, test_context};
    use std::sync::Arc;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[tokio::test]
    async fn saves_lists_and_deletes_a_key() {
        let home = TempHome::new();
        let mut context = test_context(&home.0);
        context.read_secret = Arc::new(|_: &str| Some(" sk-test \n".into()));
        assert_eq!(keys(&args(&["set", "codex"]), &context).await, 0);
        assert_eq!(context.keys.get(AgentId::Codex).unwrap().as_deref(), Some("sk-test"));
        assert_eq!(keys(&args(&["list"]), &context).await, 0);
        assert!(context.console.text().contains("Codex (codex): saved"));
        assert_eq!(keys(&args(&["delete", "codex"]), &context).await, 0);
        assert!(context.console.text().contains("✓ Deleted the Codex key."));
    }

    #[tokio::test]
    async fn shows_usage_for_unknown_agents_and_refuses_empty_keys() {
        let home = TempHome::new();
        let context = test_context(&home.0);
        assert_eq!(keys(&args(&["set", "nope"]), &context).await, 2);
        assert_eq!(keys(&[], &context).await, 0);
        assert_eq!(keys(&args(&["set", "gemini"]), &context).await, 2);
        assert!(context.console.text().contains("No key entered; nothing saved."));
    }
}
