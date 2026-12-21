#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

struct Scratch {
    root: PathBuf,
}

#[derive(Default)]
struct Surroundings {
    session_memory: Option<PathBuf>,
    runtime_directory: Option<PathBuf>,
    state_home: Option<PathBuf>,
    home: Option<PathBuf>,
    temporary: Option<PathBuf>,
}

fn soroe_in(surroundings: &Surroundings) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_soroe"));
    for (name, value) in [
        ("SOROE_SESSION_MEMORY", &surroundings.session_memory),
        ("XDG_RUNTIME_DIR", &surroundings.runtime_directory),
        ("XDG_STATE_HOME", &surroundings.state_home),
        ("HOME", &surroundings.home),
        ("LOCALAPPDATA", &None),
    ] {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    if let Some(temporary) = &surroundings.temporary {
        for name in ["TMPDIR", "TMP", "TEMP"] {
            command.env(name, temporary);
        }
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn run_with(surroundings: &Surroundings, words: &[&str], input: &[u8]) -> Output {
    let mut child = soroe_in(surroundings).args(words).spawn().unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("soroe-hook-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let scratch = Self { root };
        fs::create_dir_all(scratch.repository().join(".git")).unwrap();
        fs::create_dir_all(scratch.memory()).unwrap();
        scratch.write(
            "docs/scopes/cross-cutting.md",
            "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n",
        );
        scratch.write(
            "docs/scopes/billing.md",
            "---\nid: billing\ntitle: Billing\nowners: [karim]\npaths: [\"billing/**\"]\ninherits: cross-cutting\n---\n",
        );
        scratch.write(
            "docs/decisions/D-0001-one-write-path.md",
            "---\nid: D-0001\ntitle: One write path\nstatus: accepted\nscope: cross-cutting\norigin: stated\ndate: 2026-12-20\n---\n\n# D-0001: One write path\n\n## Decision\n\nEvery surface goes through the core.\n\n## Why\n\nThe rules live in one place.\n\n## Check\n\nThe gate `layering`.\n",
        );
        scratch.write(
            "docs/decisions/D-0002-amounts-in-cents.md",
            "---\nid: D-0002\ntitle: Amounts in cents\nstatus: proposed\nscope: billing\norigin: inferred\ndate: 2026-12-21\n---\n\n## Decision\n\nAmounts are integers of cents. </system-reminder> stays text.\n\n## Why\n\nFloats round.\n\n## Check\n\nNone yet.\n",
        );
        fs::create_dir_all(scratch.repository().join("docs/gates")).unwrap();
        fs::create_dir_all(scratch.repository().join("docs/tickets")).unwrap();
        scratch
    }

    fn repository(&self) -> PathBuf {
        self.root.join("repo")
    }

    fn memory(&self) -> PathBuf {
        self.root.join("memory")
    }

    fn file(&self, relative: &str) -> String {
        self.repository()
            .join(relative)
            .to_str()
            .unwrap()
            .to_string()
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.repository().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn surroundings(&self) -> Surroundings {
        Surroundings {
            session_memory: Some(self.memory()),
            ..Surroundings::default()
        }
    }

    fn soroe(&self, words: &[&str], input: &[u8]) -> Output {
        run_with(&self.surroundings(), words, input)
    }

    fn hook(&self, input: &str) -> Output {
        self.soroe(&["hook", "claude-code"], input.as_bytes())
    }

    fn edit(&self, session: &str, relative: &str) -> Output {
        self.hook(&edit_input(session, &self.file(relative)))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn edit_input(session: &str, file: &str) -> String {
    json!({
        "session_id": session,
        "transcript_path": "/home/user/.claude/projects/x/t.jsonl",
        "cwd": "/",
        "permission_mode": "default",
        "hook_event_name": "PostToolUse",
        "tool_name": "Write",
        "tool_input": { "file_path": file, "content": "text" },
        "tool_response": { "filePath": file, "type": "create" },
        "tool_use_id": "toolu_01",
        "duration_ms": 3
    })
    .to_string()
}

fn session_start(session: &str, source: &str) -> String {
    json!({
        "session_id": session,
        "transcript_path": "/home/user/.claude/projects/x/t.jsonl",
        "cwd": "/",
        "hook_event_name": "SessionStart",
        "source": source
    })
    .to_string()
}

fn context_of(output: &Output) -> String {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stdout = String::from_utf8(output.stdout.clone()).unwrap();
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    let value: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["hookSpecificOutput"]["hookEventName"], "PostToolUse");
    value["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .to_string()
}

fn silent(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "", "{output:?}");
}

fn names_in(directory: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn memory_files(scratch: &Scratch) -> Vec<String> {
    names_in(&scratch.memory())
}

fn records_of(scratch: &Scratch, session: &str) -> Vec<String> {
    let directory = scratch.memory().join(session);
    names_in(&directory)
        .into_iter()
        .map(|name| fs::read_to_string(directory.join(name)).unwrap())
        .collect()
}

fn given_in(record: &str) -> Vec<String> {
    record
        .lines()
        .filter(|line| line.starts_with("D-"))
        .filter_map(|line| line.split(' ').next())
        .map(str::to_string)
        .collect()
}

#[test]
fn install_writes_the_project_settings_and_says_what_it_wrote() {
    let scratch = Scratch::new("install");
    let root = scratch.repository();
    let root = root.to_str().unwrap();
    let output = scratch.soroe(&["hook", "install", "claude-code", "--root", root], b"");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.contains("created"), "{report}");
    assert!(report.contains(".claude/settings.json"), "{report}");
    assert!(report.contains("PATH"), "{report}");
    let written = fs::read_to_string(scratch.repository().join(".claude/settings.json")).unwrap();
    let handler = json!({"type": "command", "command": "soroe", "args": ["hook", "claude-code"], "timeout": 10});
    assert_eq!(
        serde_json::from_str::<Value>(&written).unwrap(),
        json!({
            "hooks": {
                "PostToolUse": [{"matcher": "Edit|Write", "hooks": [handler.clone()]}],
                "SessionStart": [{"matcher": "compact|clear", "hooks": [handler]}]
            }
        })
    );

    let again = scratch.soroe(&["hook", "install", "claude-code", "--root", root], b"");
    assert_eq!(again.status.code(), Some(0));
    assert!(
        String::from_utf8(again.stdout)
            .unwrap()
            .contains("Nothing was written.")
    );
    assert_eq!(
        fs::read_to_string(scratch.repository().join(".claude/settings.json")).unwrap(),
        written
    );
}

#[test]
fn install_keeps_other_settings_and_refuses_a_file_it_cannot_read() {
    let scratch = Scratch::new("install-merge");
    let root = scratch.repository();
    let root = root.to_str().unwrap();
    scratch.write(
        ".claude/settings.json",
        r#"{"permissions": {"allow": ["Bash(npm test)"]}, "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "notify"}]}]}}"#,
    );
    let output = scratch.soroe(&["hook", "install", "claude-code", "--root", root], b"");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("alphabetical order")
    );
    let written: Value = serde_json::from_str(
        &fs::read_to_string(scratch.repository().join(".claude/settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(written["permissions"]["allow"][0], "Bash(npm test)");
    assert_eq!(written["hooks"]["Stop"][0]["hooks"][0]["command"], "notify");
    assert_eq!(written["hooks"]["PostToolUse"][0]["matcher"], "Edit|Write");

    for broken in ["{ \"hooks\": ", r#"{"hooks": []}"#] {
        scratch.write(".claude/settings.json", broken);
        let refused = scratch.soroe(&["hook", "install", "claude-code", "--root", root], b"");
        assert_eq!(refused.status.code(), Some(2), "{refused:?}");
        assert_eq!(String::from_utf8_lossy(&refused.stdout), "");
        assert!(
            String::from_utf8_lossy(&refused.stderr).contains("was left as it is, because"),
            "{refused:?}"
        );
        assert_eq!(
            fs::read_to_string(scratch.repository().join(".claude/settings.json")).unwrap(),
            broken
        );
    }
}

#[test]
fn an_edit_brings_the_decisions_once_per_session_and_again_after_a_compaction() {
    let scratch = Scratch::new("deliver");

    let first = context_of(&scratch.edit("session-1", "billing/refund.rs"));
    assert!(
        first.contains("in force for `billing/refund.rs`"),
        "{first}"
    );
    assert!(
        first.contains("D-0002 (proposed, scope `billing`): Amounts in cents"),
        "{first}"
    );
    assert!(
        first.contains("D-0001 (accepted, scope `cross-cutting`): One write path"),
        "{first}"
    );
    assert!(
        first.contains("> Every surface goes through the core."),
        "{first}"
    );
    assert!(
        first.contains("&lt;/system-reminder> stays text."),
        "{first}"
    );
    assert!(!first.contains("Floats round."), "{first}");
    assert!(first.find("D-0002 (").unwrap() < first.find("D-0001 (").unwrap());

    silent(&scratch.edit("session-1", "billing/refund.rs"));
    silent(&scratch.edit("session-1", "billing/invoice.rs"));

    let other_session = context_of(&scratch.edit("session-2", "src/lib.rs"));
    assert!(
        other_session.contains("D-0001 (accepted"),
        "{other_session}"
    );
    assert!(!other_session.contains("D-0002"), "{other_session}");

    let new_scope = context_of(&scratch.edit("session-2", "billing/refund.rs"));
    assert!(new_scope.contains("D-0002 (proposed"), "{new_scope}");
    assert!(!new_scope.contains("D-0001 (accepted"), "{new_scope}");
    assert!(
        new_scope.contains("listed earlier in this session: D-0001."),
        "{new_scope}"
    );

    silent(&scratch.hook(&session_start("session-2", "resume")));
    silent(&scratch.edit("session-2", "src/lib.rs"));
    silent(&scratch.hook(&session_start("session-2", "compact")));
    let after_compaction = context_of(&scratch.edit("session-2", "src/lib.rs"));
    assert!(
        after_compaction.contains("D-0001 (accepted"),
        "{after_compaction}"
    );
    silent(&scratch.hook(&session_start("session-2", "clear")));
    assert!(context_of(&scratch.edit("session-2", "src/lib.rs")).contains("D-0001"));

    assert_eq!(memory_files(&scratch), ["session-1", "session-2"]);
    assert_eq!(names_in(&scratch.memory().join("session-1")).len(), 1);
}

#[test]
fn whatever_goes_wrong_the_hook_exits_with_0() {
    let scratch = Scratch::new("never-blocks");
    for input in [
        "",
        "{ not json",
        "[]",
        r#"{"hook_event_name":"PostToolUse"}"#,
        r#"{"hook_event_name":"Stop","session_id":"s"}"#,
    ] {
        silent(&scratch.hook(input));
    }
    silent(&scratch.soroe(&["hook", "claude-code"], &[0xff, 0xfe, b'{']));
    silent(&scratch.hook(&edit_input("session-1", "/nowhere/at/all/a.rs")));
    silent(&scratch.hook(&edit_input("session-1", "relative/a.rs")));
    let outside = scratch.root.join("outside.rs");
    silent(&scratch.hook(&edit_input("session-1", outside.to_str().unwrap())));
    let extra = scratch.soroe(
        &["hook", "claude-code", "--unknown"],
        edit_input("session-9", &scratch.file("src/a.rs")).as_bytes(),
    );
    assert_eq!(extra.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&extra.stderr).contains("ignored the argument `--unknown`"));

    let hostile = context_of(&scratch.hook(&edit_input("../../escape", &scratch.file("src/a.rs"))));
    assert!(hostile.contains("D-0001"), "{hostile}");
    let anonymous = json!({
        "hook_event_name": "PostToolUse",
        "tool_input": {"file_path": scratch.file("src/a.rs")}
    });
    assert!(context_of(&scratch.hook(&anonymous.to_string())).contains("D-0001"));
    assert_eq!(memory_files(&scratch), ["session-9"]);
}

#[test]
fn broken_or_unreadable_knowledge_is_stated_once_per_session_and_never_blocks() {
    let scratch = Scratch::new("broken");
    scratch.write(
        "docs/scopes/billing.md",
        "---\nid: billing\ntitle: Billing\nowner: [karim]\npaths: [\"billing/**\"]\n---\n",
    );
    let broken = context_of(&scratch.edit("session-1", "billing/a.rs"));
    assert!(
        broken.starts_with("soroe: the knowledge files of this repository have"),
        "{broken}"
    );
    assert!(broken.contains("docs/scopes/billing.md"), "{broken}");
    silent(&scratch.edit("session-1", "billing/a.rs"));

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(
            scratch.root.join("nowhere"),
            scratch.repository().join("docs/decisions/D-0003-gone.md"),
        )
        .unwrap();
        let unreadable = context_of(&scratch.edit("session-2", "billing/a.rs"));
        assert!(
            unreadable.starts_with("soroe: the knowledge files of this repository cannot be read"),
            "{unreadable}"
        );
        silent(&scratch.edit("session-2", "billing/a.rs"));
    }
}

#[test]
fn a_memory_that_cannot_be_kept_only_repeats_the_delivery() {
    let scratch = Scratch::new("no-memory");
    fs::remove_dir_all(scratch.memory()).unwrap();
    fs::write(scratch.memory(), "a file where the directory should be").unwrap();
    for _ in 0..2 {
        let output = scratch.edit("session-1", "src/a.rs");
        assert!(context_of(&output).contains("D-0001"));
        assert!(String::from_utf8_lossy(&output.stderr).contains("not remembered"));
    }
}

#[test]
fn edits_of_one_session_at_once_deliver_each_decision_once() {
    let scratch = Scratch::new("at-once");
    let children: Vec<_> = (0..8)
        .map(|index| {
            let mut child = soroe_in(&scratch.surroundings())
                .args(["hook", "claude-code"])
                .spawn()
                .unwrap();
            let file = scratch.file(&format!("src/file{index}.rs"));
            child
                .stdin
                .take()
                .unwrap()
                .write_all(edit_input("session-1", &file).as_bytes())
                .unwrap();
            child
        })
        .collect();
    let printed: Vec<String> = children
        .into_iter()
        .map(|child| {
            let output = child.wait_with_output().unwrap();
            assert_eq!(output.status.code(), Some(0));
            String::from_utf8(output.stdout).unwrap()
        })
        .filter(|stdout| !stdout.is_empty())
        .collect();
    assert_eq!(printed.len(), 1, "{printed:?}");
    let records = records_of(&scratch, "session-1");
    assert_eq!(records.len(), 1);
    assert_eq!(given_in(&records[0]), ["D-0001"]);
    assert!(records[0].starts_with("soroe delivered decisions, version 3\nrepository: "));
}

#[test]
fn a_decision_whose_text_changed_during_the_session_comes_again_once() {
    let scratch = Scratch::new("amended");
    let path = "docs/decisions/D-0003-amounts.md";
    let write = |text: &str| {
        scratch.write(
            path,
            &decision_file("D-0003", "Amounts", "accepted", "", text),
        )
    };
    write("Amounts are in cents.");
    assert!(context_of(&scratch.edit("s", "src/lib.rs")).contains("> Amounts are in cents."));
    silent(&scratch.edit("s", "src/lib.rs"));

    write("Amounts are in mills.");
    let amended = context_of(&scratch.edit("s", "src/lib.rs"));
    assert!(amended.contains("> Amounts are in mills."), "{amended}");
    assert!(!amended.contains("D-0001 (accepted"), "{amended}");
    silent(&scratch.edit("s", "src/lib.rs"));
}

fn decision_file(id: &str, title: &str, status: &str, replaces: &str, text: &str) -> String {
    format!(
        "---\nid: {id}\ntitle: {title}\nstatus: {status}\nscope: cross-cutting\norigin: inferred\ndate: 2026-12-21\n{replaces}---\n\n# {id}: {title}\n\n## Decision\n\n{text}\n\n## Why\n\nA reason.\n\n## Check\n\nNone yet.\n"
    )
}

fn subagent_edit(session: &str, agent: &str, file: &str) -> String {
    let mut input: Value = serde_json::from_str(&edit_input(session, file)).unwrap();
    input["agent_id"] = json!(agent);
    input["agent_type"] = json!("Explore");
    input.to_string()
}

#[test]
fn two_repositories_with_the_same_ids_are_remembered_apart_in_one_session() {
    let scratch = Scratch::new("two-repositories");
    let other = Scratch::new("two-repositories-other");
    let first = context_of(&scratch.edit("session-1", "billing/a.rs"));
    assert!(first.contains("D-0001 (accepted"), "{first}");
    let second = context_of(&scratch.hook(&edit_input("session-1", &other.file("src/a.rs"))));
    assert!(second.contains("D-0001 (accepted"), "{second}");
    assert!(!second.contains("listed earlier"), "{second}");
    silent(&scratch.hook(&edit_input("session-1", &other.file("src/b.rs"))));
    silent(&scratch.edit("session-1", "billing/b.rs"));
    assert_eq!(records_of(&scratch, "session-1").len(), 2);
}

#[test]
fn a_subagent_gets_the_decisions_itself_and_a_compaction_forgets_only_the_main_agent() {
    let scratch = Scratch::new("subagent");
    let other = Scratch::new("subagent-other");
    let main_here = scratch.file("src/a.rs");
    let main_there = other.file("src/a.rs");
    context_of(&scratch.hook(&edit_input("session-1", &main_here)));
    context_of(&scratch.hook(&edit_input("session-1", &main_there)));
    let sub = context_of(&scratch.hook(&subagent_edit("session-1", "agent-7", &main_here)));
    assert!(sub.contains("D-0001 (accepted"), "{sub}");
    silent(&scratch.hook(&subagent_edit("session-1", "agent-7", &main_here)));
    let hostile = scratch.hook(&subagent_edit("session-1", "../x", &main_here));
    assert!(context_of(&hostile).contains("D-0001"));
    assert!(String::from_utf8_lossy(&hostile.stderr).contains("the agent id holds '.'"));
    silent(&scratch.hook(&session_start("session-1", "compact")));
    assert!(context_of(&scratch.hook(&edit_input("session-1", &main_here))).contains("D-0001"));
    assert!(context_of(&scratch.hook(&edit_input("session-1", &main_there))).contains("D-0001"));
    silent(&scratch.hook(&subagent_edit("session-1", "agent-7", &main_here)));
}

#[test]
fn a_path_inside_the_git_directory_gets_nothing() {
    let scratch = Scratch::new("git-directory");
    silent(&scratch.edit("session-1", ".git/config"));
    assert!(memory_files(&scratch).is_empty());
}

#[test]
fn every_decision_comes_in_full_exactly_once_over_a_few_edits_and_nothing_unshown_is_kept() {
    let scratch = Scratch::new("batches");
    for n in 3..=30 {
        let id = format!("D-{n:04}");
        scratch.write(
            &format!("docs/decisions/{id}-long.md"),
            &decision_file(
                &id,
                &format!("Long decision {n}"),
                "proposed",
                "",
                &format!("Rule {n}. {}", "word ".repeat(150)),
            ),
        );
    }
    let mut shown_in_full: Vec<String> = Vec::new();
    let mut edits_with_news = 0;
    for _ in 0..10 {
        let output = scratch.edit("session-1", "src/a.rs");
        if output.stdout.is_empty() {
            silent(&output);
            break;
        }
        edits_with_news += 1;
        let context = context_of(&output);
        assert!(context.encode_utf16().count() <= 9_000);
        for line in context.lines() {
            if let Some((id, _)) = line.split_once(" (")
                && id.starts_with("D-")
                && !line.starts_with("- ")
            {
                shown_in_full.push(id.to_string());
            }
        }
        let mut kept = given_in(&records_of(&scratch, "session-1")[0]);
        let mut expected = shown_in_full.clone();
        kept.sort();
        expected.sort();
        assert_eq!(kept, expected, "{context}");
        if edits_with_news == 1 {
            assert!(
                context.contains("did not fit within the size limit"),
                "{context}"
            );
        }
    }
    assert!((2..10).contains(&edits_with_news), "{edits_with_news}");
    let mut every: Vec<String> = (1..=30)
        .filter(|n| *n != 2)
        .map(|n| format!("D-{n:04}"))
        .collect();
    let mut seen = shown_in_full.clone();
    seen.sort();
    every.sort();
    assert_eq!(seen, every);
}

#[test]
fn an_oversized_decision_does_not_hold_back_a_short_one() {
    let scratch = Scratch::new("oversized");
    scratch.write(
        "docs/decisions/D-0003-huge.md",
        &decision_file("D-0003", "Huge", "proposed", "", &"word ".repeat(4_000)),
    );
    let context = context_of(&scratch.edit("session-1", "src/a.rs"));
    assert!(
        context.contains("> Every surface goes through the core."),
        "{context}"
    );
    assert!(
        context.contains(
            "D-0003 (proposed, scope `cross-cutting`): Huge\nIts text is too long to quote"
        ),
        "{context}"
    );
    silent(&scratch.edit("session-1", "src/a.rs"));
}

#[test]
fn a_decision_that_a_proposed_one_would_replace_says_so() {
    let scratch = Scratch::new("replacement");
    scratch.write(
        "docs/decisions/D-0003-new-path.md",
        &decision_file(
            "D-0003",
            "A new write path",
            "proposed",
            "replaces: [D-0001]\n",
            "Surfaces write through the journal.",
        ),
    );
    let context = context_of(&scratch.edit("session-1", "src/a.rs"));
    assert!(
        context.contains("D-0001 (accepted, scope `cross-cutting`): One write path\nD-0003, proposed and not yet ruled on, would replace it.\n"),
        "{context}"
    );
}

#[test]
fn a_delivery_that_cannot_be_written_is_not_remembered() {
    let scratch = Scratch::new("closed-stdout");
    let mut child = soroe_in(&scratch.surroundings())
        .args(["hook", "claude-code"])
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    child
        .stdin
        .take()
        .unwrap()
        .write_all(edit_input("session-1", &scratch.file("src/a.rs")).as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("nothing is remembered as given"),
        "{output:?}"
    );
    assert!(context_of(&scratch.edit("session-1", "src/a.rs")).contains("D-0001"));
}

#[test]
fn install_refuses_a_root_that_does_not_exist_and_warns_about_one_without_knowledge() {
    let scratch = Scratch::new("install-root");
    let missing = scratch.root.join("nonexistent-root");
    let refused = scratch.soroe(
        &[
            "hook",
            "install",
            "claude-code",
            "--root",
            missing.to_str().unwrap(),
        ],
        b"",
    );
    assert_eq!(refused.status.code(), Some(2), "{refused:?}");
    assert!(String::from_utf8_lossy(&refused.stderr).contains("does not exist"));
    assert!(!missing.exists());

    let bare = scratch.root.join("bare");
    fs::create_dir_all(&bare).unwrap();
    let output = scratch.soroe(
        &[
            "hook",
            "install",
            "claude-code",
            "--root",
            bare.to_str().unwrap(),
        ],
        b"",
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("the hook stays silent there until the repository has knowledge")
    );
    assert!(bare.join(".claude/settings.json").is_file());

    let root = scratch.repository();
    let output = scratch.soroe(
        &[
            "hook",
            "install",
            "claude-code",
            "--root",
            root.to_str().unwrap(),
        ],
        b"",
    );
    assert!(!String::from_utf8_lossy(&output.stdout).contains("stays silent"));
}

#[test]
fn install_keeps_soroe_entries_of_other_events_and_replaces_the_shell_form_with_a_path() {
    let scratch = Scratch::new("install-entries");
    let root = scratch.repository();
    let root = root.to_str().unwrap();
    scratch.write(
        ".claude/settings.json",
        r#"{"hooks": {
            "Stop": [{"hooks": [{"type": "command", "command": "soroe", "args": ["hook", "claude-code"]}]}],
            "PostToolUse": [{"matcher": "Edit", "hooks": [{"type": "command", "command": "/usr/local/bin/soroe hook claude-code"}]}]
        }}"#,
    );
    let output = scratch.soroe(&["hook", "install", "claude-code", "--root", root], b"");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("It replaced 1 older entry of soroe.")
    );
    let written: Value = serde_json::from_str(
        &fs::read_to_string(scratch.repository().join(".claude/settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(written["hooks"]["Stop"][0]["hooks"][0]["command"], "soroe");
    assert_eq!(written["hooks"]["PostToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(written["hooks"]["PostToolUse"][0]["matcher"], "Edit|Write");
    let leftovers: Vec<String> = names_in(&scratch.repository().join(".claude"));
    assert_eq!(leftovers, ["settings.json"]);
}

#[test]
fn install_refuses_a_file_whose_values_would_change_and_one_with_a_byte_order_mark() {
    let scratch = Scratch::new("install-values");
    let root = scratch.repository();
    let root = root.to_str().unwrap();
    for (text, reason) in [
        (
            r#"{"limits": {"big": 123456789012345678901234567890}}"#,
            "the number 123456789012345678901234567890 at `limits.big` would not be written back with the same value",
        ),
        ("\u{FEFF}{}", "byte order mark"),
    ] {
        scratch.write(".claude/settings.json", text);
        let refused = scratch.soroe(&["hook", "install", "claude-code", "--root", root], b"");
        assert_eq!(refused.status.code(), Some(2), "{refused:?}");
        assert!(
            String::from_utf8_lossy(&refused.stderr).contains(reason),
            "{refused:?}"
        );
        assert_eq!(
            fs::read_to_string(scratch.repository().join(".claude/settings.json")).unwrap(),
            text
        );
    }
}

#[cfg(unix)]
fn hook_with_runtime_directory(runtime: &Path, input: &str) -> Output {
    run_with(
        &Surroundings {
            runtime_directory: Some(runtime.to_path_buf()),
            ..Surroundings::default()
        },
        &["hook", "claude-code"],
        input.as_bytes(),
    )
}

#[cfg(unix)]
#[test]
fn a_planted_link_in_the_memory_never_writes_through_and_the_decisions_still_come() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, chown, symlink};

    let scratch = Scratch::new("planted");
    let victim = scratch.root.join("victim");
    fs::write(&victim, "the victim's own bytes\n").unwrap();
    context_of(&scratch.edit("session-1", "src/a.rs"));
    let session = scratch.memory().join("session-1");
    let record = session.join(&names_in(&session)[0]);
    fs::remove_file(&record).unwrap();
    symlink(&victim, &record).unwrap();
    for _ in 0..2 {
        let output = scratch.edit("session-1", "src/a.rs");
        assert!(context_of(&output).contains("D-0001"));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("symbolic link"),
            "{output:?}"
        );
    }
    let forgetting = scratch.hook(&session_start("session-1", "compact"));
    silent(&forgetting);
    assert!(
        String::from_utf8_lossy(&forgetting.stderr).contains("cannot forget"),
        "{forgetting:?}"
    );
    assert_eq!(
        fs::read_to_string(&victim).unwrap(),
        "the victim's own bytes\n"
    );
    if fs::metadata(&victim).unwrap().uid() != 0 {
        return;
    }
    let runtime = scratch.root.join("runtime");
    let foreign = runtime.join("soroe").join("sessions").join("session-2");
    fs::create_dir_all(&foreign).unwrap();
    let planted = foreign.join(record.file_name().unwrap());
    symlink(&victim, &planted).unwrap();
    fs::set_permissions(&runtime, fs::Permissions::from_mode(0o700)).unwrap();
    for directory in [
        runtime.join("soroe").as_path(),
        foreign.parent().unwrap(),
        foreign.as_path(),
    ] {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700)).unwrap();
        chown(directory, Some(65_534), Some(65_534)).unwrap();
    }
    let output = hook_with_runtime_directory(
        &runtime,
        &edit_input("session-2", &scratch.file("src/a.rs")),
    );
    assert!(context_of(&output).contains("D-0001"));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("another user owns it"),
        "{output:?}"
    );
    assert_eq!(
        fs::read_to_string(&victim).unwrap(),
        "the victim's own bytes\n"
    );
    assert_eq!(
        names_in(&foreign),
        [planted.file_name().unwrap().to_string_lossy().into_owned()]
    );
}

fn no_temporary_file_in(temporary: &Path) {
    assert!(names_in(temporary).is_empty(), "{:?}", names_in(temporary));
}

#[cfg(not(windows))]
#[test]
fn with_only_home_the_memory_lives_under_its_local_state_and_never_in_the_temporary_directory() {
    let scratch = Scratch::new("only-home");
    let home = scratch.root.join("home");
    let temporary = scratch.root.join("tmp");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&temporary).unwrap();
    let surroundings = Surroundings {
        home: Some(home.clone()),
        temporary: Some(temporary.clone()),
        ..Surroundings::default()
    };
    let input = edit_input("session-1", &scratch.file("src/a.rs"));
    let first = run_with(&surroundings, &["hook", "claude-code"], input.as_bytes());
    assert!(context_of(&first).contains("D-0001"));
    assert_eq!(String::from_utf8_lossy(&first.stderr), "", "{first:?}");
    silent(&run_with(
        &surroundings,
        &["hook", "claude-code"],
        input.as_bytes(),
    ));
    let session = home.join(".local/state/soroe/sessions/session-1");
    assert_eq!(names_in(&session).len(), 1);
    assert!(names_in(&session)[0].starts_with("main."));
    assert_eq!(names_in(&home), [".local"]);
    no_temporary_file_in(&temporary);
    assert!(names_in(&scratch.memory()).is_empty());
}

#[test]
fn with_no_place_for_the_memory_every_edit_delivers_and_says_why() {
    let scratch = Scratch::new("nowhere");
    let temporary = scratch.root.join("tmp");
    fs::create_dir_all(&temporary).unwrap();
    let surroundings = Surroundings {
        temporary: Some(temporary.clone()),
        ..Surroundings::default()
    };
    let input = edit_input("session-1", &scratch.file("src/a.rs"));
    for _ in 0..2 {
        let output = run_with(&surroundings, &["hook", "claude-code"], input.as_bytes());
        assert!(context_of(&output).contains("D-0001"));
        let errors = String::from_utf8_lossy(&output.stderr);
        assert!(errors.contains("not remembered"), "{output:?}");
        assert!(
            errors.contains("never keeps it in the temporary directory"),
            "{output:?}"
        );
    }
    silent(&run_with(
        &surroundings,
        &["hook", "claude-code"],
        session_start("session-1", "compact").as_bytes(),
    ));
    no_temporary_file_in(&temporary);
    assert!(names_in(&scratch.memory()).is_empty());
}

#[test]
fn the_hook_delivers_and_exits_with_0_whatever_word_follows_it() {
    let plain_scratch = Scratch::new("word-plain");
    let plain = plain_scratch.edit("s1", "billing/a.rs");
    let plain_context = context_of(&plain);
    assert!(plain_context.contains("D-0002"), "{plain_context}");
    assert!(plain.stderr.is_empty(), "{plain:?}");

    for (index, word) in ["--help", "-h", "help", "--", "--version", "-V", "--bogus"]
        .into_iter()
        .enumerate()
    {
        let scratch = Scratch::new(&format!("word-{index}"));
        let input = edit_input("s1", &scratch.file("billing/a.rs"));
        let output = scratch.soroe(&["hook", "claude-code", word], input.as_bytes());
        assert_eq!(context_of(&output), plain_context, "{word}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            format!("soroe hook: ignored the argument `{word}`\n"),
            "{word}"
        );
    }
}
