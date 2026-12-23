#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(10);
const CORE_SCOPE: &str = "---\nid: core\ntitle: Core\nowners: [ana]\npaths: [\"src/core/**\"]\ninherits: cross-cutting\n---\n";
const CROSS_CUTTING_SCOPE: &str =
    "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n";
const DECISION: &str = "---\nid: D-0001\ntitle: One write path\nstatus: accepted\nscope: core\norigin: stated\ndate: 2026-12-20\n---\n\n## Decision\n\nText.\n\n## Why\n\nText.\n\n## Check\n\nText.\n";
const GATE: &str = "---\nid: one-writer\ntitle: One writer\nenforces: [D-0001]\ncommand: \"true\"\nproven: 2026-12-20\n---\n\n## What it checks\n\nText.\n\n## Proof\n\nText.\n";
const TICKET: &str = "---\nid: T-0001\ntitle: First\nstatus: todo\nscope: cross-cutting\ndate: 2026-12-20\n---\n\n# T-0001: First\n\n## Goal\n\nText.\n\n## Done when\n\n- Text.\n";

struct Lab {
    base: PathBuf,
}

impl Lab {
    fn new(name: &str) -> Self {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("soroe-root-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        Self {
            base: base.canonicalize().unwrap(),
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.base.join(relative)
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn knowledge_in(&self, directory: &str) {
        self.write(
            &format!("{directory}/docs/scopes/cross-cutting.md"),
            CROSS_CUTTING_SCOPE,
        );
        self.write(&format!("{directory}/docs/scopes/core.md"), CORE_SCOPE);
        self.write(
            &format!("{directory}/docs/decisions/D-0001-one-write-path.md"),
            DECISION,
        );
        self.write(&format!("{directory}/docs/gates/one-writer.md"), GATE);
        self.write(&format!("{directory}/docs/tickets/T-0001-first.md"), TICKET);
        fs::create_dir_all(self.path(&format!("{directory}/src/core/domain"))).unwrap();
    }

    fn repository(&self, directory: &str) -> PathBuf {
        self.knowledge_in(directory);
        self.git(&self.path(directory), &["init", "-q", "-b", "main"]);
        self.path(directory)
    }

    fn committed_repository(&self, directory: &str) -> PathBuf {
        let root = self.repository(directory);
        self.git(&root, &["add", "-A"]);
        self.git(&root, &["commit", "-q", "-m", "Start"]);
        root
    }

    fn git(&self, directory: &Path, words: &[&str]) -> String {
        let output = self.command("git", directory).args(words).output().unwrap();
        assert!(
            output.status.success(),
            "git {words:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>, directory: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(directory)
            .env("GIT_CEILING_DIRECTORIES", &self.base)
            .env("GIT_CONFIG_GLOBAL", self.path("no-config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "maintenance.auto")
            .env("GIT_CONFIG_VALUE_0", "false")
            .env("GIT_AUTHOR_NAME", "Ana")
            .env("GIT_AUTHOR_EMAIL", "ana@example.com")
            .env("GIT_COMMITTER_NAME", "Ana")
            .env("GIT_COMMITTER_EMAIL", "ana@example.com")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("SOROE_SESSION")
            .stdin(Stdio::null());
        command
    }

    fn soroe(&self, directory: &Path, words: &[&str]) -> Ran {
        Ran(self
            .command(env!("CARGO_BIN_EXE_soroe"), directory)
            .args(words)
            .output()
            .unwrap())
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

struct Ran(Output);

impl Ran {
    fn code(&self) -> Option<i32> {
        self.0.status.code()
    }

    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.0.stdout).into_owned()
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.0.stderr).into_owned()
    }

    fn succeeded(&self) -> String {
        assert_eq!(self.code(), Some(0), "{}{}", self.stdout(), self.stderr());
        self.stdout()
    }

    fn could_not_run(&self) -> String {
        assert_eq!(self.code(), Some(2), "{}{}", self.stdout(), self.stderr());
        assert!(self.stdout().is_empty(), "{}", self.stdout());
        self.stderr()
    }
}

fn first_lines_of_contexts(answer: &str) -> Vec<&str> {
    answer
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with(' '))
        .collect()
}

#[test]
fn every_reading_command_finds_the_root_from_a_subdirectory() {
    let lab = Lab::new("reading");
    let root = lab.repository("repo");
    let inside = root.join("src/core");
    assert!(
        lab.soroe(&inside, &["check"])
            .succeeded()
            .contains("no problem")
    );
    assert!(
        lab.soroe(&inside, &["board"])
            .succeeded()
            .contains("T-0001")
    );
    assert!(
        lab.soroe(&inside, &["gates"])
            .succeeded()
            .contains("one-writer")
    );
    assert!(
        lab.soroe(&root, &["check"])
            .succeeded()
            .contains("no problem")
    );
}

#[test]
fn a_path_given_from_a_subdirectory_is_read_from_there() {
    let lab = Lab::new("paths");
    let root = lab.repository("repo");
    let inside = root.join("src/core");
    let answer = lab
        .soroe(
            &inside,
            &[
                "context",
                "domain/day.rs",
                "../../docs/README.md",
                "./lib.rs",
            ],
        )
        .succeeded();
    assert_eq!(
        first_lines_of_contexts(&answer),
        [
            "src/core/domain/day.rs",
            "docs/README.md",
            "src/core/lib.rs"
        ]
    );
    assert!(
        answer.contains("D-0001  accepted  One write path"),
        "{answer}"
    );

    let from_the_root = lab
        .soroe(&root, &["context", "src/core/lib.rs"])
        .succeeded();
    assert_eq!(first_lines_of_contexts(&from_the_root), ["src/core/lib.rs"]);
}

#[cfg(unix)]
#[test]
fn an_absolute_path_inside_the_repository_is_read_and_one_outside_is_refused() {
    let lab = Lab::new("absolute");
    let root = lab.repository("repo");
    let inside = root.join("src/core");
    let absolute = root.join("docs/README.md");
    let answer = lab
        .soroe(&inside, &["context", absolute.to_str().unwrap()])
        .succeeded();
    assert_eq!(first_lines_of_contexts(&answer), ["docs/README.md"]);

    let outside = lab.path("elsewhere/a.rs");
    let refused = lab
        .soroe(&inside, &["context", outside.to_str().unwrap()])
        .could_not_run();
    assert!(
        refused.contains("is not a path in the repository: it is outside the repository"),
        "{refused}"
    );
}

#[test]
fn a_path_that_leaves_the_repository_from_a_subdirectory_is_refused() {
    let lab = Lab::new("leaving");
    let root = lab.repository("repo");
    let refused = lab
        .soroe(&root.join("src/core"), &["context", "../../../outside.rs"])
        .could_not_run();
    assert_eq!(
        refused,
        "soroe: `../../../outside.rs` is not a path in the repository: it leaves the repository through `..`\n"
    );
}

#[test]
fn outside_any_repository_soroe_says_so_and_reads_nothing() {
    let lab = Lab::new("outside");
    fs::create_dir_all(lab.path("nowhere/deep")).unwrap();
    for words in [
        &["check"][..],
        &["board"],
        &["gates"],
        &["context", "a.rs"],
        &["ticket", "status", "T-0001", "done"],
        &["hook", "install", "claude-code"],
        &["hook", "install", "git"],
        &["mcp"],
        &["ui", "--port", "0"],
    ] {
        let refused = lab.soroe(&lab.path("nowhere/deep"), words).could_not_run();
        assert!(
            refused.contains(
                "is in no git repository, so soroe does not know which repository to read"
            ),
            "{words:?}: {refused}"
        );
    }
    assert!(!lab.path("nowhere/deep/.claude").exists());
}

#[test]
fn outside_any_repository_a_directory_with_knowledge_above_is_named() {
    let lab = Lab::new("plain");
    lab.knowledge_in("plain");
    let refused = lab
        .soroe(&lab.path("plain/src/core"), &["check"])
        .could_not_run();
    let plain = lab.path("plain");
    assert!(
        refused.contains(&format!(
            "{} holds knowledge files: name it with `--root {}` to read it",
            plain.display(),
            plain.display()
        )),
        "{refused}"
    );
    assert!(
        lab.soroe(
            &lab.path("plain/src/core"),
            &["check", "--root", plain.to_str().unwrap()]
        )
        .succeeded()
        .contains("no problem")
    );
}

#[test]
fn a_named_root_is_read_from_anywhere_and_its_paths_from_the_root() {
    let lab = Lab::new("named");
    let root = lab.repository("repo");
    fs::create_dir_all(lab.path("elsewhere")).unwrap();
    let elsewhere = lab.path("elsewhere");
    let named = root.to_str().unwrap();
    assert!(
        lab.soroe(&elsewhere, &["check", "--root", named])
            .succeeded()
            .contains("no problem")
    );
    let answer = lab
        .soroe(
            &root.join("src/core"),
            &["context", "docs/README.md", "--root", named],
        )
        .succeeded();
    assert_eq!(first_lines_of_contexts(&answer), ["docs/README.md"]);
    let relative = lab
        .soroe(&root.join("src/core"), &["check", "--root", "../.."])
        .succeeded();
    assert!(relative.contains("no problem"), "{relative}");
}

#[test]
fn a_named_directory_inside_the_repository_is_refused_with_the_root_to_name() {
    let lab = Lab::new("named-below");
    let root = lab.repository("repo");
    let below = root.join("src");
    for words in [
        &["check", "--root", below.to_str().unwrap()][..],
        &[
            "hook",
            "install",
            "claude-code",
            "--root",
            below.to_str().unwrap(),
        ],
        &["hook", "install", "git", "--root", below.to_str().unwrap()],
    ] {
        let refused = lab.soroe(&lab.base, words).could_not_run();
        assert_eq!(
            refused,
            format!(
                "soroe: `--root` names {}, a directory inside the repository at {}, not its root. Name the root with `--root {}`, or leave `--root` out and soroe finds it from the current directory\n",
                below.display(),
                root.display(),
                root.display()
            ),
            "{words:?}"
        );
    }
    assert!(!below.join(".claude").exists());
}

#[test]
fn inside_the_git_directory_there_is_no_working_tree_to_read() {
    let lab = Lab::new("git-directory");
    let root = lab.repository("repo");
    let refused = lab
        .soroe(&root.join(".git/refs"), &["check"])
        .could_not_run();
    assert!(
        refused
            .contains("where git keeps a repository, and there is no working tree to read there"),
        "{refused}"
    );
}

#[test]
fn a_worktree_is_read_as_its_own_repository() {
    let lab = Lab::new("worktree");
    let root = lab.committed_repository("repo");
    lab.git(&root, &["worktree", "add", "-q", "../tree"]);
    lab.write("repo/docs/scopes/broken.md", "not knowledge\n");
    assert_eq!(lab.soroe(&root, &["check"]).code(), Some(1));
    let tree = lab.path("tree");
    fs::create_dir_all(tree.join("src/core")).unwrap();
    assert!(
        lab.soroe(&tree.join("src/core"), &["check"])
            .succeeded()
            .contains("no problem")
    );
    let answer = lab
        .soroe(&tree.join("src/core"), &["context", "lib.rs"])
        .succeeded();
    assert_eq!(first_lines_of_contexts(&answer), ["src/core/lib.rs"]);
}

#[test]
fn a_repository_nested_in_another_is_its_own_root() {
    let lab = Lab::new("nested");
    let root = lab.repository("repo");
    fs::create_dir_all(root.join("vendor/other/src")).unwrap();
    lab.git(&root.join("vendor/other"), &["init", "-q", "-b", "main"]);
    let nested = lab.soroe(&root.join("vendor/other/src"), &["check"]);
    assert_eq!(nested.code(), Some(1), "{}", nested.stderr());
    assert!(
        nested
            .stdout()
            .contains("docs/decisions:1: this directory is missing"),
        "{}",
        nested.stdout()
    );
}

#[test]
fn soroe_finds_its_root_without_git_on_the_path() {
    let lab = Lab::new("no-git");
    let root = lab.repository("repo");
    let ran = Ran(lab
        .command(env!("CARGO_BIN_EXE_soroe"), &root.join("src/core"))
        .env("PATH", lab.path("empty-path"))
        .arg("check")
        .output()
        .unwrap());
    assert!(ran.succeeded().contains("no problem"));
}

#[test]
fn tickets_are_written_at_the_root_from_a_subdirectory() {
    let lab = Lab::new("tickets");
    let root = lab.repository("repo");
    let inside = root.join("src/core");
    let changed = lab
        .soroe(&inside, &["ticket", "status", "T-0001", "in-progress"])
        .succeeded();
    assert_eq!(
        changed,
        format!(
            "soroe ticket: T-0001 is now in-progress in {}\n",
            root.join("docs/tickets/T-0001-first.md").display()
        )
    );
    assert!(
        fs::read_to_string(root.join("docs/tickets/T-0001-first.md"))
            .unwrap()
            .contains("status: in-progress")
    );
    let created = lab
        .soroe(
            &inside,
            &[
                "ticket",
                "new",
                "--title",
                "Second",
                "--scope",
                "core",
                "--goal",
                "Do it.",
                "--done-when",
                "Done.",
            ],
        )
        .succeeded();
    assert!(
        created.contains(&format!(
            "T-0002 created in {}",
            root.join("docs/tickets/T-0002-second.md").display()
        )),
        "{created}"
    );
    assert!(root.join("docs/tickets/T-0002-second.md").is_file());
    assert!(!inside.join("docs").exists());
}

#[test]
fn the_hooks_are_installed_at_the_root_from_a_subdirectory() {
    let lab = Lab::new("hooks");
    let root = lab.repository("repo");
    let inside = root.join("src/core");
    lab.soroe(&inside, &["hook", "install", "claude-code"])
        .succeeded();
    assert!(root.join(".claude/settings.json").is_file());
    assert!(!inside.join(".claude").exists());

    let installed = lab.soroe(&inside, &["hook", "install", "git"]).succeeded();
    assert!(
        root.join(".git/hooks/prepare-commit-msg").is_file(),
        "{installed}"
    );
    lab.soroe(&inside, &["hook", "uninstall", "git"])
        .succeeded();
    assert!(!root.join(".git/hooks/prepare-commit-msg").exists());
}

#[cfg(unix)]
#[test]
fn a_commit_from_a_subdirectory_is_marked_by_the_git_hook() {
    use std::ffi::OsString;

    let lab = Lab::new("commit");
    let root = lab.committed_repository("repo");
    let inside = root.join("src/core");
    lab.soroe(&inside, &["hook", "install", "git"]).succeeded();
    lab.write("repo/src/core/lib.rs", "fn main() {}\n");
    lab.git(&inside, &["add", "lib.rs"]);
    let binaries = Path::new(env!("CARGO_BIN_EXE_soroe")).parent().unwrap();
    let mut path = OsString::from(binaries);
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    let committed = lab
        .command("git", &inside)
        .args(["commit", "-q", "-m", "Add the core"])
        .env("PATH", path)
        .env("SOROE_SESSION", "claude-code:s1")
        .output()
        .unwrap();
    assert!(
        committed.status.success(),
        "{}",
        String::from_utf8_lossy(&committed.stderr)
    );
    let message = lab.git(&inside, &["log", "-1", "--format=%B"]);
    assert!(
        message.contains("Soroe-Session: claude-code:s1"),
        "{message}"
    );
}

#[test]
fn the_mcp_server_reads_the_repository_it_was_started_in() {
    let lab = Lab::new("mcp");
    let root = lab.repository("repo");
    let mut child = lab
        .command(env!("CARGO_BIN_EXE_soroe"), &root.join("src/core"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let request = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_tickets","arguments":{},"#,
        r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{},"io.modelcontextprotocol/clientInfo":{"name":"test","version":"1"}}}}"#,
        "\n"
    );
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let answer = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(answer.contains("T-0001"), "{answer}");
}

#[test]
fn the_local_page_reads_the_repository_it_was_started_in() {
    let lab = Lab::new("ui");
    let root = lab.repository("repo");
    let mut child = lab
        .command(env!("CARGO_BIN_EXE_soroe"), &root.join("src/core"))
        .args(["ui", "--port", "0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(stdout).read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = receiver.recv_timeout(PATIENCE).unwrap();
    let address = line
        .trim()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    let mut stream = TcpStream::connect(&address).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    stream
        .write_all(
            format!("GET / HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .unwrap();
    let mut page = String::new();
    stream.read_to_string(&mut page).unwrap();
    let _ = child.kill();
    let _ = child.wait();
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("T-0001"), "{page}");
}

fn files_under(directory: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut waiting = vec![directory.to_path_buf()];
    while let Some(next) = waiting.pop() {
        for entry in fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                waiting.push(path);
            } else {
                found.push((path.clone(), fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

fn a_vendored_folder(lab: &Lab) -> (PathBuf, PathBuf) {
    let outer = lab.committed_repository("outer");
    lab.knowledge_in("outer/vendor/proj");
    fs::create_dir_all(lab.path("outer/vendor/proj/src/deep")).unwrap();
    (outer.clone(), outer.join("vendor/proj"))
}

fn hook_input(file: &Path) -> String {
    serde_json::json!({
        "session_id": "session-1",
        "transcript_path": "/home/user/.claude/projects/x/t.jsonl",
        "cwd": "/",
        "hook_event_name": "PostToolUse",
        "tool_name": "Write",
        "tool_input": { "file_path": file, "content": "text" },
        "tool_response": { "filePath": file, "type": "create" },
        "tool_use_id": "toolu_01",
        "duration_ms": 3
    })
    .to_string()
}

fn the_claude_code_hook(lab: &Lab, memory: &str, file: &Path) -> Output {
    let mut child = lab
        .command(env!("CARGO_BIN_EXE_soroe"), &lab.base)
        .args(["hook", "claude-code"])
        .env("SOROE_SESSION_MEMORY", lab.path(memory))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(hook_input(file).as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn a_folder_with_knowledge_and_no_git_inside_a_repository_is_refused_by_every_command() {
    let lab = Lab::new("vendored");
    let (outer, inner) = a_vendored_folder(&lab);
    let before = files_under(&outer);
    let new_ticket = [
        "ticket",
        "new",
        "--title",
        "Probe",
        "--scope",
        "cross-cutting",
        "--goal",
        "g",
        "--done-when",
        "x",
    ];
    let commands: [&[&str]; 10] = [
        &["check"],
        &["board"],
        &["gates"],
        &["context", "src/a.rs"],
        &new_ticket,
        &["ticket", "status", "T-0001", "in-progress"],
        &["hook", "install", "claude-code"],
        &["hook", "install", "git"],
        &["hook", "uninstall", "git"],
        &["amendments", "--base", "HEAD", "--main", "HEAD"],
    ];
    for directory in [inner.clone(), inner.join("src/deep")] {
        for words in commands {
            let refused = lab.soroe(&directory, words).could_not_run();
            assert!(
                refused.contains(&inner.display().to_string())
                    && refused.contains(&format!("the git repository at {}", outer.display()))
                    && refused.contains(&format!("`--root {}`", inner.display()))
                    && refused.contains(&format!("`--root {}`", outer.display())),
                "{words:?} from {}: {refused}",
                directory.display()
            );
        }
    }
    assert_eq!(files_under(&outer), before);
}

#[test]
fn a_vendored_folder_is_read_and_written_when_it_or_the_outer_repository_is_named() {
    let lab = Lab::new("vendored-named");
    let (outer, inner) = a_vendored_folder(&lab);
    let ticket = [
        "ticket",
        "new",
        "--title",
        "Probe",
        "--scope",
        "cross-cutting",
        "--goal",
        "g",
        "--done-when",
        "x",
    ];
    for named in [&inner, &outer] {
        let root = named.to_str().unwrap();
        for words in [&["check"][..], &["board"][..]] {
            let mut words = words.to_vec();
            words.extend(["--root", root]);
            lab.soroe(&inner, &words).succeeded();
        }
        let mut words = ticket.to_vec();
        words.extend(["--root", root]);
        let created = lab.soroe(&inner, &words).succeeded();
        assert!(
            created.contains(&format!("{}/docs/tickets/", named.display())),
            "{created}"
        );
    }
    assert_eq!(fs::read_dir(inner.join("docs/tickets")).unwrap().count(), 2);
    assert_eq!(fs::read_dir(outer.join("docs/tickets")).unwrap().count(), 2);
}

#[test]
fn the_claude_code_hook_delivers_nothing_for_a_file_of_a_vendored_folder() {
    let lab = Lab::new("vendored-hook");
    let (outer, inner) = a_vendored_folder(&lab);
    lab.write(
        "outer/docs/scopes/core.md",
        &CORE_SCOPE.replace("src/core/**", "**"),
    );
    let delivered = the_claude_code_hook(&lab, "memory-outer", &outer.join("src/core/a.rs"));
    assert_eq!(delivered.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&delivered.stdout).contains("D-0001"));
    for file in [
        inner.join("src/a.rs"),
        inner.join("src/core/a.rs"),
        inner.join("docs/decisions/D-0001-one-write-path.md"),
    ] {
        let silent = the_claude_code_hook(&lab, "memory-inner", &file);
        assert_eq!(silent.status.code(), Some(0), "{}", file.display());
        assert!(
            silent.stdout.is_empty(),
            "{}: {}",
            file.display(),
            String::from_utf8_lossy(&silent.stdout)
        );
    }
}

#[test]
fn an_empty_path_is_refused_from_every_directory() {
    let lab = Lab::new("empty-path");
    let root = lab.repository("repo");
    for directory in [root.clone(), root.join("src"), root.join("src/core")] {
        let refused = lab.soroe(&directory, &["context", ""]).could_not_run();
        assert_eq!(
            refused,
            "soroe: `` is not a path in the repository: it names no file or directory inside the repository\n",
            "{}",
            directory.display()
        );
    }
}

#[cfg(unix)]
#[test]
fn a_directory_whose_name_is_not_utf8_gives_no_invented_path() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let lab = Lab::new("not-utf8");
    let root = lab.repository("repo");
    let odd = root.join(OsStr::from_bytes(b"\xff"));
    fs::create_dir_all(&odd).unwrap();
    let refused = lab.soroe(&odd, &["context", "x.rs"]).could_not_run();
    assert!(refused.contains("is not UTF-8"), "{refused}");
    assert!(refused.contains("`x.rs`"), "{refused}");
    lab.soroe(&odd, &["check"]).succeeded();
}

#[test]
fn a_named_root_that_is_a_file_or_missing_is_not_called_a_directory_in_the_repository() {
    let lab = Lab::new("named-kinds");
    let root = lab.repository("repo");
    let file = root.join("src/core/lib.rs");
    fs::write(&file, "").unwrap();
    let missing = root.join("missing");
    for (named, why) in [
        (&file, "which is not a directory"),
        (&missing, "which does not exist"),
    ] {
        for words in [
            &["check"][..],
            &["context", "a.rs"][..],
            &["hook", "install", "claude-code"][..],
            &["hook", "install", "git"][..],
        ] {
            let mut words = words.to_vec();
            words.extend(["--root", named.to_str().unwrap()]);
            let refused = lab.soroe(&root, &words).could_not_run();
            assert_eq!(
                refused,
                format!(
                    "soroe: `--root` names {}, {why}. Name the root of a repository with `--root <dir>`\n",
                    named.display()
                ),
                "{words:?}"
            );
        }
    }
    assert!(!root.join(".claude").exists());
}

#[cfg(unix)]
#[test]
fn an_argument_that_is_not_utf8_is_refused_and_a_hook_still_exits_0() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let lab = Lab::new("argument-not-utf8");
    let root = lab.repository("repo");
    let odd = OsStr::from_bytes(b"\xff");
    let refused = lab
        .command(env!("CARGO_BIN_EXE_soroe"), &root)
        .args(["context"])
        .arg(odd)
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("is not UTF-8"));
    let hook = lab
        .command(env!("CARGO_BIN_EXE_soroe"), &root)
        .args(["hook", "git"])
        .arg(odd)
        .output()
        .unwrap();
    assert_eq!(hook.status.code(), Some(0));
    assert!(hook.stdout.is_empty());
}
