use std::fmt;

use serde_json::{Map, Value, json};

use super::numbers;

pub const SETTINGS_FILE: &str = ".claude/settings.json";
pub const PROGRAM: &str = "soroe";
pub const ARGUMENTS: [&str; 2] = ["hook", "claude-code"];
pub const TIMEOUT_SECONDS: u64 = 10;
const BYTE_ORDER_MARK: char = '\u{FEFF}';
const WINDOWS_PROGRAM: &str = "soroe.exe";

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
        matcher: "*",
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

const NUMBER_OUT_OF_RANGE: &str = "number out of range";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsRefusal {
    ByteOrderMark,
    NumberWouldChange { key: String, number: String },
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
            Self::ByteOrderMark => f.write_str(
                "it begins with a UTF-8 byte order mark, which JSON does not allow: remove the mark, the three bytes EF BB BF at its start",
            ),
            Self::NumberWouldChange { key, number } => write!(
                f,
                "the number {number} at `{key}` would not be written back with the same value, since soroe reads numbers as 64-bit integers or floating-point numbers"
            ),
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
    if existing.starts_with(BYTE_ORDER_MARK) {
        return Err(SettingsRefusal::ByteOrderMark);
    }
    let mut value: Value = serde_json::from_str(existing).map_err(|error| {
        let error = error.to_string();
        match numbers::first_that_would_change(existing) {
            Some((key, number)) if error.starts_with(NUMBER_OUT_OF_RANGE) => {
                SettingsRefusal::NumberWouldChange { key, number }
            }
            _ => SettingsRefusal::NotJson(error),
        }
    })?;
    let settings = value.as_object_mut().ok_or(SettingsRefusal::NotAnObject)?;
    check_shape(settings)?;
    if let Some((key, number)) = numbers::first_that_would_change(existing) {
        return Err(SettingsRefusal::NumberWouldChange { key, number });
    }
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

fn is_soroe(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    name == PROGRAM || name == WINDOWS_PROGRAM
}

fn program_and_rest(command: &str) -> (&str, &str) {
    for quote in ['"', '\''] {
        if let Some(quoted) = command.strip_prefix(quote) {
            return match quoted.find(quote) {
                Some(end) => (&quoted[..end], &quoted[end + 1..]),
                None => (command, ""),
            };
        }
    }
    match command.find(char::is_whitespace) {
        Some(end) => (&command[..end], &command[end..]),
        None => (command, ""),
    }
}

fn is_ours(handler: &Value) -> bool {
    let Some(command) = handler.get("command").and_then(Value::as_str) else {
        return false;
    };
    let exec_form = is_soroe(command)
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
    let (program, rest) = program_and_rest(command.trim_start());
    let shell_form = handler.get("args").is_none()
        && is_soroe(program)
        && rest.split_whitespace().take(2).eq(ARGUMENTS);
    exec_form || shell_form
}

fn handlers_of(settings: &Map<String, Value>) -> impl Iterator<Item = &Value> {
    let hooks = settings.get("hooks").and_then(Value::as_object);
    ENTRIES
        .iter()
        .filter_map(move |entry| hooks.and_then(|hooks| hooks.get(entry.event)))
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
    for (event, groups) in hooks
        .iter_mut()
        .filter(|(event, _)| ENTRIES.iter().any(|entry| entry.event == event.as_str()))
    {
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
                "matcher": "*",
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
    fn the_entry_of_the_previous_version_for_compact_and_clear_is_upgraded() {
        let previous = json!({
            "hooks": {
                "PostToolUse": [{"matcher": "Edit|Write", "hooks": [{"type": "command", "command": "soroe", "args": ["hook", "claude-code"], "timeout": 10}]}],
                "SessionStart": [
                    {"matcher": "compact|clear", "hooks": [{"type": "command", "command": "soroe", "args": ["hook", "claude-code"], "timeout": 10}]},
                    {"matcher": "startup", "hooks": [{"type": "command", "command": "direnv export bash"}]}
                ]
            }
        });
        let installation = install(Some(&previous.to_string())).unwrap();
        assert_eq!(installation.change, Change::Rewritten);
        assert_eq!(installation.replaced_handlers, 2);
        let mut expected = ours();
        expected["SessionStart"] = json!([
            {"matcher": "startup", "hooks": [{"type": "command", "command": "direnv export bash"}]},
            ours()["SessionStart"][0].clone()
        ]);
        assert_eq!(parsed(&installation.text), json!({ "hooks": expected }));
        assert_eq!(
            install(Some(&installation.text)).unwrap().change,
            Change::Unchanged
        );
    }

    #[test]
    fn a_soroe_entry_under_another_event_is_kept() {
        let elsewhere = json!({"matcher": "", "hooks": [{"type": "command", "command": "soroe", "args": ["hook", "claude-code"]}]});
        let existing = json!({"hooks": {"Stop": [elsewhere.clone()]}});
        let installation = install(Some(&existing.to_string())).unwrap();
        assert_eq!(installation.replaced_handlers, 0);
        let mut expected = ours();
        expected["Stop"] = json!([elsewhere]);
        assert_eq!(parsed(&installation.text), json!({ "hooks": expected }));
        let again = install(Some(&installation.text)).unwrap();
        assert_eq!(again.change, Change::Unchanged);
    }

    #[test]
    fn the_shell_form_with_a_path_is_ours() {
        for command in [
            "soroe hook claude-code",
            "/usr/local/bin/soroe hook claude-code",
            "\"/opt/my tools/soroe\" hook claude-code",
            "'/usr/bin/soroe' hook claude-code --x",
            "C:\\bin\\soroe.exe hook claude-code",
        ] {
            assert!(is_ours(&json!({"command": command})), "{command}");
        }
        for command in [
            "/usr/local/bin/soroe-other hook claude-code",
            "/usr/local/bin/soroe hook other",
            "soroe hook",
            "echo soroe hook claude-code",
        ] {
            assert!(!is_ours(&json!({"command": command})), "{command}");
        }
        let existing = json!({"hooks": {"PostToolUse": [{"matcher": "Edit", "hooks": [{"type": "command", "command": "/usr/local/bin/soroe hook claude-code"}]}]}});
        let installation = install(Some(&existing.to_string())).unwrap();
        assert_eq!(installation.replaced_handlers, 1);
        assert_eq!(parsed(&installation.text), json!({ "hooks": ours() }));
    }

    #[test]
    fn a_number_that_would_change_is_refused_with_its_key() {
        let text =
            r#"{"env": {"LIMIT": "1"}, "limits": [1, {"big": 123456789012345678901234567890}]}"#;
        assert_eq!(
            install(Some(text)),
            Err(SettingsRefusal::NumberWouldChange {
                key: "limits[1].big".to_string(),
                number: "123456789012345678901234567890".to_string()
            })
        );
        assert_eq!(
            install(Some(r#"{"a\u0062c": 0.10000000000000000000001}"#)),
            Err(SettingsRefusal::NumberWouldChange {
                key: "abc".to_string(),
                number: "0.10000000000000000000001".to_string()
            })
        );
        assert_eq!(
            install(Some(r#"{"model": "x", "env": {"a": [1, 1e400]}}"#)),
            Err(SettingsRefusal::NumberWouldChange {
                key: "env.a[1]".to_string(),
                number: "1e400".to_string()
            })
        );
        assert!(matches!(
            install(Some(r#"{"a": 1e400, }"#)),
            Err(SettingsRefusal::NumberWouldChange { .. })
        ));
        assert!(matches!(
            install(Some(r#"{"a": 1, }"#)),
            Err(SettingsRefusal::NotJson(_))
        ));
        for kept in [
            r#"{"n": 18446744073709551615}"#,
            r#"{"n": -9223372036854775808}"#,
            r#"{"n": 1e2, "m": 1.5E-3, "z": -0, "f": 0.1, "q": "123456789012345678901234567890"}"#,
        ] {
            assert!(install(Some(kept)).is_ok(), "{kept}");
        }
    }

    #[test]
    fn a_byte_order_mark_is_refused_with_a_clear_reason() {
        let refusal = install(Some("\u{FEFF}{}")).unwrap_err();
        assert_eq!(refusal, SettingsRefusal::ByteOrderMark);
        assert!(refusal.to_string().contains("byte order mark"));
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
