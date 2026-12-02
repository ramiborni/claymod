//! Environment handling: no tracing variables ever reach an agent, and API-key mode gets a
//! minimal environment with an empty HOME so the CLI can't find the user's own sign-in.

use crate::protocol::Auth;
use std::collections::BTreeMap;

pub type Env = BTreeMap<String, String>;

/// LangChain sends traces to LangSmith when these are set. Claymod has no telemetry.
pub fn is_tracing(key: &str) -> bool {
    key.starts_with("LANGSMITH_") || key.starts_with("LANGCHAIN_")
}

/// Removes tracing variables and returns their names, for `doctor` to report.
pub fn clear_tracing(env: &mut Env) -> Vec<String> {
    let removed: Vec<String> = env.keys().filter(|key| is_tracing(key)).cloned().collect();
    for key in &removed {
        env.remove(key);
    }
    removed
}

/// Enough for a CLI to run (paths, locale, temp dirs, proxies, certificates), nothing personal.
const ALLOWED: &[&str] = &[
    "PATH",
    "Path",
    "PATHEXT",
    "SystemRoot",
    "SYSTEMROOT",
    "windir",
    "ComSpec",
    "TEMP",
    "TMP",
    "TMPDIR",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TERM",
    "TZ",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "https_proxy",
    "http_proxy",
    "no_proxy",
    "NODE_EXTRA_CA_CERTS",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
];

/// Windows spells it "Path"; keep whatever spelling the environment uses.
pub fn path_key(env: &Env) -> String {
    env.keys().find(|key| key.eq_ignore_ascii_case("PATH")).cloned().unwrap_or_else(|| "PATH".into())
}

pub struct AgentEnv<'a> {
    pub base: &'a Env,
    pub auth: Auth,
    pub home_dir: &'a str,
    pub path: &'a str,
    pub extra: &'a Env,
}

/// CLI mode passes the environment through (minus tracing), because the user's own setup is
/// what authenticates the CLI. API-key mode keeps only ALLOWED and points HOME at an empty folder.
pub fn agent_env(options: AgentEnv) -> Env {
    let mut env: Env = options
        .base
        .iter()
        .filter(|(key, _)| !is_tracing(key))
        .filter(|(key, _)| options.auth == Auth::Cli || ALLOWED.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    if options.auth == Auth::ApiKey {
        env.insert("HOME".into(), options.home_dir.into());
        env.insert("USERPROFILE".into(), options.home_dir.into());
        env.insert("XDG_CONFIG_HOME".into(), format!("{}/.config", options.home_dir));
    }
    env.insert(path_key(options.base), options.path.into());
    env.extend(options.extra.iter().map(|(k, v)| (k.clone(), v.clone())));
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> Env {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn clears_langsmith_and_langchain_variables() {
        let mut base = env(&[("LANGSMITH_TRACING", "true"), ("LANGCHAIN_API_KEY", "k"), ("PATH", "/bin")]);
        assert_eq!(clear_tracing(&mut base), vec!["LANGCHAIN_API_KEY", "LANGSMITH_TRACING"]);
        assert_eq!(base, env(&[("PATH", "/bin")]));
    }

    #[test]
    fn api_key_mode_passes_a_minimal_environment_with_an_empty_home() {
        let base =
            env(&[("PATH", "/bin"), ("HOME", "/home/me"), ("AWS_SECRET", "s"), ("LANG", "en"), ("LANGSMITH_X", "1")]);
        let extra = env(&[("CODEX_API_KEY", "k")]);
        let result = agent_env(AgentEnv {
            base: &base,
            auth: Auth::ApiKey,
            home_dir: "/tmp/h",
            path: "/saved:/bin",
            extra: &extra,
        });
        assert_eq!(
            result,
            env(&[
                ("PATH", "/saved:/bin"),
                ("LANG", "en"),
                ("HOME", "/tmp/h"),
                ("USERPROFILE", "/tmp/h"),
                ("XDG_CONFIG_HOME", "/tmp/h/.config"),
                ("CODEX_API_KEY", "k"),
            ])
        );
    }

    #[test]
    fn cli_mode_keeps_the_users_environment_except_tracing() {
        let base = env(&[("PATH", "/bin"), ("HOME", "/home/me"), ("CLAUDE_CONFIG_DIR", "/c"), ("LANGCHAIN_X", "1")]);
        let result =
            agent_env(AgentEnv { base: &base, auth: Auth::Cli, home_dir: "/tmp/h", path: "/bin", extra: &Env::new() });
        assert_eq!(result, env(&[("PATH", "/bin"), ("HOME", "/home/me"), ("CLAUDE_CONFIG_DIR", "/c")]));
    }
}
