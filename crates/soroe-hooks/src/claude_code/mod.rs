mod input;
mod output;
mod settings;

use std::fmt::Write as _;

use soroe_core::application::{self, SessionMemory, Workspace};

use crate::wording;
use input::HookCall;

pub use settings::{
    Change, Installation, SETTINGS_FILE, SettingsRefusal, TIMEOUT_SECONDS, install,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HookAnswer {
    pub stdout: String,
    pub diagnostics: Vec<String>,
}

pub fn answer(input: &str, workspace: &impl Workspace, memory: &impl SessionMemory) -> HookAnswer {
    match input::read(input) {
        HookCall::FileEdited {
            event,
            session,
            file,
        } => {
            let mut diagnostics = Vec::new();
            let session = session
                .map_err(|reason| {
                    diagnostics.push(format!("this session is not remembered: {reason}"))
                })
                .ok();
            let briefing = application::brief_on_edit(workspace, memory, session.as_ref(), &file);
            if let Some(forgetful) = briefing.forgetful {
                diagnostics.push(format!("what was given is not remembered: {forgetful}"));
            }
            let stdout = briefing
                .news
                .map(|news| {
                    output::additional_context(
                        event,
                        &wording::of_news(&news, output::CONTEXT_BUDGET),
                    )
                })
                .unwrap_or_default();
            HookAnswer {
                stdout,
                diagnostics,
            }
        }
        HookCall::ContextReplaced { session, source } => {
            let diagnostics = match session {
                Ok(session) => application::forget_deliveries(memory, &session)
                    .err()
                    .map(|error| {
                        format!(
                            "cannot forget what this session was given after `{source}`: {error}"
                        )
                    })
                    .into_iter()
                    .collect(),
                Err(reason) => vec![format!("nothing to forget after `{source}`: {reason}")],
            };
            HookAnswer {
                stdout: String::new(),
                diagnostics,
            }
        }
        HookCall::Ignored(reason) => HookAnswer {
            stdout: String::new(),
            diagnostics: vec![reason],
        },
    }
}

pub fn installation_report(settings_file: &str, installation: &Installation) -> String {
    let mut text = match installation.change {
        Change::Created => {
            format!("soroe: created {settings_file} with the hook of soroe for Claude Code.\n")
        }
        Change::Rewritten => {
            format!("soroe: added the hook of soroe for Claude Code to {settings_file}.\n")
        }
        Change::Unchanged => format!(
            "soroe: {settings_file} already holds the hook of soroe for Claude Code. Nothing was written.\n"
        ),
    };
    let verb = if installation.change == Change::Unchanged {
        "It holds"
    } else {
        "It now holds"
    };
    let _ = writeln!(
        text,
        "{verb} these entries, beside any other setting and hook of the file:\n"
    );
    for entry in &settings::ENTRIES {
        let _ = writeln!(
            text,
            "  {} with the matcher \"{}\": runs `{} {}` with a timeout of {} seconds",
            entry.event,
            entry.matcher,
            settings::PROGRAM,
            settings::ARGUMENTS.join(" "),
            TIMEOUT_SECONDS
        );
    }
    let _ = write!(text, "\n{}", indented(&settings::entries_text()));
    if installation.replaced_handlers > 0 {
        let _ = writeln!(
            text,
            "\nIt replaced {} older entr{} of soroe.",
            installation.replaced_handlers,
            if installation.replaced_handlers == 1 {
                "y"
            } else {
                "ies"
            }
        );
    }
    if installation.change == Change::Rewritten {
        text.push_str(
            "\nThe file was written again whole: its keys are now in alphabetical order and it is indented with two spaces.\n",
        );
    }
    text.push_str(
        "\nClaude Code starts `soroe` from the PATH. Everyone who works in this repository with Claude Code needs `soroe` on their PATH: without it, each edit shows a hook error that does not block the edit.\n",
    );
    text
}

fn indented(text: &str) -> String {
    text.lines().map(|line| format!("  {line}\n")).collect()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use serde_json::Value;
    use soroe_core::application::{
        HeldRecord, KnowledgeSource, Located, MemoryUnavailable, Reading, SourceUnavailable,
    };
    use soroe_core::domain::{
        AtLeastOne, Day, Decision, DecisionId, DecisionText, DeliveryRecord, Origin, PathPattern,
        RepositoryPath, Scope, ScopeId, SessionId, Status,
    };

    use super::*;

    #[derive(Clone)]
    struct Knowledge;

    impl KnowledgeSource for Knowledge {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            let mut reading = Reading::default();
            reading
                .knowledge
                .add_scope(Scope {
                    id: ScopeId::parse("cross-cutting").unwrap(),
                    title: "Everything".to_string(),
                    owners: AtLeastOne::from_vec(vec!["ana".to_string()]).unwrap(),
                    paths: AtLeastOne::from_vec(vec![PathPattern::parse("**").unwrap()]).unwrap(),
                    inherits: None,
                })
                .unwrap();
            reading
                .knowledge
                .add_decision(Decision {
                    id: DecisionId::parse("D-0001").unwrap(),
                    title: "Amounts are in cents".to_string(),
                    status: Status::Accepted,
                    scope: ScopeId::parse("cross-cutting").unwrap(),
                    origin: Origin::Stated,
                    date: Day::parse("2026-12-21").unwrap(),
                    replaces: Vec::new(),
                    text: DecisionText {
                        decision: "Amounts are integers.".to_string(),
                        ..DecisionText::default()
                    },
                })
                .unwrap();
            Ok(reading)
        }
    }

    struct Repository;

    impl Workspace for Repository {
        type Source = Knowledge;

        fn locate(&self, file: &str) -> Option<Located<Knowledge>> {
            Some(Located {
                knowledge: Knowledge,
                path: RepositoryPath::parse(file.strip_prefix("/repo/")?).ok()?,
            })
        }
    }

    #[derive(Default)]
    struct Memory(RefCell<BTreeMap<SessionId, DeliveryRecord>>);

    struct Held<'a>(&'a Memory, SessionId);

    impl SessionMemory for Memory {
        type Held<'a> = Held<'a>;

        fn hold(&self, session: &SessionId) -> Result<Held<'_>, MemoryUnavailable> {
            Ok(Held(self, session.clone()))
        }
    }

    impl HeldRecord for Held<'_> {
        fn recall(&mut self) -> DeliveryRecord {
            self.0.0.borrow().get(&self.1).cloned().unwrap_or_default()
        }

        fn keep(&mut self, record: &DeliveryRecord) -> Result<(), MemoryUnavailable> {
            self.0.0.borrow_mut().insert(self.1.clone(), record.clone());
            Ok(())
        }
    }

    fn edit(session: &str, file: &str) -> String {
        serde_json::json!({
            "session_id": session,
            "hook_event_name": "PostToolUse",
            "tool_name": "Edit",
            "tool_input": {"file_path": file, "old_string": "a", "new_string": "b"},
        })
        .to_string()
    }

    #[test]
    fn an_edit_answers_with_the_context_once_per_session() {
        let memory = Memory::default();
        let first = answer(&edit("s1", "/repo/src/a.rs"), &Repository, &memory);
        let value: Value = serde_json::from_str(&first.stdout).unwrap();
        assert_eq!(value["hookSpecificOutput"]["hookEventName"], "PostToolUse");
        let context = value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap();
        assert!(context.contains("D-0001 (accepted, scope `cross-cutting`): Amounts are in cents"));
        assert!(context.contains("> Amounts are integers."));
        assert_eq!(first.diagnostics, Vec::<String>::new());
        assert_eq!(
            answer(&edit("s1", "/repo/src/b.rs"), &Repository, &memory),
            HookAnswer::default()
        );
    }

    #[test]
    fn a_compaction_makes_the_next_edit_answer_again() {
        let memory = Memory::default();
        answer(&edit("s1", "/repo/src/a.rs"), &Repository, &memory);
        let compacted = answer(
            r#"{"session_id":"s1","hook_event_name":"SessionStart","source":"compact"}"#,
            &Repository,
            &memory,
        );
        assert_eq!(compacted, HookAnswer::default());
        assert!(
            !answer(&edit("s1", "/repo/src/a.rs"), &Repository, &memory)
                .stdout
                .is_empty()
        );
    }

    #[test]
    fn a_hostile_session_still_gets_the_context_and_a_diagnostic() {
        let memory = Memory::default();
        let answered = answer(&edit("../../x", "/repo/src/a.rs"), &Repository, &memory);
        assert!(!answered.stdout.is_empty());
        assert!(answered.diagnostics[0].starts_with("this session is not remembered"));
        assert!(memory.0.borrow().is_empty());
    }

    #[test]
    fn malformed_input_prints_nothing_and_says_why_on_the_side() {
        let answered = answer("{ not json", &Repository, &Memory::default());
        assert_eq!(answered.stdout, "");
        assert!(answered.diagnostics[0].starts_with("the input is not JSON"));
    }

    #[test]
    fn the_report_names_the_file_the_entries_and_the_path_requirement() {
        let report = installation_report(".claude/settings.json", &install(None).unwrap());
        assert!(report.starts_with("soroe: created .claude/settings.json"));
        assert!(report.contains("PostToolUse with the matcher \"Edit|Write\": runs `soroe hook claude-code` with a timeout of 10 seconds"));
        assert!(report.contains("SessionStart with the matcher \"compact|clear\""));
        assert!(report.contains("\"args\": [\n"));
        assert!(report.contains("needs `soroe` on their PATH"));
        assert!(!report.contains("alphabetical"));
        let again = installation_report(
            ".claude/settings.json",
            &install(Some(&install(None).unwrap().text)).unwrap(),
        );
        assert!(again.contains("Nothing was written."));
        let rewritten = installation_report(".claude/settings.json", &install(Some("{}")).unwrap());
        assert!(rewritten.contains("alphabetical order"));
    }
}
