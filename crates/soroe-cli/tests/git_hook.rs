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
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "maintenance.auto")
            .env("GIT_CONFIG_VALUE_0", "false")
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

    fn hook_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.hooks())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| !name.ends_with(".sample"))
            .collect();
        names.sort();
        names
    }

    fn mark(&self, message: &str, session: &str) -> (String, String) {
        let file = self.root.join("message");
        fs::write(&file, message).unwrap();
        let mut command = self.command(
            Path::new(env!("CARGO_BIN_EXE_soroe")),
            &self.repository(),
            self.path_with("both"),
        );
        let ran = Ran(command
            .args([
                "hook",
                "git",
                "prepare-commit-msg",
                file.to_str().unwrap(),
                "message",
            ])
            .env("SOROE_SESSION", session)
            .output()
            .unwrap());
        ran.success();
        (fs::read_to_string(&file).unwrap(), ran.stderr())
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
fn installing_twice_changes_nothing_and_leaves_nothing_else() {
    let lab = Lab::new("twice");
    lab.soroe(&["hook", "install", "git"]).success();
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
    assert_eq!(lab.hook_names(), ["prepare-commit-msg"]);
}

#[test]
fn a_soroe_hook_that_someone_edited_is_left_alone_by_install_and_uninstall() {
    let lab = Lab::new("edited");
    lab.soroe(&["hook", "install", "git"]).success();
    let hook = lab.hooks().join("prepare-commit-msg");
    let mut edited = fs::read_to_string(&hook).unwrap();
    edited.push_str("echo mine\n");
    fs::write(&hook, &edited).unwrap();
    for words in [["hook", "install", "git"], ["hook", "uninstall", "git"]] {
        let refused = lab.soroe(&words);
        assert_eq!(refused.code(), Some(2), "{words:?} {}", refused.stderr());
        assert!(
            refused.stderr().contains("someone edited it"),
            "{}",
            refused.stderr()
        );
        assert!(refused.stderr().contains("Nothing was changed"));
        assert_eq!(fs::read_to_string(&hook).unwrap(), edited);
    }
    lab.write_hook("#!/bin/sh\nexit 0\n", 0o755);
    lab.soroe(&["hook", "install", "git"]).success();
    let mut edited = fs::read_to_string(&hook).unwrap();
    edited.push_str("echo mine\n");
    fs::write(&hook, &edited).unwrap();
    for words in [["hook", "install", "git"], ["hook", "uninstall", "git"]] {
        assert_eq!(lab.soroe(&words).code(), Some(2), "{words:?}");
    }
    assert_eq!(fs::read_to_string(&hook).unwrap(), edited);
    assert_eq!(
        fs::read_to_string(lab.hooks().join("prepare-commit-msg.before-soroe")).unwrap(),
        "#!/bin/sh\nexit 0\n"
    );
}

#[test]
fn an_existing_hook_is_kept_under_a_second_name_so_there_is_always_a_hook() {
    use std::os::unix::fs::MetadataExt;

    let lab = Lab::new("second-name");
    lab.write_hook("#!/bin/sh\nexit 0\n", 0o700);
    let before = fs::metadata(lab.hooks().join("prepare-commit-msg")).unwrap();
    lab.soroe(&["hook", "install", "git"]).success();
    let kept = fs::metadata(lab.hooks().join("prepare-commit-msg.before-soroe")).unwrap();
    assert_eq!((kept.dev(), kept.ino()), (before.dev(), before.ino()));
    assert_eq!(kept.nlink(), 1);
    assert_eq!(kept.permissions().mode() & 0o777, 0o700);
    assert_eq!(
        lab.hook_names(),
        ["prepare-commit-msg", "prepare-commit-msg.before-soroe"]
    );
}

#[test]
fn an_install_that_stopped_half_way_is_finished_by_install_and_undone_by_uninstall() {
    let lab = Lab::new("interrupted");
    let hook = lab.hooks().join("prepare-commit-msg");
    let set_aside = lab.hooks().join("prepare-commit-msg.before-soroe");
    let theirs = "#!/bin/sh\nexit 0\n";

    lab.write_hook(theirs, 0o755);
    fs::rename(&hook, &set_aside).unwrap();
    let finished = lab.soroe(&["hook", "install", "git"]);
    finished.success();
    assert!(
        finished.stdout().contains("stopped half-way"),
        "{}",
        finished.stdout()
    );
    assert_eq!(
        fs::read_to_string(&hook).unwrap(),
        lab.soroe(&["hook", "install", "git"])
            .stdout()
            .lines()
            .filter_map(|line| line.strip_prefix("    "))
            .map(|line| format!("{line}\n"))
            .collect::<String>()
    );
    assert_eq!(fs::read_to_string(&set_aside).unwrap(), theirs);
    fs::remove_file(&hook).unwrap();
    let undone = lab.soroe(&["hook", "uninstall", "git"]);
    undone.success();
    assert!(undone.stdout().contains("stopped half-way"));
    assert_eq!(fs::read_to_string(&hook).unwrap(), theirs);
    assert!(!set_aside.exists());

    fs::hard_link(&hook, &set_aside).unwrap();
    lab.soroe(&["hook", "install", "git"]).success();
    assert!(
        fs::read_to_string(&hook)
            .unwrap()
            .contains("soroe_managed_hook")
    );
    assert_eq!(fs::read_to_string(&set_aside).unwrap(), theirs);
    lab.soroe(&["hook", "uninstall", "git"]).success();
    assert_eq!(fs::read_to_string(&hook).unwrap(), theirs);
    assert!(!set_aside.exists());

    fs::hard_link(&hook, &set_aside).unwrap();
    let forgotten = lab.soroe(&["hook", "uninstall", "git"]);
    forgotten.success();
    assert!(forgotten.stdout().contains("second name"));
    assert_eq!(fs::read_to_string(&hook).unwrap(), theirs);
    assert!(!set_aside.exists());
    assert_eq!(lab.hook_names(), ["prepare-commit-msg"]);
}

#[test]
fn a_hook_that_is_a_symbolic_link_stays_a_link_and_still_runs() {
    let lab = Lab::new("link");
    let log = lab.root.join("log");
    fs::create_dir_all(lab.repository().join("tools")).unwrap();
    let target = lab.repository().join("tools/prepare-commit-msg");
    fs::write(
        &target,
        format!("#!/bin/sh\necho ran >> {}\n", log.display()),
    )
    .unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    symlink(
        "../../tools/prepare-commit-msg",
        lab.hooks().join("prepare-commit-msg"),
    )
    .unwrap();
    lab.soroe(&["hook", "install", "git"]).success();
    let set_aside = lab.hooks().join("prepare-commit-msg.before-soroe");
    assert!(
        fs::symlink_metadata(&set_aside)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        fs::read_link(&set_aside).unwrap(),
        PathBuf::from("../../tools/prepare-commit-msg")
    );
    lab.commit("Through the link", Some("claude-code:s1"))
        .success();
    assert_eq!(fs::read_to_string(&log).unwrap(), "ran\n");
    assert_eq!(
        trailers_in(&lab.last_message()),
        ["Soroe-Session: claude-code:s1"]
    );
    lab.soroe(&["hook", "uninstall", "git"]).success();
    assert_eq!(
        fs::read_link(lab.hooks().join("prepare-commit-msg")).unwrap(),
        PathBuf::from("../../tools/prepare-commit-msg")
    );
    assert!(fs::symlink_metadata(&set_aside).is_err());
}

#[test]
fn install_and_uninstall_ask_git_about_the_root_and_not_about_git_dir() {
    let lab = Lab::new("git-dir");
    lab.git_in(&lab.root, &["init", "-q", "-b", "main", "other"])
        .success();
    let other = lab.root.join("other/.git");
    let mut command = lab.command(
        Path::new(env!("CARGO_BIN_EXE_soroe")),
        &lab.root,
        lab.path_with("both"),
    );
    let ran = Ran(command
        .args(["hook", "install", "git", "--root", "repo"])
        .env("GIT_DIR", &other)
        .env("GIT_WORK_TREE", lab.root.join("other"))
        .env("GIT_INDEX_FILE", other.join("index"))
        .env("GIT_COMMON_DIR", &other)
        .output()
        .unwrap());
    ran.success();
    assert!(lab.hooks().join("prepare-commit-msg").is_file());
    assert!(!other.join("hooks/prepare-commit-msg").exists());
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
        for shown in ["Mallory", "\\n", "\u{e9}", "Injected"] {
            assert!(
                !ran.stderr().contains(shown),
                "{hostile:?}: {}",
                ran.stderr()
            );
        }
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
        ran.stderr().contains("is in no git repository"),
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

#[test]
fn a_line_of_three_dashes_does_not_hide_the_trailer_from_git() {
    let lab = Lab::new("divider");
    lab.soroe(&["hook", "install", "git"]).success();
    let message = lab.root.join("divided");
    fs::write(&message, "Add parser\n\nbody\n\n---\n\nmore text\n").unwrap();
    lab.git_with(
        &lab.repository(),
        &[
            "commit",
            "-q",
            "--allow-empty",
            "-F",
            message.to_str().unwrap(),
        ],
        Some("claude-code:s1"),
        "both",
    )
    .success();
    assert_eq!(
        lab.last_message(),
        "Add parser\n\nbody\n\n---\n\nmore text\n\nSoroe-Session: claude-code:s1\n\n"
    );
    assert_eq!(
        lab.git(&[
            "log",
            "-1",
            "--format=%(trailers:key=Soroe-Session,valueonly)"
        ])
        .stdout(),
        "claude-code:s1\n\n"
    );
}

#[test]
fn a_configuration_that_makes_git_change_more_than_the_trailer_leaves_the_message() {
    let lab = Lab::new("configured");
    for (key, value) in [
        ("trailer.foo.command", "echo injected"),
        ("trailer.soroe-session.key", "Other-Key"),
        ("trailer.soroe-session.command", "echo replaced"),
    ] {
        lab.git(&["config", key, value]).success();
        let (message, said) = lab.mark("Fix the parser\n", "claude-code:s1");
        assert_eq!(message, "Fix the parser\n", "{key}");
        assert!(said.contains("no trailer was added"), "{key}: {said}");
        lab.git(&["config", "--unset", key]).success();
    }
    let (_, said) = {
        lab.git(&["config", "trailer.foo.command", "echo injected"])
            .success();
        lab.mark("Fix the parser\n", "claude-code:s1")
    };
    assert!(said.contains("changed more than that line"), "{said}");
}

#[test]
fn git_places_the_trailer_and_soroe_accepts_only_that_line() {
    let lab = Lab::new("placed");
    for (given, written) in [
        (
            "Fix\n\n# Please enter the commit message\n# Lines starting with '#' will be ignored\n",
            "Fix\n\nSoroe-Session: claude-code:s1\n\n# Please enter the commit message\n# Lines starting with '#' will be ignored\n",
        ),
        (
            "Fix\n\nbody\n# ------------------------ >8 ------------------------\n# Do not modify or remove the line above.\ndiff --git a/x b/x\n",
            "Fix\n\nbody\n\nSoroe-Session: claude-code:s1\n# ------------------------ >8 ------------------------\n# Do not modify or remove the line above.\ndiff --git a/x b/x\n",
        ),
        (
            "Fix\r\n\r\nbody\r\n",
            "Fix\r\n\r\nbody\r\n\nSoroe-Session: claude-code:s1\n",
        ),
        ("Fix", "Fix\n\nSoroe-Session: claude-code:s1\n"),
        (
            "Fix\n\nCo-Authored-By: A <a@example.com>\n",
            "Fix\n\nCo-Authored-By: A <a@example.com>\nSoroe-Session: claude-code:s1\n",
        ),
        (
            "Fix\n\nSoroe-Session: claude-code:s1\n",
            "Fix\n\nSoroe-Session: claude-code:s1\n",
        ),
        ("Fix\n\nB:c\n", "Fix\n\nB:c\n"),
    ] {
        let (message, said) = lab.mark(given, "claude-code:s1");
        assert_eq!(message, written, "{given:?}: {said}");
    }
}

#[test]
fn a_message_that_starts_with_a_comment_character_gets_the_trailer_and_an_empty_one_does_not() {
    let lab = Lab::new("comment-character");
    lab.soroe(&["hook", "install", "git"]).success();
    lab.commit("#42 fix the parser", Some("claude-code:s1"))
        .success();
    assert_eq!(
        lab.last_message(),
        "#42 fix the parser\n\nSoroe-Session: claude-code:s1\n\n"
    );
    let refused = lab.git_with(
        &lab.repository(),
        &["commit", "-q", "--allow-empty", "-m", ""],
        Some("claude-code:s1"),
        "both",
    );
    assert_eq!(refused.code(), Some(1), "{}", refused.stderr());
    assert!(refused.stderr().contains("empty commit message"));
    assert!(
        refused
            .stderr()
            .contains("no trailer was added to an empty message")
    );
}

#[test]
fn a_process_that_git_leaves_behind_holding_its_output_does_not_hold_the_commit() {
    let lab = Lab::new("left-behind");
    let fake = lab.root.join("bin/fake");
    fs::create_dir_all(&fake).unwrap();
    let pids = lab.root.join("pids");
    fs::write(
        fake.join("git"),
        format!(
            "#!/bin/sh\nsleep 30 &\necho $! >> {}\nexit 0\n",
            pids.display()
        ),
    )
    .unwrap();
    fs::set_permissions(fake.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    symlink(env!("CARGO_BIN_EXE_soroe"), fake.join("soroe")).unwrap();
    let message = lab.root.join("message");
    fs::write(&message, "Fix\n").unwrap();
    let mut path = fake.into_os_string();
    path.push(":");
    path.push(SYSTEM_DIRECTORIES);
    let mut command = lab.command(
        Path::new(env!("CARGO_BIN_EXE_soroe")),
        &lab.repository(),
        path,
    );
    let started = std::time::Instant::now();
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
    let took = started.elapsed();
    for pid in fs::read_to_string(&pids).unwrap_or_default().lines() {
        let _ = Command::new("kill").arg(pid).status();
    }
    ran.success();
    assert!(
        took < std::time::Duration::from_secs(8),
        "{took:?} {}",
        ran.stderr()
    );
    assert!(
        ran.stderr().contains("still held its output"),
        "{}",
        ran.stderr()
    );
    assert_eq!(fs::read_to_string(&message).unwrap(), "Fix\n");
}

#[test]
fn the_git_hook_does_its_job_and_exits_with_0_whatever_word_follows_it() {
    let lab = Lab::new("words");
    let file = lab.root.join("message");
    let call = |words: &[&str]| {
        fs::write(&file, "Fix the parser\n").unwrap();
        let mut command = lab.command(
            Path::new(env!("CARGO_BIN_EXE_soroe")),
            &lab.repository(),
            lab.path_with("both"),
        );
        let ran = Ran(command
            .args(["hook", "git"])
            .args(words)
            .env("SOROE_SESSION", "claude-code:s1")
            .output()
            .unwrap());
        (ran, fs::read_to_string(&file).unwrap())
    };
    let name = file.to_str().unwrap();
    let marked = "Fix the parser\n\nSoroe-Session: claude-code:s1\n";

    let (plain, text) = call(&["prepare-commit-msg", name, "message"]);
    plain.success();
    assert_eq!(text, marked);

    for word in ["--help", "-h", "help", "--version", "-x"] {
        let (ran, text) = call(&["prepare-commit-msg", name, "message", "extra", word]);
        ran.success();
        assert_eq!(text, marked, "{word}");
        assert!(stdout_is_empty(&ran), "{word}");
        assert!(
            ran.stderr()
                .contains(&format!("soroe hook git: ignored the argument `{word}`")),
            "{word}: {}",
            ran.stderr()
        );
    }

    for words in [
        vec!["--help", "prepare-commit-msg", name, "message"],
        vec!["-h", "prepare-commit-msg", name, "message"],
        vec!["--", "prepare-commit-msg", name, "message"],
    ] {
        let (ran, text) = call(&words);
        ran.success();
        assert_eq!(text, "Fix the parser\n", "{words:?}");
        assert!(stdout_is_empty(&ran), "{words:?}");
        assert!(
            ran.stderr().contains(&format!(
                "soroe hook git: soroe does nothing on the git hook `{}`, only on `prepare-commit-msg`",
                words[0]
            )),
            "{words:?}: {}",
            ran.stderr()
        );
    }
}

fn stdout_is_empty(ran: &Ran) -> bool {
    ran.0.stdout.is_empty()
}
