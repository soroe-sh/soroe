use std::fmt;

use serde_json::{Map, Value, json};

pub const SETTINGS_FILE: &str = ".claude/settings.json";
pub const PROGRAM: &str = "soroe";
pub const ARGUMENTS: [&str; 2] = ["hook", "claude-code"];
pub const TIMEOUT_SECONDS: u64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub event: &'static str,
    pub matcher: &'static str,
}

pub const ENTRIES: [Entry; 2] = [
    Entry {
        event: "PostToolUse",
        matcher: "Edit|Write",
    },
    Entry {
        event: "SessionStart",
        matcher: "compact|clear",
    },
];

impl Entry {
    pub fn group(&self) -> Value {
        json!({
            "matcher": self.matcher,
            "hooks": [handler()],
        })
    }
}

pub fn handler() -> Value {
    json!({
        "type": "command",
        "command": PROGRAM,
        "args": ARGUMENTS,
        "timeout": TIMEOUT_SECONDS,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Created,
    Rewritten,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    pub change: Change,
    pub text: String,
    pub replaced_handlers: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsRefusal {
    NotJson(String),
    NotAnObject,
    HooksNotAnObject,
    EventNotAList(String),
    GroupNotAnObject(String),
    HandlersNotAList(String),
    HandlerNotAnObject(String),
}

impl fmt::Display for SettingsRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotJson(error) => write!(f, "it is not valid JSON ({error})"),
            Self::NotAnObject => f.write_str("it does not hold a JSON object"),
            Self::HooksNotAnObject => f.write_str("its `hooks` is not an object of events"),
            Self::EventNotAList(event) => {
                write!(f, "its `hooks.{event}` is not a list of matcher groups")
            }
            Self::GroupNotAnObject(event) => {
                write!(f, "a matcher group of `hooks.{event}` is not an object")
            }
            Self::HandlersNotAList(event) => write!(
                f,
                "the `hooks` of a matcher group of `hooks.{event}` is not a list of handlers"
            ),
            Self::HandlerNotAnObject(event) => {
                write!(f, "a handler of `hooks.{event}` is not an object")
            }
        }
    }
}

pub fn install(existing: Option<&str>) -> Result<Installation, SettingsRefusal> {
    let Some(existing) = existing else {
        let mut settings = Map::new();
        add_entries(&mut settings);
        return Ok(Installation {
            change: Change::Created,
            text: printed(&Value::Object(settings)),
            replaced_handlers: 0,
        });
    };
    let mut value: Value = serde_json::from_str(existing)
        .map_err(|error| SettingsRefusal::NotJson(error.to_string()))?;
    let settings = value.as_object_mut().ok_or(SettingsRefusal::NotAnObject)?;
    check_shape(settings)?;
    if is_installed(settings) {
        return Ok(Installation {
            change: Change::Unchanged,
            text: existing.to_string(),
            replaced_handlers: 0,
        });
    }
    let replaced_handlers = remove_ours(settings);
    add_entries(settings);
    Ok(Installation {
        change: Change::Rewritten,
        text: printed(&value),
        replaced_handlers,
    })
}

pub fn entries_text() -> String {
    let mut hooks = Map::new();
    for entry in &ENTRIES {
        hooks.insert(entry.event.to_string(), json!([entry.group()]));
    }
    printed(&json!({ "hooks": hooks }))
}

fn printed(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

fn check_shape(settings: &Map<String, Value>) -> Result<(), SettingsRefusal> {
    let Some(hooks) = settings.get("hooks") else {
        return Ok(());
    };
    let hooks = hooks.as_object().ok_or(SettingsRefusal::HooksNotAnObject)?;
    for (event, groups) in hooks {
        let groups = groups
            .as_array()
            .ok_or_else(|| SettingsRefusal::EventNotAList(event.clone()))?;
        for group in groups {
            let group = group
                .as_object()
                .ok_or_else(|| SettingsRefusal::GroupNotAnObject(event.clone()))?;
            let Some(handlers) = group.get("hooks") else {
                continue;
            };
            let handlers = handlers
                .as_array()
                .ok_or_else(|| SettingsRefusal::HandlersNotAList(event.clone()))?;
            if handlers.iter().any(|handler| !handler.is_object()) {
                return Err(SettingsRefusal::HandlerNotAnObject(event.clone()));
            }
        }
    }
    Ok(())
}

fn is_ours(handler: &Value) -> bool {
    let Some(command) = handler.get("command").and_then(Value::as_str) else {
        return false;
    };
    let program = command.rsplit(['/', '\\']).next().unwrap_or(command);
    let exec_form = (program == PROGRAM || program == "soroe.exe")
        && handler
            .get("args")
            .and_then(Value::as_array)
            .is_some_and(|args| {
                args.len() >= ARGUMENTS.len()
                    && args
                        .iter()
                        .zip(ARGUMENTS)
                        .all(|(given, expected)| given.as_str() == Some(expected))
            });
    let shell_form = handler.get("args").is_none()
        && command
            .split_whitespace()
            .take(3)
            .eq([PROGRAM, ARGUMENTS[0], ARGUMENTS[1]]);
    exec_form || shell_form
}

fn handlers_of(settings: &Map<String, Value>) -> impl Iterator<Item = &Value> {
    settings
        .get("hooks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|hooks| hooks.values())
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|group| group.get("hooks").and_then(Value::as_array))
        .flatten()
}

fn is_installed(settings: &Map<String, Value>) -> bool {
    let hooks = settings.get("hooks").and_then(Value::as_object);
    let every_entry_present = ENTRIES.iter().all(|entry| {
        hooks
            .and_then(|hooks| hooks.get(entry.event))
            .and_then(Value::as_array)
            .is_some_and(|groups| groups.contains(&entry.group()))
    });
    every_entry_present
        && handlers_of(settings)
            .filter(|handler| is_ours(handler))
            .count()
            == ENTRIES.len()
}

fn remove_ours(settings: &mut Map<String, Value>) -> usize {
    let Some(hooks) = settings.get_mut("hooks").and_then(Value::as_object_mut) else {
        return 0;
    };
    let mut removed = 0;
    let mut emptied_events = Vec::new();
    for (event, groups) in hooks.iter_mut() {
        let Some(groups) = groups.as_array_mut() else {
            continue;
        };
        let before = groups.len();
        groups.retain_mut(|group| {
            let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let count = handlers.len();
            handlers.retain(|handler| !is_ours(handler));
            let taken = count - handlers.len();
            removed += taken;
            taken == 0 || !handlers.is_empty()
        });
        if groups.is_empty() && before > 0 {
            emptied_events.push(event.clone());
        }
    }
    for event in emptied_events {
        hooks.remove(&event);
    }
    removed
}

fn add_entries(settings: &mut Map<String, Value>) {
    let hooks = settings
        .entry("hooks")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(hooks) = hooks.as_object_mut() else {
        return;
    };
    for entry in &ENTRIES {
        let groups = hooks
            .entry(entry.event)
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(groups) = groups.as_array_mut() {
            groups.push(entry.group());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    fn ours() -> Value {
        json!({
            "PostToolUse": [{
                "matcher": "Edit|Write",
                "hooks": [{"type": "command", "command": "soroe", "args": ["hook", "claude-code"], "timeout": 10}]
            }],
            "SessionStart": [{
                "matcher": "compact|clear",
                "hooks": [{"type": "command", "command": "soroe", "args": ["hook", "claude-code"], "timeout": 10}]
            }]
        })
    }

    #[test]
    fn an_absent_file_is_created_with_the_two_entries() {
        let installation = install(None).unwrap();
        assert_eq!(installation.change, Change::Created);
        assert_eq!(parsed(&installation.text), json!({ "hooks": ours() }));
        assert!(installation.text.ends_with("}\n"));
        assert_eq!(installation.text, entries_text());
    }

    #[test]
    fn an_empty_object_gets_the_two_entries() {
        let installation = install(Some("{}")).unwrap();
        assert_eq!(installation.change, Change::Rewritten);
        assert_eq!(parsed(&installation.text), json!({ "hooks": ours() }));
    }

    #[test]
    fn other_keys_and_other_hooks_are_kept() {
        let existing = json!({
            "permissions": {"allow": ["Bash(npm test)"]},
            "hooks": {
                "PostToolUse": [{"matcher": "Edit", "hooks": [{"type": "command", "command": "prettier --write"}]}],
                "Stop": [{"hooks": [{"type": "command", "command": "notify"}]}]
            }
        });
        let installation = install(Some(&existing.to_string())).unwrap();
        assert_eq!(installation.change, Change::Rewritten);
        let mut expected = existing.clone();
        expected["hooks"]["PostToolUse"]
            .as_array_mut()
            .unwrap()
            .push(ours()["PostToolUse"][0].clone());
        expected["hooks"]["SessionStart"] = ours()["SessionStart"].clone();
        assert_eq!(parsed(&installation.text), expected);
    }

    #[test]
    fn installing_twice_changes_nothing() {
        let first = install(Some(r#"{"model": "x"}"#)).unwrap();
        let second = install(Some(&first.text)).unwrap();
        assert_eq!(second.change, Change::Unchanged);
        assert_eq!(second.text, first.text);
        let reformatted = parsed(&first.text).to_string();
        let third = install(Some(&reformatted)).unwrap();
        assert_eq!(third.change, Change::Unchanged);
        assert_eq!(third.text, reformatted);
    }

    #[test]
    fn an_older_soroe_entry_is_replaced_and_its_neighbours_kept() {
        let existing = json!({
            "hooks": {
                "PostToolUse": [
                    {"matcher": "Edit", "hooks": [
                        {"type": "command", "command": "/usr/local/bin/soroe", "args": ["hook", "claude-code"], "timeout": 30},
                        {"type": "command", "command": "lint"}
                    ]},
                    {"matcher": "Write", "hooks": [{"type": "command", "command": "soroe hook claude-code"}]}
                ],
                "SessionStart": [{"matcher": "compact|clear", "hooks": [{"type": "command", "command": "soroe", "args": ["hook", "claude-code"], "timeout": 10}]}]
            }
        });
        let installation = install(Some(&existing.to_string())).unwrap();
        assert_eq!(installation.change, Change::Rewritten);
        assert_eq!(installation.replaced_handlers, 3);
        let mut expected = ours();
        expected["PostToolUse"] = json!([
            {"matcher": "Edit", "hooks": [{"type": "command", "command": "lint"}]},
            ours()["PostToolUse"][0].clone()
        ]);
        assert_eq!(parsed(&installation.text), json!({ "hooks": expected }));
    }

    #[test]
    fn a_soroe_handler_for_something_else_is_not_ours() {
        assert!(!is_ours(&json!({"command": "soroe", "args": ["check"]})));
        assert!(!is_ours(
            &json!({"command": "soroe-other", "args": ["hook", "claude-code"]})
        ));
        assert!(!is_ours(&json!({"type": "http", "url": "http://x"})));
        assert!(is_ours(
            &json!({"command": "soroe", "args": ["hook", "claude-code", "--x"]})
        ));
    }

    #[test]
    fn invalid_json_is_refused() {
        for text in ["", "{", "{\"hooks\": }", "// comment\n{}"] {
            assert!(
                matches!(install(Some(text)), Err(SettingsRefusal::NotJson(_))),
                "{text:?}"
            );
        }
        assert_eq!(install(Some("[]")), Err(SettingsRefusal::NotAnObject));
    }

    #[test]
    fn hooks_of_a_wrong_shape_are_refused() {
        for (text, refusal) in [
            (r#"{"hooks": []}"#, SettingsRefusal::HooksNotAnObject),
            (r#"{"hooks": "soroe"}"#, SettingsRefusal::HooksNotAnObject),
            (
                r#"{"hooks": {"PostToolUse": {}}}"#,
                SettingsRefusal::EventNotAList("PostToolUse".to_string()),
            ),
            (
                r#"{"hooks": {"Stop": ["x"]}}"#,
                SettingsRefusal::GroupNotAnObject("Stop".to_string()),
            ),
            (
                r#"{"hooks": {"Stop": [{"hooks": {}}]}}"#,
                SettingsRefusal::HandlersNotAList("Stop".to_string()),
            ),
            (
                r#"{"hooks": {"Stop": [{"hooks": [1]}]}}"#,
                SettingsRefusal::HandlerNotAnObject("Stop".to_string()),
            ),
        ] {
            assert_eq!(install(Some(text)), Err(refusal), "{text}");
        }
    }

    #[test]
    fn a_refusal_says_why() {
        assert_eq!(
            SettingsRefusal::EventNotAList("PostToolUse".to_string()).to_string(),
            "its `hooks.PostToolUse` is not a list of matcher groups"
        );
    }
}
