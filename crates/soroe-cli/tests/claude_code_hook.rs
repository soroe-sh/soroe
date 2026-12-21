#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

struct Scratch {
    root: PathBuf,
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

    fn soroe(&self, words: &[&str], input: &[u8]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(words)
            .env("SOROE_SESSION_MEMORY", self.memory())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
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

fn memory_files(scratch: &Scratch) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(scratch.memory())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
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

    assert_eq!(
        memory_files(&scratch),
        ["session-1.delivered", "session-2.delivered"]
    );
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
    assert_eq!(memory_files(&scratch), ["session-9.delivered"]);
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
            let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
                .args(["hook", "claude-code"])
                .env("SOROE_SESSION_MEMORY", scratch.memory())
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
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
    let written = fs::read_to_string(scratch.memory().join("session-1.delivered")).unwrap();
    assert_eq!(written, "soroe delivered decisions, version 1\nD-0001\n");
}
