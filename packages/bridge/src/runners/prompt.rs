//! Agent CLIs take one prompt, not a chat history. A retry after invalid output has three turns
//! (request, bad answer, feedback), so they are written out in order with clear boundaries.

use crate::protocol::{Message, Prompt, Role};

pub fn conversation_text(messages: &[Message]) -> String {
    if let [only] = messages
        && only.role == Role::User
    {
        return only.content.clone();
    }
    let turns: Vec<String> =
        messages.iter().map(|m| format!("<{role}>\n{}\n</{role}>", m.content, role = m.role.as_str())).collect();
    format!("<conversation>\n{}\n</conversation>\n\nAnswer the last user message.", turns.join("\n"))
}

/// For CLIs without a system-prompt flag, the system prompt goes first.
pub fn full_prompt_text(prompt: &Prompt) -> String {
    format!("<instructions>\n{}\n</instructions>\n\n{}", prompt.system, conversation_text(&prompt.messages))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(role: Role, content: &str) -> Message {
        Message { role, content: content.into() }
    }

    #[test]
    fn a_single_user_message_is_passed_as_is() {
        assert_eq!(conversation_text(&[message(Role::User, "hi")]), "hi");
    }

    #[test]
    fn a_retry_keeps_every_turn_in_order() {
        let text = conversation_text(&[
            message(Role::User, "ask"),
            message(Role::Assistant, "bad"),
            message(Role::User, "fix"),
        ]);
        let ask = text.find("<user>\nask").unwrap();
        let bad = text.find("<assistant>\nbad").unwrap();
        let fix = text.find("<user>\nfix").unwrap();
        assert!(ask < bad && bad < fix);
    }

    #[test]
    fn the_system_prompt_goes_first() {
        let prompt = Prompt { system: "S".into(), messages: vec![message(Role::User, "U")] };
        assert_eq!(full_prompt_text(&prompt), "<instructions>\nS\n</instructions>\n\nU");
    }
}
