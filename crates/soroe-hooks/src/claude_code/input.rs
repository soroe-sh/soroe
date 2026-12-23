use serde_json::Value;
use soroe_core::domain::{AgentId, Recipient, SessionId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolEvent {
    PreToolUse,
    PostToolUse,
}

impl ToolEvent {
    pub fn name(self) -> &'static str {
        match self {
            Self::PreToolUse => "PreToolUse",
            Self::PostToolUse => "PostToolUse",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookCall {
    FileEdited {
        event: ToolEvent,
        recipient: Result<Recipient, String>,
        file: String,
    },
    ContextReplaced {
        recipient: Result<Recipient, String>,
        source: String,
    },
    Ignored(String),
}

const CONTEXT_REPLACING_SOURCES: [&str; 2] = ["compact", "clear"];

pub fn read(input: &str) -> HookCall {
    let value: Value = match serde_json::from_str(input) {
        Ok(value) => value,
        Err(error) => return HookCall::Ignored(format!("the input is not JSON: {error}")),
    };
    let Some(event) = value.get("hook_event_name").and_then(Value::as_str) else {
        return HookCall::Ignored("the input names no `hook_event_name`".to_string());
    };
    let recipient = recipient_of(&value);
    match event {
        "PreToolUse" | "PostToolUse" => {
            let event = if event == "PreToolUse" {
                ToolEvent::PreToolUse
            } else {
                ToolEvent::PostToolUse
            };
            match value
                .get("tool_input")
                .and_then(|input| input.get("file_path"))
                .and_then(Value::as_str)
            {
                Some(file) => HookCall::FileEdited {
                    event,
                    recipient,
                    file: file.to_string(),
                },
                None => HookCall::Ignored(format!(
                    "the `{}` input carries no `tool_input.file_path`",
                    event.name()
                )),
            }
        }
        "SessionStart" => match value.get("source").and_then(Value::as_str) {
            Some(source) if CONTEXT_REPLACING_SOURCES.contains(&source) => {
                HookCall::ContextReplaced {
                    recipient,
                    source: source.to_string(),
                }
            }
            Some(source) => HookCall::Ignored(format!(
                "a session that starts from `{source}` keeps what it was given"
            )),
            None => HookCall::Ignored("the `SessionStart` input names no `source`".to_string()),
        },
        other => HookCall::Ignored(format!("soroe does nothing on `{other}`")),
    }
}

fn recipient_of(value: &Value) -> Result<Recipient, String> {
    let text = match value.get("session_id") {
        None | Some(Value::Null) => return Err("the input carries no `session_id`".to_string()),
        Some(Value::String(text)) => text,
        Some(_) => return Err("the `session_id` of the input is not a string".to_string()),
    };
    let session = SessionId::parse(text).map_err(|refusal| refusal.to_string())?;
    match value.get("agent_id") {
        None | Some(Value::Null) => Ok(Recipient::main_agent_of(session)),
        Some(Value::String(agent)) => AgentId::parse(agent)
            .map(|agent| Recipient::subagent(session, agent))
            .map_err(|refusal| refusal.to_string()),
        Some(_) => Err("the `agent_id` of the input is not a string".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(text: &str) -> Result<Recipient, String> {
        Ok(Recipient::main_agent_of(SessionId::parse(text).unwrap()))
    }

    #[test]
    fn a_post_tool_use_of_write_names_the_session_and_the_file() {
        let input = r#"{
          "session_id": "abc123",
          "transcript_path": "/home/user/.claude/projects/x/t.jsonl",
          "cwd": "/work/repo",
          "permission_mode": "default",
          "hook_event_name": "PostToolUse",
          "tool_name": "Write",
          "tool_input": {"file_path": "/work/repo/src/a.rs", "content": "fn main() {}"},
          "tool_response": {"filePath": "/work/repo/src/a.rs", "type": "create"},
          "tool_use_id": "toolu_01ABC",
          "duration_ms": 12
        }"#;
        assert_eq!(
            read(input),
            HookCall::FileEdited {
                event: ToolEvent::PostToolUse,
                recipient: session("abc123"),
                file: "/work/repo/src/a.rs".to_string()
            }
        );
    }

    #[test]
    fn an_edit_without_a_usable_session_still_names_its_file() {
        let input = r#"{"hook_event_name":"PostToolUse","tool_name":"Edit","session_id":"../x","tool_input":{"file_path":"/r/a.rs","old_string":"a","new_string":"b"}}"#;
        let HookCall::FileEdited {
            recipient, file, ..
        } = read(input)
        else {
            panic!("not an edit");
        };
        assert_eq!(file, "/r/a.rs");
        assert!(recipient.unwrap_err().contains("holds '.'"));
        let missing = r#"{"hook_event_name":"PreToolUse","tool_input":{"file_path":"/r/a.rs"}}"#;
        assert!(matches!(
            read(missing),
            HookCall::FileEdited {
                event: ToolEvent::PreToolUse,
                recipient: Err(_),
                ..
            }
        ));
        for (session, reason) in [
            ("1", "the `session_id` of the input is not a string"),
            ("null", "the input carries no `session_id`"),
        ] {
            let input = format!(
                r#"{{"session_id":{session},"hook_event_name":"PostToolUse","tool_input":{{"file_path":"/r/a.rs"}}}}"#
            );
            let HookCall::FileEdited { recipient, .. } = read(&input) else {
                panic!("not an edit");
            };
            assert_eq!(recipient.unwrap_err(), reason, "{session}");
        }
    }

    #[test]
    fn an_edit_inside_a_subagent_names_the_agent() {
        let input = r#"{"session_id":"s1","agent_id":"agent-abc123","agent_type":"Explore","hook_event_name":"PostToolUse","tool_name":"Edit","tool_input":{"file_path":"/r/a.rs"}}"#;
        assert_eq!(
            read(input),
            HookCall::FileEdited {
                event: ToolEvent::PostToolUse,
                recipient: Ok(Recipient::subagent(
                    SessionId::parse("s1").unwrap(),
                    AgentId::parse("agent-abc123").unwrap()
                )),
                file: "/r/a.rs".to_string()
            }
        );
        for (agent, reason) in [
            (r#""../x""#, "the agent id holds '.'"),
            (r#""""#, "the agent id is empty"),
            ("7", "the `agent_id` of the input is not a string"),
        ] {
            let input = format!(
                r#"{{"session_id":"s1","agent_id":{agent},"hook_event_name":"PostToolUse","tool_input":{{"file_path":"/r/a.rs"}}}}"#
            );
            let HookCall::FileEdited { recipient, .. } = read(&input) else {
                panic!("not an edit");
            };
            assert!(recipient.unwrap_err().starts_with(reason), "{agent}");
        }
    }

    #[test]
    fn compaction_and_clear_replace_the_context_and_other_starts_do_not() {
        for source in ["compact", "clear"] {
            let input = format!(
                r#"{{"session_id":"abc","hook_event_name":"SessionStart","source":"{source}"}}"#
            );
            assert_eq!(
                read(&input),
                HookCall::ContextReplaced {
                    recipient: session("abc"),
                    source: source.to_string()
                }
            );
        }
        for source in ["startup", "resume", "fork"] {
            let input = format!(
                r#"{{"session_id":"abc","hook_event_name":"SessionStart","source":"{source}"}}"#
            );
            assert!(matches!(read(&input), HookCall::Ignored(_)), "{source}");
        }
    }

    #[test]
    fn what_cannot_be_read_is_ignored_with_a_reason() {
        for input in [
            "",
            "not json",
            "[1, 2]",
            "{}",
            r#"{"hook_event_name": 3}"#,
            r#"{"hook_event_name":"PostToolUse","tool_input":{"file_path":7}}"#,
            r#"{"hook_event_name":"PostToolUse","tool_input":"x"}"#,
            r#"{"hook_event_name":"Stop"}"#,
            r#"{"hook_event_name":"SessionStart"}"#,
        ] {
            assert!(matches!(read(input), HookCall::Ignored(_)), "{input}");
        }
    }
}
