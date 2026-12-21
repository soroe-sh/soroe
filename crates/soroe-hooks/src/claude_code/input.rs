use serde_json::Value;
use soroe_core::domain::SessionId;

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
        session: Result<SessionId, String>,
        file: String,
    },
    ContextReplaced {
        session: Result<SessionId, String>,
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
    let session = session_of(&value);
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
                    session,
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
                    session,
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

fn session_of(value: &Value) -> Result<SessionId, String> {
    let text = value
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "the input carries no `session_id`".to_string())?;
    SessionId::parse(text).map_err(|refusal| refusal.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(text: &str) -> Result<SessionId, String> {
        Ok(SessionId::parse(text).unwrap())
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
                session: session("abc123"),
                file: "/work/repo/src/a.rs".to_string()
            }
        );
    }

    #[test]
    fn an_edit_without_a_usable_session_still_names_its_file() {
        let input = r#"{"hook_event_name":"PostToolUse","tool_name":"Edit","session_id":"../x","tool_input":{"file_path":"/r/a.rs","old_string":"a","new_string":"b"}}"#;
        let HookCall::FileEdited { session, file, .. } = read(input) else {
            panic!("not an edit");
        };
        assert_eq!(file, "/r/a.rs");
        assert!(session.unwrap_err().contains("holds '.'"));
        let missing = r#"{"hook_event_name":"PreToolUse","tool_input":{"file_path":"/r/a.rs"}}"#;
        assert!(matches!(
            read(missing),
            HookCall::FileEdited {
                event: ToolEvent::PreToolUse,
                session: Err(_),
                ..
            }
        ));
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
                    session: session("abc"),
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
