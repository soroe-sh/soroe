#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const SYSTEM_DIRECTORIES: &str = "/usr/bin:/bin";

struct Lab {
    root: PathBuf,
}

fn real_git() -> PathBuf {
    let usual = PathBuf::from("/usr/bin/git");
    if usual.is_file() {
        return usual;
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|directory| directory.join("git"))
        .find(|candidate| candidate.is_file())
        .expect("git is needed to run these tests")
}

impl Lab {
    fn new(name: &str) -> Self {
        let root = env::temp_dir().join(format!("soroe-git-hook-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home")).unwrap();
        fs::create_dir_all(root.join("memory")).unwrap();
        fs::write(root.join("empty-config"), "").unwrap();
        for (directory, programs) in [
            ("both", vec!["soroe", "git"]),
            ("soroe-only", vec!["soroe"]),
            ("git-only", vec!["git"]),
        ] {
            let bin = root.join("bin").join(directory);
            fs::create_dir_all(&bin).unwrap();
            for program in programs {
                let target = if program == "soroe" {
                    PathBuf::from(env!("CARGO_BIN_EXE_soroe"))
                } else {
                    real_git()
                };
                symlink(target, bin.join(program)).unwrap();
            }
        }
        let lab = Self { root };
        lab.git_in(&lab.root, &["init", "-q", "-b", "main", "repo"])
            .success();
        lab
    }

    fn repository(&self) -> PathBuf {
        self.root.join("repo")
    }

    fn path_with(&self, directory: &str) -> OsString {
        let mut path = self.root.join("bin").join(directory).into_os_string();
        path.push(":");
        path.push(SYSTEM_DIRECTORIES);
        path
    }

    fn command(&self, program: &Path, directory: &Path, path: OsString) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(directory)
            .env_clear()
            .env("PATH", path)
            .env("HOME", self.root.join("home"))
            .env("GIT_CONFIG_GLOBAL", self.root.join("empty-config"))
            .env("GIT_CONFIG_SYSTEM", self.root.join("empty-config"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Ana")
            .env("GIT_AUTHOR_EMAIL", "ana@example.com")
            .env("GIT_COMMITTER_NAME", "Ana")
            .env("GIT_COMMITTER_EMAIL", "ana@example.com")
            .env("SOROE_SESSION_MEMORY", self.root.join("memory"))
            .env("TMPDIR", self.root.join("home"))
            .stdin(Stdio::null());
        command
    }

    fn git_in(&self, directory: &Path, words: &[&str]) -> Ran {
        self.git_with(directory, words, None, "both")
    }

    fn git_with(&self, directory: &Path, words: &[&str], session: Option<&str>, path: &str) -> Ran {
        let mut command = self.command(&real_git(), directory, self.path_with(path));
        command.args(words);
        if let Some(session) = session {
            command.env("SOROE_SESSION", session);
        }
        Ran(command.output().unwrap())
    }

    fn git(&self, words: &[&str]) -> Ran {
        self.git_in(&self.repository(), words)
    }

    fn commit(&self, message: &str, session: Option<&str>) -> Ran {
        self.commit_in(&self.repository(), message, session)
    }

    fn commit_in(&self, directory: &Path, message: &str, session: Option<&str>) -> Ran {
        let file = directory.join(format!("file-{}", message.len()));
        fs::write(&file, message).unwrap();
        self.git_in(directory, &["add", "-A"]).success();
        self.git_with(directory, &["commit", "-q", "-m", message], session, "both")
    }

    fn soroe(&self, words: &[&str]) -> Ran {
        let mut command = self.command(
            Path::new(env!("CARGO_BIN_EXE_soroe")),
            &self.repository(),
            self.path_with("both"),
        );
        Ran(command.args(words).output().unwrap())
    }

    fn last_message(&self) -> String {
        self.git(&["log", "-1", "--format=%B"]).stdout()
    }

    fn hooks(&self) -> PathBuf {
        self.repository().join(".git/hooks")
    }

    fn write_hook(&self, text: &str, mode: u32) {
        let hook = self.hooks().join("prepare-commit-msg");
        fs::write(&hook, text).unwrap();
        fs::set_permissions(&hook, fs::Permissions::from_mode(mode)).unwrap();
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Ran(Output);

impl Ran {
    fn success(&self) -> &Self {
        assert_eq!(self.0.status.code(), Some(0), "{:?}", self.0);
        self
    }

    fn code(&self) -> Option<i32> {
        self.0.status.code()
    }

    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.0.stdout).into_owned()
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.0.stderr).into_owned()
    }
}

fn trailers_in(message: &str) -> Vec<&str> {
    message
        .lines()
        .filter(|line| line.starts_with("Soroe-Session:"))
        .collect()
}

#[test]
fn a_commit_in_a_session_carries_one_trailer_and_one_without_carries_none() {
    let lab = Lab::new("session");
    let installed = lab.soroe(&["hook", "install", "git"]);
    installed.success();
    assert!(installed.stdout().contains("soroe: wrote the git hook"));
    assert!(
        installed
            .stdout()
            .contains("    soroe_managed_hook=prepare-commit-msg")
    );
    let hook = lab.hooks().join("prepare-commit-msg");
    assert_eq!(
        fs::metadata(&hook).unwrap().permissions().mode() & 0o777,
        0o755
    );

    lab.commit("Without a session", None).success();
    assert_eq!(lab.last_message(), "Without a session\n\n");

    lab.commit("Fix the parser", Some("claude-code:s1"))
        .success();
    assert_eq!(
        lab.last_message(),
        "Fix the parser\n\nSoroe-Session: claude-code:s1\n\n"
    );

    lab.git_with(
        &lab.repository(),
        &["commit", "-q", "--amend", "--no-edit"],
        Some("claude-code:s1"),
        "both",
    )
    .success();
    assert_eq!(
        trailers_in(&lab.last_message()),
        ["Soroe-Session: claude-code:s1"]
    );

    lab.git_with(
        &lab.repository(),
        &["commit", "-q", "--amend", "--no-verify", "--no-edit"],
        Some("claude-code:s2"),
        "both",
    )
    .success();
    assert_eq!(
        trailers_in(&lab.last_message()),
        [
            "Soroe-Session: claude-code:s1",
            "Soroe-Session: claude-code:s2"
        ]
    );
}

#[test]
fn existing_trailers_stay_and_the_new_one_joins_them() {
    let lab = Lab::new("trailers");
    lab.soroe(&["hook", "install", "git"]).success();
    lab.commit(
        "Add a page\n\nBody.\n\nCo-Authored-By: Claude <noreply@example.com>",
        Some("claude-code:s1"),
    )
    .success();
    assert_eq!(
        lab.last_message(),
        "Add a page\n\nBody.\n\nCo-Authored-By: Claude <noreply@example.com>\nSoroe-Session: claude-code:s1\n\n"
    );
}

#[test]
fn an_empty_message_is_still_refused_by_git() {
    let lab = Lab::new("empty");
    lab.soroe(&["hook", "install", "git"]).success();
    lab.commit("First", None).success();
    fs::write(lab.repository().join("more"), "more").unwrap();
    lab.git(&["add", "-A"]).success();
    let refused = lab.git_with(
        &lab.repository(),
        &["commit", "-q", "-m", ""],
        Some("claude-code:s1"),
        "both",
    );
    assert_eq!(refused.code(), Some(1), "{}", refused.stderr());
    assert!(refused.stderr().contains("empty commit message"));
    assert_eq!(lab.last_message(), "First\n\n");
}

#[test]
fn an_existing_hook_still_runs_first_and_still_blocks() {
    let lab = Lab::new("existing");
    let log = lab.root.join("log");
    lab.write_hook(
        &format!(
            "#!/bin/sh\necho \"$@\" >> {}\nif grep -q block \"$1\"; then exit 3; fi\nexit 0\n",
            log.display()
        ),
        0o750,
    );
    let installed = lab.soroe(&["hook", "install", "git"]);
    installed.success();
    assert!(
        installed
            .stdout()
            .contains("prepare-commit-msg.before-soroe")
    );
    let set_aside = lab.hooks().join("prepare-commit-msg.before-soroe");
    assert_eq!(
        fs::metadata(&set_aside).unwrap().permissions().mode() & 0o777,
        0o750
    );

    lab.commit("Keep going", Some("claude-code:s1")).success();
    assert_eq!(
        lab.last_message(),
        "Keep going\n\nSoroe-Session: claude-code:s1\n\n"
    );
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        ".git/COMMIT_EDITMSG message\n"
    );

    let blocked = lab.commit("Please block this", Some("claude-code:s1"));
    assert_eq!(blocked.code(), Some(1), "{}", blocked.stderr());
    assert_eq!(lab.git(&["rev-list", "--count", "HEAD"]).stdout(), "1\n");

    let again = lab.soroe(&["hook", "install", "git"]);
    again.success();
    assert!(again.stdout().contains("Nothing was written"));

    let removed = lab.soroe(&["hook", "uninstall", "git"]);
    removed.success();
    assert!(removed.stdout().contains("moved"));
    assert!(!set_aside.exists());
    let restored = fs::read_to_string(lab.hooks().join("prepare-commit-msg")).unwrap();
    assert!(restored.contains("exit 3"));
}

#[test]
fn a_name_that_is_taken_is_refused_and_nothing_is_written() {
    let lab = Lab::new("taken");
    lab.write_hook("#!/bin/sh\nexit 0\n", 0o755);
    fs::write(lab.hooks().join("prepare-commit-msg.before-soroe"), "mine").unwrap();
    let refused = lab.soroe(&["hook", "install", "git"]);
    assert_eq!(refused.code(), Some(2));
    assert!(
        refused.stderr().contains("Nothing was written"),
        "{}",
        refused.stderr()
    );
    assert!(refused.stderr().contains("merge it into"));
    assert_eq!(
        fs::read_to_string(lab.hooks().join("prepare-commit-msg")).unwrap(),
        "#!/bin/sh\nexit 0\n"
    );
    assert_eq!(
        fs::read_to_string(lab.hooks().join("prepare-commit-msg.before-soroe")).unwrap(),
        "mine"
    );
}

#[test]
fn an_earlier_soroe_hook_is_replaced_in_place_and_installing_twice_changes_nothing() {
    let lab = Lab::new("twice");
    lab.write_hook(
        "#!/bin/sh\nsoroe_managed_hook=prepare-commit-msg\nexit 0\n",
        0o755,
    );
    let replaced = lab.soroe(&["hook", "install", "git"]);
    replaced.success();
    assert!(replaced.stdout().contains("earlier version of soroe"));
    assert!(!lab.hooks().join("prepare-commit-msg.before-soroe").exists());
    let first = fs::read(lab.hooks().join("prepare-commit-msg")).unwrap();
    let again = lab.soroe(&["hook", "install", "git"]);
    again.success();
    assert!(
        again
            .stdout()
            .contains("already holds the git hook of soroe. Nothing was written.")
    );
    assert_eq!(
        fs::read(lab.hooks().join("prepare-commit-msg")).unwrap(),
        first
    );
    let mut names: Vec<String> = fs::read_dir(lab.hooks())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| !name.ends_with(".sample"))
        .collect();
    names.sort();
    assert_eq!(names, ["prepare-commit-msg"]);
}

#[test]
fn a_hooks_path_inside_the_working_tree_gets_the_hook_and_is_named() {
    let lab = Lab::new("hooks-path");
    lab.git(&["config", "core.hooksPath", ".githooks"])
        .success();
    let installed = lab.soroe(&["hook", "install", "git"]);
    installed.success();
    assert!(
        installed
            .stdout()
            .contains("is inside the working tree, as `core.hooksPath` sets it"),
        "{}",
        installed.stdout()
    );
    assert!(
        lab.repository()
            .join(".githooks/prepare-commit-msg")
            .is_file()
    );
    assert!(!lab.hooks().join("prepare-commit-msg").exists());
    fs::create_dir_all(lab.repository().join("sub")).unwrap();
    lab.commit_in(
        &lab.repository().join("sub"),
        "From a subdirectory",
        Some("claude-code:s1"),
    )
    .success();
    assert_eq!(
        trailers_in(&lab.last_message()),
        ["Soroe-Session: claude-code:s1"]
    );
}

#[test]
fn a_linked_worktree_shares_the_hook_of_its_repository() {
    let lab = Lab::new("worktree");
    lab.commit("First", None).success();
    let worktree = lab.root.join("worktree");
    lab.git(&["worktree", "add", "-q", worktree.to_str().unwrap()])
        .success();
    let mut install = lab.command(
        Path::new(env!("CARGO_BIN_EXE_soroe")),
        &worktree,
        lab.path_with("both"),
    );
    let installed = Ran(install.args(["hook", "install", "git"]).output().unwrap());
    installed.success();
    assert!(lab.hooks().join("prepare-commit-msg").is_file());
    assert!(!installed.stdout().contains("inside the working tree"));
    lab.commit_in(&worktree, "In the worktree", Some("claude-code:s1"))
        .success();
    let message = lab
        .git_in(&worktree, &["log", "-1", "--format=%B"])
        .stdout();
    assert_eq!(trailers_in(&message), ["Soroe-Session: claude-code:s1"]);
}

#[test]
fn a_commit_goes_ahead_without_soroe_or_without_git_on_the_path_of_soroe() {
    let lab = Lab::new("absent");
    lab.soroe(&["hook", "install", "git"]).success();
    fs::write(lab.repository().join("a"), "a").unwrap();
    lab.git(&["add", "-A"]).success();
    lab.git_with(
        &lab.repository(),
        &["commit", "-q", "-m", "No soroe"],
        Some("claude-code:s1"),
        "git-only",
    )
    .success();
    assert_eq!(lab.last_message(), "No soroe\n\n");

    let message = lab.root.join("message");
    fs::write(&message, "Direct call\n").unwrap();
    let mut command = lab.command(Path::new(env!("CARGO_BIN_EXE_soroe")), &lab.repository(), {
        let mut path = lab.root.join("bin/soroe-only").into_os_string();
        path.push(":/nonexistent");
        path
    });
    let ran = Ran(command
        .args([
            "hook",
            "git",
            "prepare-commit-msg",
            message.to_str().unwrap(),
            "message",
        ])
        .env("SOROE_SESSION", "claude-code:s1")
        .output()
        .unwrap());
    ran.success();
    assert!(
        ran.stderr().contains("git is not on the PATH"),
        "{}",
        ran.stderr()
    );
    assert_eq!(fs::read_to_string(&message).unwrap(), "Direct call\n");
}

#[test]
fn git_puts_its_own_directory_first_on_the_path_of_a_hook() {
    let lab = Lab::new("exec-path");
    let seen = lab.root.join("seen");
    lab.write_hook(
        &format!("#!/bin/sh\necho \"$PATH\" > {}\n", seen.display()),
        0o755,
    );
    fs::write(lab.repository().join("a"), "a").unwrap();
    lab.git(&["add", "-A"]).success();
    let mut command = lab.command(
        &real_git(),
        &lab.repository(),
        OsString::from("/nonexistent"),
    );
    Ran(command
        .args(["commit", "-q", "-m", "Seen"])
        .output()
        .unwrap())
    .success();
    let exec_path = lab.git(&["--exec-path"]).stdout();
    assert_eq!(
        fs::read_to_string(&seen).unwrap(),
        format!("{}:/nonexistent\n", exec_path.trim_end())
    );
}

#[test]
fn a_hostile_session_adds_nothing_to_the_message() {
    let lab = Lab::new("hostile");
    lab.soroe(&["hook", "install", "git"]).success();
    let long = format!("claude-code:{}", "a".repeat(100_000));
    for (index, hostile) in [
        "claude-code:abc\nSigned-off-by: Mallory <mallory@example.com>",
        "claude-code:abc\n\nInjected paragraph",
        "claude-code:abc Signed-off-by: Mallory",
        "claude-code:séance",
        "Signed-off-by: Mallory",
        "",
        long.as_str(),
    ]
    .iter()
    .enumerate()
    {
        let message = format!("Commit {index}");
        let ran = lab.commit(&message, Some(hostile));
        ran.success();
        assert_eq!(lab.last_message(), format!("{message}\n\n"), "{hostile:?}");
    }
}

#[test]
fn the_hook_command_never_fails() {
    let lab = Lab::new("never-fails");
    for words in [
        vec!["hook", "git"],
        vec!["hook", "git", "commit-msg", "x"],
        vec!["hook", "git", "prepare-commit-msg"],
        vec![
            "hook",
            "git",
            "prepare-commit-msg",
            "/nonexistent/message",
            "message",
        ],
    ] {
        let mut command = lab.command(
            Path::new(env!("CARGO_BIN_EXE_soroe")),
            &lab.repository(),
            lab.path_with("both"),
        );
        let ran = Ran(command
            .args(&words)
            .env("SOROE_SESSION", "claude-code:s1")
            .output()
            .unwrap());
        assert_eq!(ran.code(), Some(0), "{words:?}");
        assert!(ran.stderr().starts_with("soroe hook git: "), "{words:?}");
    }
}

#[test]
fn an_install_that_cannot_run_says_why_and_exits_with_2() {
    let lab = Lab::new("cannot");
    let outside = lab.root.join("home");
    let mut command = lab.command(
        Path::new(env!("CARGO_BIN_EXE_soroe")),
        &outside,
        lab.path_with("both"),
    );
    let ran = Ran(command
        .args(["hook", "install", "git"])
        .env("GIT_CEILING_DIRECTORIES", &lab.root)
        .output()
        .unwrap());
    assert_eq!(ran.code(), Some(2));
    assert!(
        ran.stderr()
            .contains("cannot find where git keeps the hooks"),
        "{}",
        ran.stderr()
    );

    lab.git(&["config", "core.hooksPath", "a-file"]).success();
    fs::write(lab.repository().join("a-file"), "not a directory").unwrap();
    let blocked = lab.soroe(&["hook", "install", "git"]);
    assert_eq!(blocked.code(), Some(2));
    assert!(
        blocked.stderr().contains("cannot look at"),
        "{}",
        blocked.stderr()
    );

    let missing = lab.soroe(&["hook", "install", "git", "--root", "/nonexistent/soroe"]);
    assert_eq!(missing.code(), Some(2));
}

#[test]
fn a_session_started_in_claude_code_reaches_the_commit_through_the_environment_file() {
    let lab = Lab::new("end-to-end");
    lab.soroe(&["hook", "install", "git"]).success();
    let environment_file = lab.root.join("claude-env.sh");
    let mut hook = lab.command(
        Path::new(env!("CARGO_BIN_EXE_soroe")),
        &lab.repository(),
        lab.path_with("both"),
    );
    let mut child = hook
        .args(["hook", "claude-code"])
        .env("CLAUDE_ENV_FILE", &environment_file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"{"session_id":"abc-123","transcript_path":"/x.jsonl","cwd":"/","hook_event_name":"SessionStart","source":"startup"}"#,
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(output.stdout, b"");
    assert_eq!(
        fs::read_to_string(&environment_file).unwrap(),
        "export SOROE_SESSION=claude-code:abc-123\n"
    );

    fs::write(lab.repository().join("page"), "page").unwrap();
    lab.git(&["add", "-A"]).success();
    let mut shell = lab.command(
        Path::new("/bin/sh"),
        &lab.repository(),
        lab.path_with("both"),
    );
    let ran = Ran(shell
        .args([
            "-c",
            ". \"$1\"; git commit -q -m 'Add a page'",
            "sh",
            environment_file.to_str().unwrap(),
        ])
        .output()
        .unwrap());
    ran.success();
    assert_eq!(
        lab.git(&[
            "log",
            "-1",
            "--format=%(trailers:key=Soroe-Session,valueonly)"
        ])
        .stdout(),
        "claude-code:abc-123\n\n"
    );
}
