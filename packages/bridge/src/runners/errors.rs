//! Turning a failed agent run into an error that says what to do next.

use crate::protocol::{AgentId, Auth, BridgeError, ErrorKind};
use serde_json::{Map, Value};

/// Same intent as the TypeScript AUTH_PATTERN: sign-in, auth and API-key complaints.
pub fn looks_like_auth_error(text: &str) -> bool {
    let lower = text.to_lowercase();
    let words = [
        "not logged in",
        "not signed in",
        "login",
        "log in",
        "signin",
        "sign in",
        "authenticat",
        "unauthorized",
        "unauthorised",
        "invalid api key",
        "api key missing",
        "api key is missing",
        "api key invalid",
        "api key is invalid",
        "api key not",
        "api key is not",
        "credential",
    ];
    words.iter().any(|word| lower.contains(word)) || has_word(&lower, "401")
}

fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        let boundary = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        boundary(before) && boundary(after)
    })
}

/// Last few non-empty lines: CLIs put the reason for a failure at the end.
pub fn tail(text: &str, lines: usize, max_chars: usize) -> String {
    let kept: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let kept = kept[kept.len().saturating_sub(lines)..].join(" · ");
    let count = kept.chars().count();
    if count > max_chars {
        let rest: String = kept.chars().skip(count - max_chars).collect();
        format!("…{rest}")
    } else {
        kept
    }
}

pub fn auth_error(agent: AgentId, auth: Auth, sign_in_hint: &str, detail: &str) -> BridgeError {
    let label = agent.label();
    let said = if detail.is_empty() { String::new() } else { format!(" ({label} said: {})", tail(detail, 2, 300)) };
    let message = match auth {
        Auth::Cli => format!("{label} isn't signed in. {sign_in_hint}{said}"),
        Auth::ApiKey => format!(
            "{label} rejected the API key. Save a new key in Claymod settings (Local agent) or run 'claymod-bridge keys set {}'.{said}",
            agent.as_str()
        ),
    };
    BridgeError::new(ErrorKind::Auth, message)
}

pub fn failure(agent: AgentId, detail: &str, exit_code: Option<i32>) -> BridgeError {
    let code = exit_code.map(|c| format!(" (exit code {c})")).unwrap_or_default();
    let said = if detail.is_empty() { ".".into() } else { format!(": {}", tail(detail, 4, 600)) };
    BridgeError::new(
        ErrorKind::AgentFailed,
        format!(
            "{}{code}{said} Try again, or run 'claymod-bridge doctor' to check the setup.",
            format_args!("{} failed", agent.label())
        ),
    )
}

/// An auth error when the CLI's output says so, else a generic failure.
pub fn run_failure(agent: AgentId, auth: Auth, hint: &str, detail: &str, exit_code: i32) -> BridgeError {
    if looks_like_auth_error(detail) {
        auth_error(agent, auth, hint, detail)
    } else {
        failure(agent, detail, Some(exit_code))
    }
}

pub fn parse_json_object(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str(text.trim()) {
        Ok(Value::Object(object)) => Some(object),
        _ => None,
    }
}

/// First key of an object such as Claude Code's modelUsage or Gemini CLI's stats.models.
pub fn first_key(value: Option<&Value>) -> Option<String> {
    value?.as_object()?.keys().next().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_sign_in_problems() {
        for text in ["Not logged in · Please run /login", "HTTP 401", "Invalid API key", "authentication required"] {
            assert!(looks_like_auth_error(text), "{text}");
        }
        for text in ["Quota exceeded", "code 4010", "boom"] {
            assert!(!looks_like_auth_error(text), "{text}");
        }
    }

    #[test]
    fn tail_keeps_the_last_lines() {
        assert_eq!(tail("a\n\nb\nc\nd\ne", 4, 600), "b · c · d · e");
        assert_eq!(tail("abcdef", 4, 3), "…def");
    }
}
