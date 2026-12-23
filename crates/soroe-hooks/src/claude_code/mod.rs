mod input;
mod numbers;
mod output;
mod project;
mod settings;

use std::fmt::Write as _;

use soroe_core::application::{
    self, Briefing, Exported, HeldRecord, SessionEnvironment, SessionMemory, Workspace,
};
use soroe_core::domain::{HarnessName, Recipient, SessionReference, Shown};

use crate::wording;
use input::HookCall;

pub use project::{PROJECT_FOLDER, ProjectSettings};
pub use settings::{
    Change, Installation, SETTINGS_FILE, SettingsRefusal, TIMEOUT_SECONDS, install,
};

pub const HARNESS: &str = "claude-code";
pub const CLAUDE_CODE_HOOK_WITHOUT_SOROE: &str = "When `soroe` is not on the PATH, the hook of Claude Code cannot start, on each edit and each start of a session, and Claude Code reports a hook error that blocks neither the edit nor the session.";

pub struct HookAnswer<H> {
    pub stdout: String,
    pub diagnostics: Vec<String>,
    delivered: Option<(Briefing<H>, Shown)>,
}

impl<H> HookAnswer<H> {
    pub fn silent(diagnostics: Vec<String>) -> Self {
        Self {
            stdout: String::new(),
            diagnostics,
            delivered: None,
        }
    }
}

impl<H: HeldRecord> HookAnswer<H> {
    pub fn written(self) -> Vec<String> {
        let mut diagnostics = self.diagnostics;
        if let Some((briefing, shown)) = self.delivered
            && let Err(forgetful) = briefing.shown(&shown)
        {
            diagnostics.push(format!("what was given is not remembered: {forgetful}"));
        }
        diagnostics
    }

    pub fn not_written(self, error: &str) -> Vec<String> {
        let mut diagnostics = self.diagnostics;
        diagnostics.push(format!(
            "standard output could not be written, so nothing is remembered as given: {error}"
        ));
        diagnostics
    }
}

pub fn answer<'m, M: SessionMemory>(
    input: &str,
    workspace: &impl Workspace,
    memory: &'m M,
    environment: &impl SessionEnvironment,
) -> HookAnswer<M::Held<'m>> {
    match input::read(input) {
        HookCall::FileEdited {
            event,
            recipient,
            file,
        } => {
            let mut diagnostics = Vec::new();
            let recipient = recipient
                .map_err(|reason| {
                    diagnostics.push(format!("this session is not remembered: {reason}"))
                })
                .ok();
            let mut briefing =
                application::brief_on_edit(workspace, memory, recipient.as_ref(), &file);
            if let Some(forgetful) = briefing.forgetful.take() {
                diagnostics.push(format!("what was given is not remembered: {forgetful}"));
            }
            let (stdout, shown) = match &briefing.news {
                Some(news) => {
                    let worded = wording::of_news(news, output::CONTEXT_BUDGET);
                    (
                        output::additional_context(event, &worded.text),
                        worded.shown,
                    )
                }
                None => (String::new(), Shown::nothing()),
            };
            HookAnswer {
                stdout,
                diagnostics,
                delivered: Some((briefing, shown)),
            }
        }
        HookCall::SessionStarted {
            recipient,
            source,
            replaces_context,
        } => {
            let mut diagnostics = Vec::new();
            match &recipient {
                Ok(recipient) => {
                    if replaces_context
                        && let Err(error) = application::forget_deliveries(memory, recipient)
                    {
                        diagnostics.push(format!(
                            "cannot forget what this session was given after `{source}`: {error}"
                        ));
                    }
                    if let Some(diagnostic) = exported(environment, recipient) {
                        diagnostics.push(diagnostic);
                    }
                }
                Err(reason) => diagnostics.push(format!(
                    "the session is neither forgotten nor named for commits after `{source}`: {reason}"
                )),
            }
            HookAnswer::silent(diagnostics)
        }
        HookCall::Ignored(reason) => HookAnswer::silent(vec![reason]),
    }
}

fn exported(environment: &impl SessionEnvironment, recipient: &Recipient) -> Option<String> {
    let harness = match HarnessName::parse(HARNESS) {
        Ok(harness) => harness,
        Err(refusal) => return Some(format!("the session is not named for commits: {refusal}")),
    };
    let reference = SessionReference::new(harness, recipient.session.clone());
    match application::export_session(environment, &reference) {
        Ok(Exported::Appended | Exported::AlreadyLast) => None,
        Ok(Exported::NotOffered) => Some(
            "CLAUDE_ENV_FILE is not set, so commits made in this session are not named by the git hook of soroe"
                .to_string(),
        ),
        Err(error) => Some(format!(
            "the session is not named for commits, since its environment could not be written: {error}"
        )),
    }
}

pub fn installation_report(
    settings_file: &str,
    installation: &Installation,
    holds_knowledge: bool,
) -> String {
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
    text.push_str(
        "\nOn every start of a session, `soroe` also appends `export SOROE_SESSION=claude-code:<session id>` to the file that Claude Code names in CLAUDE_ENV_FILE, so that the git hook of soroe can name the session in each commit. Install that hook with `soroe hook install git`.\n",
    );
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
    if !holds_knowledge {
        text.push_str(
            "\nThe directory is not a git checkout with soroe knowledge, `docs/decisions` or `docs/scopes`, so the hook stays silent there until the repository has knowledge.\n",
        );
    }
    text.push_str(
        &format!("\nClaude Code starts `soroe` from the PATH, so everyone who works in this repository with Claude Code needs `soroe` on their PATH. {CLAUDE_CODE_HOOK_WITHOUT_SOROE}\n"),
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
        EnvironmentUnavailable, KnowledgeSource, Located, MemoryUnavailable, Reading,
        RepositoryRoot, SourceUnavailable,
    };
    use soroe_core::domain::{
        AtLeastOne, Day, Decision, DecisionId, DecisionText, DeliveryRecord, Origin, PathPattern,
        Recipient, RepositoryPath, Scope, ScopeId, Status,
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
                    owners: AtLeastOne::from_vec(vec![
                        soroe_core::domain::Owner::parse("ana").unwrap(),
                    ])
                    .unwrap(),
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
                    amended: None,
                    replaces: Vec::new(),
                    text: DecisionText {
                        decision: "Amounts are integers.".to_string(),
                        ..DecisionText::default()
                    },
                })
                .unwrap();
            reading
                .knowledge
                .add_decision(Decision {
                    id: DecisionId::parse("D-0002").unwrap(),
                    title: "Amounts are in whole cents".to_string(),
                    status: Status::Proposed,
                    scope: ScopeId::parse("cross-cutting").unwrap(),
                    origin: Origin::Inferred,
                    date: Day::parse("2026-12-21").unwrap(),
                    amended: None,
                    replaces: vec![DecisionId::parse("D-0001").unwrap()],
                    text: DecisionText {
                        decision: "Amounts are integers of cents.".to_string(),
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
                repository: RepositoryRoot::at("/repo"),
            })
        }
    }

    #[derive(Default)]
    struct Memory(RefCell<BTreeMap<Recipient, DeliveryRecord>>);

    struct Held<'a>(&'a Memory, Recipient);

    impl SessionMemory for Memory {
        type Held<'a> = Held<'a>;

        fn hold(
            &self,
            recipient: &Recipient,
            _repository: &RepositoryRoot,
        ) -> Result<Held<'_>, MemoryUnavailable> {
            Ok(Held(self, recipient.clone()))
        }

        fn forget(&self, recipient: &Recipient) -> Result<(), MemoryUnavailable> {
            self.0.borrow_mut().remove(recipient);
            Ok(())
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

    #[derive(Default)]
    struct Environment(RefCell<String>);

    impl SessionEnvironment for Environment {
        fn read(&self) -> Result<String, EnvironmentUnavailable> {
            Ok(self.0.borrow().clone())
        }

        fn append(&self, text: &str) -> Result<(), EnvironmentUnavailable> {
            self.0.borrow_mut().push_str(text);
            Ok(())
        }
    }

    struct NoEnvironment;

    impl SessionEnvironment for NoEnvironment {
        fn read(&self) -> Result<String, EnvironmentUnavailable> {
            Err(EnvironmentUnavailable::NotOffered)
        }

        fn append(&self, _text: &str) -> Result<(), EnvironmentUnavailable> {
            Err(EnvironmentUnavailable::NotOffered)
        }
    }

    fn written(input: &str, memory: &Memory) -> (String, Vec<String>) {
        let answered = answer(input, &Repository, memory, &Environment::default());
        let stdout = answered.stdout.clone();
        (stdout, answered.written())
    }

    #[test]
    fn an_edit_answers_with_the_context_once_per_session() {
        let memory = Memory::default();
        let (stdout, diagnostics) = written(&edit("s1", "/repo/src/a.rs"), &memory);
        let value: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(value["hookSpecificOutput"]["hookEventName"], "PostToolUse");
        let context = value["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap();
        assert!(context.contains("D-0001 (accepted, scope `cross-cutting`): Amounts are in cents"));
        assert!(context.contains("> Amounts are integers."));
        assert!(context.contains("D-0002, proposed and not yet ruled on, would replace it."));
        assert_eq!(diagnostics, Vec::<String>::new());
        assert_eq!(
            written(&edit("s1", "/repo/src/b.rs"), &memory),
            (String::new(), Vec::new())
        );
    }

    #[test]
    fn an_answer_that_was_not_written_is_not_remembered() {
        let memory = Memory::default();
        let answered = answer(
            &edit("s1", "/repo/src/a.rs"),
            &Repository,
            &memory,
            &NoEnvironment,
        );
        assert!(!answered.stdout.is_empty());
        let diagnostics = answered.not_written("broken pipe");
        assert!(diagnostics[0].contains("nothing is remembered as given: broken pipe"));
        assert!(memory.0.borrow().is_empty());
        assert!(!written(&edit("s1", "/repo/src/a.rs"), &memory).0.is_empty());
    }

    #[test]
    fn a_compaction_makes_the_next_edit_answer_again() {
        let memory = Memory::default();
        written(&edit("s1", "/repo/src/a.rs"), &memory);
        let compacted = written(
            r#"{"session_id":"s1","hook_event_name":"SessionStart","source":"compact"}"#,
            &memory,
        );
        assert_eq!(compacted, (String::new(), Vec::new()));
        assert!(!written(&edit("s1", "/repo/src/a.rs"), &memory).0.is_empty());
    }

    fn start(session: &str, source: &str) -> String {
        serde_json::json!({
            "session_id": session,
            "hook_event_name": "SessionStart",
            "source": source,
        })
        .to_string()
    }

    #[test]
    fn every_start_exports_the_session_once_for_the_git_hook() {
        let memory = Memory::default();
        let environment = Environment::default();
        for source in ["startup", "resume", "compact"] {
            let answered = answer(&start("s1", source), &Repository, &memory, &environment);
            assert_eq!(answered.stdout, "");
            assert_eq!(answered.written(), Vec::<String>::new());
        }
        assert_eq!(
            *environment.0.borrow(),
            "export SOROE_SESSION=claude-code:s1\n"
        );
        let refused = answer(
            &start("../x", "startup"),
            &Repository,
            &memory,
            &environment,
        );
        assert!(refused.written()[0].contains("neither forgotten nor named"));
        assert_eq!(
            *environment.0.borrow(),
            "export SOROE_SESSION=claude-code:s1\n"
        );
        let unset = answer(
            &start("s2", "startup"),
            &Repository,
            &memory,
            &NoEnvironment,
        );
        assert!(unset.written()[0].starts_with("CLAUDE_ENV_FILE is not set"));
    }

    #[test]
    fn a_hostile_session_still_gets_the_context_and_a_diagnostic() {
        let memory = Memory::default();
        let (stdout, diagnostics) = written(&edit("../../x", "/repo/src/a.rs"), &memory);
        assert!(!stdout.is_empty());
        assert!(diagnostics[0].starts_with("this session is not remembered"));
        assert!(memory.0.borrow().is_empty());
    }

    #[test]
    fn malformed_input_prints_nothing_and_says_why_on_the_side() {
        let (stdout, diagnostics) = written("{ not json", &Memory::default());
        assert_eq!(stdout, "");
        assert!(diagnostics[0].starts_with("the input is not JSON"));
    }

    #[test]
    fn the_report_names_the_file_the_entries_and_the_path_requirement() {
        let report = installation_report(".claude/settings.json", &install(None).unwrap(), true);
        assert!(report.starts_with("soroe: created .claude/settings.json"));
        assert!(report.contains("PostToolUse with the matcher \"Edit|Write\": runs `soroe hook claude-code` with a timeout of 10 seconds"));
        assert!(report.contains("SessionStart with the matcher \"*\""));
        assert!(report.contains("export SOROE_SESSION=claude-code:<session id>"));
        assert!(report.contains("\"args\": [\n"));
        assert!(report.contains("needs `soroe` on their PATH"));
        assert!(!report.contains("alphabetical"));
        let again = installation_report(
            ".claude/settings.json",
            &install(Some(&install(None).unwrap().text)).unwrap(),
            true,
        );
        assert!(again.contains("Nothing was written."));
        let rewritten =
            installation_report(".claude/settings.json", &install(Some("{}")).unwrap(), true);
        assert!(rewritten.contains("alphabetical order"));
        assert!(!rewritten.contains("stays silent"));
        let elsewhere =
            installation_report(".claude/settings.json", &install(None).unwrap(), false);
        assert!(
            elsewhere.contains("the hook stays silent there until the repository has knowledge")
        );
    }
}
