#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use soroe_core::domain::{GIT_HOOK_WITHOUT_SOROE, SOROE_INSTALL, UNTIL_A_RELEASE};
use soroe_hooks::claude_code::CLAUDE_CODE_HOOK_WITHOUT_SOROE;

const SYSTEM_DIRECTORIES: &str = "/usr/bin:/bin";
const GITHUB_HTTPS: &str = "https://github.com/acme/shop.git";
const GITHUB_SSH: &str = "git@github.com:acme/shop.git";
const GITLAB: &str = "https://gitlab.com/acme/shop.git";
const WORKFLOW: &str = ".github/workflows/soroe.yml";
const TEMPLATE: &str = ".github/pull_request_template.md";
const SETTINGS: &str = ".claude/settings.json";
const HOOK: &str = ".git/hooks/prepare-commit-msg";
const FOREIGN_HOOK: &str = "#!/bin/sh\nexit 0\n";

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

fn this_repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

struct Lab {
    root: PathBuf,
}

impl Lab {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("soroe-init-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home")).unwrap();
        fs::write(root.join("empty-config"), "").unwrap();
        for (directory, programs) in [("both", vec!["soroe", "git"]), ("git-only", vec!["git"])] {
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
        Self {
            root: root.canonicalize().unwrap(),
        }
    }

    fn repository(&self, name: &str, origin: Option<&str>) -> PathBuf {
        let repository = self.root.join(name);
        self.git(&self.root, &["init", "-q", "-b", "main", name])
            .success();
        if let Some(origin) = origin {
            self.git(&repository, &["remote", "add", "origin", origin])
                .success();
        }
        repository
    }

    fn command(&self, program: &Path, directory: &Path, bin: &str) -> Command {
        let mut path: OsString = self.root.join("bin").join(bin).into_os_string();
        path.push(":");
        path.push(SYSTEM_DIRECTORIES);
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
            .env("SOROE_SESSION_MEMORY", self.root.join("home"))
            .env("TMPDIR", self.root.join("home"))
            .env("GIT_CEILING_DIRECTORIES", &self.root)
            .stdin(Stdio::null());
        command
    }

    fn git(&self, directory: &Path, words: &[&str]) -> Ran {
        Ran(self
            .command(&real_git(), directory, "both")
            .args(words)
            .output()
            .unwrap())
    }

    fn soroe(&self, directory: &Path, words: &[&str]) -> Ran {
        self.soroe_with(directory, words, "both")
    }

    fn soroe_with(&self, directory: &Path, words: &[&str], bin: &str) -> Ran {
        Ran(self
            .command(Path::new(env!("CARGO_BIN_EXE_soroe")), directory, bin)
            .args(words)
            .output()
            .unwrap())
    }

    fn shell(&self, directory: &Path, line: &str, variables: &[(&str, &str)]) -> Ran {
        let mut command = self.command(Path::new("/bin/sh"), directory, "both");
        command.args(["-c", line]);
        for (name, value) in variables {
            command.env(name, value);
        }
        Ran(command.output().unwrap())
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
        assert_eq!(
            self.0.status.code(),
            Some(0),
            "{}{}",
            self.stdout(),
            self.stderr()
        );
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

#[derive(Debug, Clone, PartialEq, Eq)]
enum Entry {
    Folder,
    File(Vec<u8>, u32),
    Link(PathBuf),
}

type Snapshot = BTreeMap<String, Entry>;

fn snapshot(root: &Path) -> Snapshot {
    let mut entries = BTreeMap::new();
    collect(root, root, &mut entries);
    entries
}

fn collect(root: &Path, directory: &Path, entries: &mut Snapshot) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let relative = path.strip_prefix(root).unwrap().display().to_string();
        let inside_git = relative == ".git" || relative.starts_with(".git/");
        let kept_from_git = relative == ".git" || relative.starts_with(".git/hooks");
        if inside_git && !kept_from_git {
            continue;
        }
        let metadata = fs::symlink_metadata(&path).unwrap();
        if metadata.file_type().is_symlink() {
            entries.insert(relative, Entry::Link(fs::read_link(&path).unwrap()));
        } else if metadata.is_dir() {
            entries.insert(relative, Entry::Folder);
            collect(root, &path, entries);
        } else {
            let mode = metadata.permissions().mode();
            entries.insert(relative, Entry::File(fs::read(&path).unwrap(), mode));
        }
    }
}

fn written_lines(output: &str) -> Vec<String> {
    lines_starting(output, "  written")
}

fn lines_starting(output: &str, start: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.strip_prefix(start))
        .map(|rest| {
            rest.trim_start()
                .split(':')
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

fn line_of(output: &str, path: &str) -> String {
    output
        .lines()
        .find(|line| {
            line.split_whitespace()
                .any(|word| word == path || word == format!("{path}:"))
        })
        .unwrap_or_else(|| panic!("no line names {path} in:\n{output}"))
        .to_string()
}

#[test]
fn an_empty_repository_set_up_with_an_owner_works_with_every_command_and_so_does_a_clone() {
    let lab = Lab::new("empty");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
    ran.success();
    assert_eq!(
        written_lines(&ran.stdout()),
        [
            "docs/decisions/",
            "docs/scopes/",
            "docs/gates/",
            "docs/tickets/",
            "docs/scopes/cross-cutting.md",
            "AGENTS.md",
            TEMPLATE,
            WORKFLOW,
            HOOK,
        ]
    );
    assert!(ran.stdout().contains("Wrote 9 items."), "{}", ran.stdout());
    assert!(
        ran.stdout()
            .contains("every teammate runs `soroe init` or `soroe hook install git` once")
    );
    assert!(
        !ran.stdout().contains("is not on the PATH"),
        "{}",
        ran.stdout()
    );
    assert_eq!(
        fs::read_to_string(repository.join("docs/scopes/cross-cutting.md")).unwrap(),
        "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n\n# Cross-cutting\n\nWhat holds for the whole repository. Knowledge with no narrower scope lands here, and a narrower scope can inherit from this one.\n"
    );
    let hook = fs::metadata(repository.join(HOOK)).unwrap();
    assert_ne!(hook.permissions().mode() & 0o111, 0);

    assert!(
        lab.soroe(&repository, &["check"])
            .success()
            .stdout()
            .contains("1 scope")
    );
    lab.soroe(&repository, &["board"]).success();
    let context = lab.soroe(&repository, &["context", "src/main.rs"]);
    assert!(
        context.success().stdout().contains("cross-cutting"),
        "{}",
        context.stdout()
    );
    lab.soroe(
        &repository,
        &[
            "ticket",
            "new",
            "--title",
            "Ship the cart",
            "--scope",
            "cross-cutting",
            "--goal",
            "Let people buy.",
            "--done-when",
            "A cart exists.",
        ],
    )
    .success();
    lab.soroe(&repository, &["check"]).success();

    lab.git(&repository, &["add", "-A"]).success();
    lab.git(&repository, &["commit", "-q", "-m", "Set up soroe"])
        .success();
    lab.git(&lab.root, &["clone", "-q", "repo", "clone"])
        .success();
    let clone = lab.root.join("clone");
    assert!(!clone.join("docs/decisions").exists());
    assert!(!clone.join("docs/gates").exists());
    let checked = lab.soroe(&clone, &["check"]);
    assert!(
        checked.success().stdout().contains("1 ticket"),
        "{}",
        checked.stdout()
    );
    lab.soroe(&clone, &["board"]).success();
    lab.soroe(&clone, &["context", "README.md"]).success();
    let in_the_clone = lab.soroe(&clone, &["init"]);
    in_the_clone.success();
    assert_eq!(
        written_lines(&in_the_clone.stdout()),
        ["docs/decisions/", "docs/gates/", HOOK]
    );
    assert!(
        in_the_clone.stdout().contains(
            "Wrote 3 items. Git tracks none of them, as it keeps no empty folder and no hook, so there is nothing to commit."
        ),
        "{}",
        in_the_clone.stdout()
    );
    assert!(!in_the_clone.stdout().contains("Commit the files"));
    assert!(
        ran.stdout()
            .contains("Wrote 9 items. Commit the files, so that every clone gets them.")
    );
}

#[test]
fn a_second_run_writes_nothing_and_says_so() {
    let lab = Lab::new("twice");
    let repository = lab.repository("repo", Some(GITHUB_SSH));
    fs::create_dir(repository.join(".claude")).unwrap();
    lab.soroe(&repository, &["init", "--owner", "ana"])
        .success();
    let before = snapshot(&repository);
    assert!(before.contains_key(HOOK));
    assert!(before.contains_key(SETTINGS));
    let again = lab.soroe(&repository, &["init"]);
    again.success();
    assert_eq!(snapshot(&repository), before);
    assert!(
        written_lines(&again.stdout()).is_empty(),
        "{}",
        again.stdout()
    );
    assert!(
        again
            .stdout()
            .contains("Nothing was written: the repository already holds what soroe init gives."),
        "{}",
        again.stdout()
    );
    let with_an_owner = lab.soroe(&repository, &["init", "--owner", "bo"]);
    with_an_owner.success();
    assert!(
        with_an_owner.stdout().contains(
            "Unused: `--owner bo`. docs/scopes already holds a scope, so no scope was written and no owner was applied."
        ),
        "{}",
        with_an_owner.stdout()
    );
    assert_eq!(snapshot(&repository), before);
}

#[test]
fn what_is_there_is_kept_byte_for_byte() {
    let lab = Lab::new("kept");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let mine: [(&str, &str); 6] = [
        ("AGENTS.md", "# Ours\n\nRead the wiki.\n"),
        (TEMPLATE, "## What\n"),
        (WORKFLOW, "name: ours\n"),
        (
            "docs/scopes/shop.md",
            "---\nid: shop\ntitle: Shop\nowners: [karim]\npaths: [\"**\"]\n---\n",
        ),
        (HOOK, FOREIGN_HOOK),
        (SETTINGS, "{\"model\": \"opus\"}\n"),
    ];
    for (path, text) in mine {
        let file = repository.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
    }
    fs::set_permissions(repository.join(HOOK), fs::Permissions::from_mode(0o755)).unwrap();
    let before = snapshot(&repository);
    let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
    ran.success();
    let after = snapshot(&repository);
    for (path, entry) in &before {
        assert_eq!(after.get(path), Some(entry), "{path} changed");
    }
    let added: Vec<&String> = after
        .keys()
        .filter(|path| !before.contains_key(*path))
        .collect();
    assert_eq!(added, ["docs/decisions", "docs/gates", "docs/tickets"]);
    let output = ran.stdout();
    for path in ["AGENTS.md", TEMPLATE, WORKFLOW] {
        assert!(line_of(&output, path).contains("kept"), "{output}");
    }
    assert!(
        line_of(&output, "docs/scopes/cross-cutting.md").contains(
            "left out    docs/scopes/cross-cutting.md: docs/scopes already holds a scope"
        )
    );
    assert!(line_of(&output, HOOK).contains(
        "a `prepare-commit-msg` hook that is not soroe's is there, and soroe init changes nothing that exists: `soroe hook install git` keeps it"
    ));
    assert!(line_of(&output, SETTINGS).contains(
        "it holds settings without the hook of soroe, and soroe init changes no file that exists: `soroe hook install claude-code` adds the hook to it"
    ));
    lab.soroe(&repository, &["check"]).success();
}

#[test]
fn no_owner_where_a_scope_must_be_written_is_refused_with_nothing_written() {
    let lab = Lab::new("no-owner");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let before = snapshot(&repository);
    let ran = lab.soroe(&repository, &["init"]);
    assert_eq!(ran.code(), Some(2), "{}", ran.stdout());
    assert!(ran.stdout().is_empty(), "{}", ran.stdout());
    assert!(
        ran.stderr()
            .contains("Name each with `--owner`, as a forge login, for instance `soroe init --owner ana --owner acme/core`. Nothing was written"),
        "{}",
        ran.stderr()
    );
    assert_eq!(snapshot(&repository), before);
    let ran = lab.soroe(&repository, &["init", "--owner", "@ana"]);
    assert_eq!(ran.code(), Some(2));
    assert!(
        ran.stderr()
            .contains("write the login without `@`, as `ana`"),
        "{}",
        ran.stderr()
    );
    assert_eq!(snapshot(&repository), before);
}

#[test]
fn knowledge_with_problems_is_refused_with_exit_code_1_and_nothing_written() {
    let lab = Lab::new("problems");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    fs::create_dir_all(repository.join("docs/decisions")).unwrap();
    fs::write(
        repository.join("docs/decisions/D-0001-x.md"),
        "no front matter\n",
    )
    .unwrap();
    let before = snapshot(&repository);
    let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
    assert_eq!(ran.code(), Some(1), "{}{}", ran.stdout(), ran.stderr());
    assert!(
        ran.stdout().contains("docs/decisions/D-0001-x.md:1:"),
        "{}",
        ran.stdout()
    );
    assert!(
        ran.stdout().contains("Nothing was written"),
        "{}",
        ran.stdout()
    );
    assert_eq!(snapshot(&repository), before);
}

#[test]
fn a_dry_run_prints_the_plan_and_writes_nothing() {
    let lab = Lab::new("dry-run");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let before = snapshot(&repository);
    let ran = lab.soroe(&repository, &["init", "--owner", "ana", "--dry-run"]);
    ran.success();
    assert_eq!(snapshot(&repository), before);
    assert_eq!(lines_starting(&ran.stdout(), "  would write").len(), 9);
    assert!(
        ran.stdout()
            .contains("Dry run: nothing was written. 9 items would be written."),
        "{}",
        ran.stdout()
    );
}

#[test]
fn outside_a_git_repository_it_says_to_run_git_init() {
    let lab = Lab::new("no-git");
    let plain = lab.root.join("plain");
    fs::create_dir_all(&plain).unwrap();
    for ran in [
        lab.soroe(&plain, &["init", "--owner", "ana"]),
        lab.soroe(
            &lab.root,
            &["init", "--owner", "ana", "--root", plain.to_str().unwrap()],
        ),
    ] {
        assert_eq!(ran.code(), Some(2), "{}", ran.stdout());
        assert!(
            ran.stderr().contains("run `git init` first"),
            "{}",
            ran.stderr()
        );
    }
    assert_eq!(fs::read_dir(&plain).unwrap().count(), 0);
}

#[test]
fn from_a_subdirectory_it_sets_up_the_root() {
    let lab = Lab::new("subdirectory");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let deep = repository.join("src/deep");
    fs::create_dir_all(&deep).unwrap();
    let ran = lab.soroe(&deep, &["init", "--owner", "ana"]);
    ran.success();
    assert!(
        ran.stdout()
            .starts_with(&format!("soroe init: {}\n", repository.display()))
    );
    assert!(repository.join("AGENTS.md").is_file());
    assert!(repository.join("docs/scopes/cross-cutting.md").is_file());
    assert!(!deep.join("AGENTS.md").exists());
    let below = lab.soroe(
        &lab.root,
        &["init", "--owner", "ana", "--root", deep.to_str().unwrap()],
    );
    assert_eq!(below.code(), Some(2));
    assert!(
        below
            .stderr()
            .contains("a directory inside the repository at"),
        "{}",
        below.stderr()
    );
}

#[test]
fn the_github_files_follow_the_forge_of_origin() {
    let lab = Lab::new("forges");
    for (name, origin, extra, expected) in [
        ("https", Some(GITHUB_HTTPS), None, None),
        ("ssh", Some(GITHUB_SSH), None, None),
        (
            "ssh-over-443",
            Some("ssh://git@ssh.github.com:443/acme/shop.git"),
            None,
            None,
        ),
        (
            "gitlab",
            Some(GITLAB),
            None,
            Some("the `origin` remote is on GitLab, which soroe does not support yet"),
        ),
        (
            "none",
            None,
            None,
            Some(
                "there is no `origin` remote, so soroe cannot tell the forge: pass `--forge github` if the repository is on GitHub",
            ),
        ),
        ("forced", None, Some("github"), None),
        ("forced-over-gitlab", Some(GITLAB), Some("github"), None),
    ] {
        let repository = lab.repository(name, origin);
        let mut words = vec!["init", "--owner", "ana"];
        if let Some(forge) = extra {
            words.extend(["--forge", forge]);
        }
        let ran = lab.soroe(&repository, &words);
        ran.success();
        let output = ran.stdout();
        for path in [TEMPLATE, WORKFLOW] {
            let line = line_of(&output, path);
            match expected {
                None => {
                    assert!(line.contains("written"), "{name}: {line}");
                    assert!(repository.join(path).is_file(), "{name}");
                }
                Some(reason) => {
                    assert_eq!(line, format!("  left out    {path}: {reason}"), "{name}");
                    assert!(!repository.join(path).exists(), "{name}");
                }
            }
        }
        lab.soroe(&repository, &["check"]).success();
    }
}

#[test]
fn the_hook_of_claude_code_is_installed_where_claude_code_is_used_or_asked_for() {
    let lab = Lab::new("claude-code");
    let used = lab.repository("used", Some(GITHUB_HTTPS));
    fs::create_dir(used.join(".claude")).unwrap();
    let asked = lab.repository("asked", Some(GITHUB_HTTPS));
    let neither = lab.repository("neither", Some(GITHUB_HTTPS));
    for (repository, words) in [
        (&used, vec!["init", "--owner", "ana"]),
        (
            &asked,
            vec!["init", "--owner", "ana", "--harness", "claude-code"],
        ),
    ] {
        let ran = lab.soroe(repository, &words);
        ran.success();
        assert!(
            line_of(&ran.stdout(), SETTINGS).contains("written"),
            "{}",
            ran.stdout()
        );
        let settings = fs::read_to_string(repository.join(SETTINGS)).unwrap();
        let installed = lab.soroe(repository, &["hook", "install", "claude-code"]);
        assert!(
            installed
                .success()
                .stdout()
                .contains("already holds the hook of soroe"),
            "{}",
            installed.stdout()
        );
        assert!(settings.contains("\"hook\",\n"), "{settings}");
    }
    let ran = lab.soroe(&neither, &["init", "--owner", "ana"]);
    ran.success();
    assert!(
        line_of(&ran.stdout(), SETTINGS)
            .contains("the root holds no `.claude` folder: to install the hook of Claude Code later, run `soroe hook install claude-code`, or `soroe init --harness claude-code`"),
        "{}",
        ran.stdout()
    );
    assert!(!neither.join(".claude").exists());
}

#[test]
fn without_soroe_on_the_path_it_says_what_each_hook_there_does() {
    let lab = Lab::new("not-on-the-path");
    let install = format!(
        "`soroe` is not on the PATH here: install it, from a directory outside the repository, with `{SOROE_INSTALL}`. {UNTIL_A_RELEASE}"
    );
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let ran = lab.soroe_with(&repository, &["init", "--owner", "ana"], "git-only");
    ran.success();
    assert!(
        ran.stdout()
            .contains(&format!("\n{GIT_HOOK_WITHOUT_SOROE} {install}\n")),
        "{}",
        ran.stdout()
    );
    assert!(!ran.stdout().contains(CLAUDE_CODE_HOOK_WITHOUT_SOROE));

    let both = lab.repository("both", Some(GITHUB_HTTPS));
    fs::create_dir(both.join(".claude")).unwrap();
    let ran = lab.soroe_with(&both, &["init", "--owner", "ana"], "git-only");
    ran.success();
    assert!(
        ran.stdout().contains(&format!(
            "\n{GIT_HOOK_WITHOUT_SOROE} {CLAUDE_CODE_HOOK_WITHOUT_SOROE} {install}\n"
        )),
        "{}",
        ran.stdout()
    );
    let installed = lab.soroe_with(&both, &["hook", "install", "claude-code"], "git-only");
    assert!(
        installed
            .success()
            .stdout()
            .contains(CLAUDE_CODE_HOOK_WITHOUT_SOROE)
    );
    let installed = lab.soroe_with(&both, &["hook", "install", "git"], "git-only");
    assert!(
        installed
            .success()
            .stdout()
            .contains(GIT_HOOK_WITHOUT_SOROE)
    );

    let no_hook = lab.repository("no-hook", Some(GITHUB_HTTPS));
    fs::write(no_hook.join(HOOK), FOREIGN_HOOK).unwrap();
    let ran = lab.soroe_with(&no_hook, &["init", "--owner", "ana"], "git-only");
    ran.success();
    assert!(
        !ran.stdout().contains("is not on the PATH"),
        "{}",
        ran.stdout()
    );
}

#[test]
fn the_pull_request_template_is_the_one_of_this_repository() {
    let lab = Lab::new("template");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    lab.soroe(&repository, &["init", "--owner", "ana"])
        .success();
    assert_eq!(
        fs::read(repository.join(TEMPLATE)).unwrap(),
        fs::read(this_repository().join(TEMPLATE)).unwrap()
    );
}

struct Step {
    name: String,
    run: String,
    condition: Option<String>,
    directory: Option<String>,
}

fn steps_of(workflow: &str) -> (Vec<String>, Vec<Step>) {
    let mut uses = Vec::new();
    let mut steps: Vec<Step> = Vec::new();
    for line in workflow.lines() {
        let trimmed = line.trim_start();
        if let Some(action) = trimmed.strip_prefix("- uses: ") {
            uses.push(action.to_string());
        } else if let Some(name) = trimmed.strip_prefix("- name: ") {
            steps.push(Step {
                name: name.to_string(),
                run: String::new(),
                condition: None,
                directory: None,
            });
        } else if let (Some(run), Some(step)) = (trimmed.strip_prefix("run: "), steps.last_mut()) {
            step.run = run.to_string();
        } else if let (Some(condition), Some(step)) =
            (trimmed.strip_prefix("if: "), steps.last_mut())
        {
            step.condition = Some(condition.to_string());
        } else if let (Some(directory), Some(step)) = (
            trimmed.strip_prefix("working-directory: "),
            steps.last_mut(),
        ) {
            step.directory = Some(directory.to_string());
        }
    }
    (uses, steps)
}

#[test]
fn the_workflow_runs_one_named_step_per_check_and_its_commands_work() {
    let lab = Lab::new("workflow");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    lab.soroe(&repository, &["init", "--owner", "ana"])
        .success();
    let workflow = fs::read_to_string(repository.join(WORKFLOW)).unwrap();
    assert!(
        workflow
            .lines()
            .all(|line| !line.trim_start().starts_with('#'))
    );
    assert!(workflow.contains("fetch-depth: 0\n"), "{workflow}");
    let (uses, steps) = steps_of(&workflow);
    let ours = fs::read_to_string(this_repository().join(".github/workflows/gates.yml")).unwrap();
    let (our_uses, our_steps) = steps_of(&ours);
    assert_eq!(uses, our_uses);
    assert!(
        uses.iter()
            .all(|action| action.starts_with("actions/checkout@v"))
    );
    let names: Vec<&str> = steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "install-soroe",
            "knowledge-check",
            "intent-record",
            "amended-decisions"
        ]
    );
    assert_eq!(steps[0].directory.as_deref(), Some("${{ runner.temp }}"));
    assert!(
        steps[1..].iter().all(|step| step.directory.is_none()),
        "{workflow}"
    );
    assert!(
        workflow.contains(&format!(
            "      - uses: {}\n        with:\n          fetch-depth: 0\n      - name: install-soroe\n",
            uses[0]
        )),
        "actions/checkout is asked only for the full history: {workflow}"
    );
    assert_eq!(steps[1].run, "soroe check");
    assert_eq!(
        steps[2].run,
        "printf '%s' \"$PULL_REQUEST_DESCRIPTION\" | soroe intent"
    );
    assert_eq!(
        steps[3].run,
        "printf '%s' \"$PULL_REQUEST_DESCRIPTION\" | soroe amendments --base \"$BASE_REVISION\" --main \"origin/$DEFAULT_BRANCH\""
    );
    for name in ["intent-record", "amended-decisions"] {
        let theirs = steps.iter().find(|step| step.name == name).unwrap();
        let ours = our_steps.iter().find(|step| step.name == name).unwrap();
        assert_eq!(theirs.condition, ours.condition, "{name}");
        assert_eq!(
            theirs
                .run
                .replace(
                    "soroe ",
                    "cargo run --quiet --locked --package soroe-cli -- "
                )
                .replace("\"origin/$DEFAULT_BRANCH\"", "origin/main"),
            ours.run,
            "{name}"
        );
    }

    lab.shell(&repository, &steps[1].run, &[]).success();
    let template = fs::read_to_string(repository.join(TEMPLATE)).unwrap();
    let empty = lab.shell(
        &repository,
        &steps[2].run,
        &[("PULL_REQUEST_DESCRIPTION", &template)],
    );
    assert_eq!(empty.code(), Some(1), "{}", empty.stdout());
    let filled: String = template
        .lines()
        .map(|line| {
            if line.starts_with("<!--") {
                "None.".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    lab.shell(
        &repository,
        &steps[2].run,
        &[("PULL_REQUEST_DESCRIPTION", &filled)],
    )
    .success();
    lab.git(&repository, &["add", "-A"]).success();
    lab.git(&repository, &["commit", "-q", "-m", "Set up soroe"])
        .success();
    lab.git(
        &repository,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    )
    .success();
    let head = lab.git(&repository, &["rev-parse", "HEAD"]).stdout();
    lab.shell(
        &repository,
        &steps[3].run,
        &[
            ("PULL_REQUEST_DESCRIPTION", &filled),
            ("BASE_REVISION", head.trim()),
            ("DEFAULT_BRANCH", "main"),
        ],
    )
    .success();
}

const KNOWN_GAPS_OF_THIS_REPOSITORY: [&str; 1] = [WORKFLOW];

#[test]
fn this_repository_holds_what_init_gives_but_the_workflow_it_runs_through_cargo() {
    let lab = Lab::new("itself");
    let ran = lab.soroe(
        &lab.root,
        &[
            "init",
            "--dry-run",
            "--forge",
            "github",
            "--root",
            this_repository().to_str().unwrap(),
        ],
    );
    ran.success();
    let would_write: Vec<String> = lines_starting(&ran.stdout(), "  would write")
        .into_iter()
        .filter(|path| !path.starts_with(".git/") && path != SETTINGS)
        .collect();
    assert_eq!(
        would_write,
        KNOWN_GAPS_OF_THIS_REPOSITORY,
        "{}",
        ran.stdout()
    );
    assert!(
        lines_starting(&ran.stdout(), "  left out")
            .iter()
            .all(|path| { path.starts_with(".git/") || path == SETTINGS }),
        "{}",
        ran.stdout()
    );
}

#[test]
fn a_write_that_fails_half_way_leaves_nothing_that_a_second_run_would_keep() {
    let lab = Lab::new("file-size");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let soroe = env!("CARGO_BIN_EXE_soroe");
    let stopped = lab.shell(
        &repository,
        &format!("trap '' XFSZ; ulimit -f 1; exec '{soroe}' init --owner ana"),
        &[],
    );
    assert_eq!(stopped.code(), Some(2), "{}", stopped.stdout());
    assert!(
        stopped.stderr().contains(
            "soroe init stopped at AGENTS.md: cannot write AGENTS.md: File too large (os error 27). Nothing of AGENTS.md was left in the repository."
        ),
        "{}",
        stopped.stderr()
    );
    let names: Vec<String> = fs::read_dir(&repository)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    let mut names = names;
    names.sort();
    assert_eq!(names, [".git", "docs"]);
    let again = lab.soroe(&repository, &["init"]);
    again.success();
    assert!(
        line_of(&again.stdout(), "AGENTS.md").contains("written"),
        "{}",
        again.stdout()
    );
    assert_eq!(
        fs::read_to_string(repository.join("AGENTS.md")).unwrap(),
        fs::read_to_string(
            this_repository().join("crates/soroe-core/src/domain/set_up/agents-file.md")
        )
        .unwrap()
    );
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    File,
    Folder,
    LinkToAFile,
    LinkToAFolder,
    DanglingLink,
}

impl Kind {
    const ALL: [Self; 5] = [
        Self::File,
        Self::Folder,
        Self::LinkToAFile,
        Self::LinkToAFolder,
        Self::DanglingLink,
    ];

    fn put(self, lab: &Lab, path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let outside = lab.root.join("outside");
        fs::create_dir_all(outside.join("folder")).unwrap();
        fs::write(outside.join("file"), "outside\n").unwrap();
        match self {
            Self::File => fs::write(path, "mine\n").unwrap(),
            Self::Folder => fs::create_dir(path).unwrap(),
            Self::LinkToAFile => symlink(outside.join("file"), path).unwrap(),
            Self::LinkToAFolder => symlink(outside.join("folder"), path).unwrap(),
            Self::DanglingLink => symlink(outside.join("nowhere"), path).unwrap(),
        }
    }
}

#[test]
fn something_of_another_kind_or_a_symbolic_link_is_refused_before_anything_is_written() {
    let lab = Lab::new("in-the-way");
    let mut count = 0;
    for (placed, written, a_folder_goes_there) in [
        ("docs/decisions", "docs/decisions", true),
        ("AGENTS.md", "AGENTS.md", false),
        (".github", TEMPLATE, true),
        ("docs", "docs/decisions", true),
        (".claude", SETTINGS, true),
        (SETTINGS, SETTINGS, false),
    ] {
        let at_the_last_component = placed == written;
        for kind in Kind::ALL {
            count += 1;
            let case = format!("{placed} as {kind:?}");
            let repository = lab.repository(&format!("case-{count}"), Some(GITHUB_HTTPS));
            kind.put(&lab, &repository.join(placed));
            let outside = snapshot(&lab.root.join("outside"));
            let before = snapshot(&repository);
            let mut words = vec!["init", "--owner", "ana"];
            if written == SETTINGS {
                words.extend(["--harness", "claude-code"]);
            }
            let dry = lab.soroe(&repository, &[words.as_slice(), &["--dry-run"]].concat());
            let ran = lab.soroe(&repository, &words);
            assert!(
                snapshot(&lab.root.join("outside")) == outside,
                "{case}: something was written outside"
            );
            let expected = match (kind, a_folder_goes_there) {
                (Kind::Folder, true) | (Kind::File, false) => None,
                (Kind::File, true) if at_the_last_component => Some(format!("{written} is in")),
                (Kind::File, true) => Some(format!("{written} is in")),
                (Kind::Folder, false) => Some(format!("{written} is in")),
                (Kind::LinkToAFile | Kind::LinkToAFolder | Kind::DanglingLink, _)
                    if at_the_last_component =>
                {
                    Some(format!(
                        "{placed} is a symbolic link where soroe init would write"
                    ))
                }
                (Kind::LinkToAFile | Kind::LinkToAFolder | Kind::DanglingLink, _) => Some(format!(
                    "{placed} is a symbolic link on the way to {written}"
                )),
            };
            let Some(expected) = expected else {
                dry.success();
                ran.success();
                if at_the_last_component {
                    let shown = if a_folder_goes_there {
                        format!("{placed}/")
                    } else {
                        placed.to_string()
                    };
                    let line = line_of(&ran.stdout(), &shown);
                    let expected = if placed == SETTINGS {
                        "left out    .claude/settings.json: soroe cannot read it as settings of Claude Code"
                    } else {
                        "kept"
                    };
                    assert!(line.contains(expected), "{case}: {}", ran.stdout());
                }
                continue;
            };
            assert!(
                snapshot(&repository) == before,
                "{case}: something was written"
            );
            for answer in [&dry, &ran] {
                assert_eq!(answer.code(), Some(2), "{case}: {}", answer.stdout());
                assert!(answer.stdout().is_empty(), "{case}");
                let said = answer.stderr();
                assert!(
                    said.contains(&expected) && said.contains("Nothing was written"),
                    "{case}: {said}"
                );
            }
        }
    }
}

#[test]
fn the_documents_give_the_one_install_line_and_what_it_installs() {
    for document in ["README.md", "docs/README.md"] {
        let text = fs::read_to_string(this_repository().join(document)).unwrap();
        assert!(text.contains(SOROE_INSTALL), "{document}");
        assert!(!text.contains("cargo install --locked --git"), "{document}");
        assert!(
            text.contains("holds no code until the first pull requests of soroe are merged"),
            "{document}"
        );
    }
}

#[test]
fn every_command_that_reads_the_knowledge_names_soroe_init_where_nothing_is_set_up() {
    let lab = Lab::new("not-set-up");
    let scope = "---\nid: shop\ntitle: Shop\nowners: [ana]\npaths: [\"**\"]\n---\n";
    let commands: [&[&str]; 7] = [
        &["check"],
        &["gates"],
        &["board"],
        &["context", "src/main.rs"],
        &[
            "ticket",
            "new",
            "--title",
            "Ship",
            "--scope",
            "shop",
            "--goal",
            "Ship it.",
            "--done-when",
            "It ships.",
        ],
        &["ticket", "status", "T-0001", "in-progress"],
        &["amendments", "--base", "HEAD", "--main", "HEAD"],
    ];
    for (state, prepare) in [
        ("no-docs", None),
        ("empty-scopes", Some(None)),
        ("one-scope", Some(Some(scope))),
    ] {
        let repository = lab.repository(state, None);
        if let Some(scope) = prepare {
            fs::create_dir_all(repository.join("docs/scopes")).unwrap();
            if let Some(scope) = scope {
                fs::write(repository.join("docs/scopes/shop.md"), scope).unwrap();
            }
        }
        lab.git(
            &repository,
            &["commit", "-q", "--allow-empty", "-m", "start"],
        )
        .success();
        let before = snapshot(&repository);
        for words in commands {
            let ran = lab.soroe(&repository, words);
            if state == "one-scope" {
                ran.success();
                continue;
            }
            assert_eq!(ran.code(), Some(1), "{state} {words:?}: {}", ran.stderr());
            assert!(
                ran.stdout().contains(
                    "docs/scopes:1: no scope is written here, so this repository is not set up for soroe: run `soroe init --owner <login>`"
                ),
                "{state} {words:?}: {}{}",
                ran.stdout(),
                ran.stderr()
            );
            assert!(snapshot(&repository) == before, "{state} {words:?} wrote");
        }
    }
}

#[test]
fn in_the_git_directory_it_names_the_working_tree_instead_of_asking_for_git_init() {
    let lab = Lab::new("git-directory");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let before = snapshot(&repository);
    for (directory, words) in [
        (
            &repository,
            vec!["init", "--owner", "ana", "--root", ".git"],
        ),
        (
            &repository,
            vec!["init", "--owner", "ana", "--root", ".git/hooks"],
        ),
        (
            &repository.join(".git/hooks"),
            vec!["init", "--owner", "ana"],
        ),
    ] {
        let ran = lab.soroe(directory, &words);
        assert_eq!(ran.code(), Some(2), "{words:?}");
        let said = ran.stderr();
        assert!(!said.contains("git init"), "{words:?}: {said}");
        assert!(
            said.contains(&format!(
                "inside {}, the directory where git keeps the repository, not its working tree. soroe init sets up the top of the working tree: run it in {}, or name it with `--root {}`. Nothing was written",
                repository.join(".git").display(),
                repository.display(),
                repository.display()
            )),
            "{words:?}: {said}"
        );
    }
    assert!(snapshot(&repository) == before);
}

#[test]
fn a_hooks_directory_that_the_configuration_sets_elsewhere_is_named_and_left_alone() {
    let lab = Lab::new("hooks-path");
    let shared = lab.root.join("shared-hooks");
    fs::create_dir_all(&shared).unwrap();
    for (name, hooks_path, shown) in [
        ("outside", shared.display().to_string(), shared.clone()),
        (
            "inside",
            "tools/hooks".to_string(),
            lab.root.join("inside/tools/hooks"),
        ),
    ] {
        let repository = lab.repository(name, Some(GITHUB_HTTPS));
        lab.git(&repository, &["config", "core.hooksPath", &hooks_path])
            .success();
        let before = snapshot(&lab.root.join("shared-hooks"));
        let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
        ran.success();
        let output = ran.stdout();
        let line = output
            .lines()
            .find(|line| line.contains("prepare-commit-msg"))
            .unwrap();
        assert!(
            line.contains(&format!(
                "left out    {}: git runs the hooks of this clone from {}, as its configuration sets it, such as `core.hooksPath`, and not from the `.git/hooks` of this clone",
                if name == "inside" {
                    "tools/hooks/prepare-commit-msg".to_string()
                } else {
                    shown.join("prepare-commit-msg").display().to_string()
                },
                shown.display()
            )),
            "{name}: {output}"
        );
        assert!(
            line.contains("run `soroe hook install git` to install it in"),
            "{line}"
        );
        assert!(
            !output.contains("The git hook is local to this clone"),
            "{output}"
        );
        assert!(!shown.join("prepare-commit-msg").exists(), "{name}");
        assert!(!repository.join(HOOK).exists(), "{name}");
        assert!(snapshot(&lab.root.join("shared-hooks")) == before);
    }
}

#[test]
fn a_claude_md_is_kept_and_the_report_says_that_claude_code_reads_it_in_place_of_agents_md() {
    let lab = Lab::new("claude-md");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    fs::write(repository.join("CLAUDE.md"), "# Ours\n").unwrap();
    let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
    ran.success();
    assert!(
        ran.stdout().contains(
            "\nKept as it was found: `CLAUDE.md`. The documentation of Claude Code says that, by default, Claude Code reads a `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` of its working directory in place of `AGENTS.md`, so, with that default, Claude Code does not read the AGENTS.md of this repository. Move what CLAUDE.md holds into AGENTS.md and remove it.\n"
        ),
        "{}",
        ran.stdout()
    );
    assert_eq!(
        fs::read_to_string(repository.join("CLAUDE.md")).unwrap(),
        "# Ours\n"
    );
    let without = lab.repository("without", Some(GITHUB_HTTPS));
    let ran = lab.soroe(&without, &["init", "--owner", "ana"]);
    assert!(
        !ran.success().stdout().contains("CLAUDE.md`"),
        "{}",
        ran.stdout()
    );
}

fn committed(lab: &Lab, repository: &Path, message: &str) {
    lab.git(repository, &["add", "-A"]).success();
    lab.git(repository, &["commit", "-q", "-m", message])
        .success();
}

#[test]
fn a_committed_file_that_a_sparse_checkout_leaves_out_is_never_written_over() {
    let lab = Lab::new("sparse");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    fs::create_dir(repository.join("src")).unwrap();
    fs::write(repository.join("src/main.rs"), "").unwrap();
    lab.soroe(&repository, &["init", "--owner", "ana"])
        .success();
    committed(&lab, &repository, "Set up soroe");
    lab.git(&repository, &["sparse-checkout", "set", "src"])
        .success();
    assert!(!repository.join("docs/scopes/cross-cutting.md").exists());
    let before = snapshot(&repository);
    let ran = lab.soroe(&repository, &["init", "--owner", "bo"]);
    assert_eq!(ran.code(), Some(2), "{}", ran.stdout());
    assert!(
        ran.stderr()
            .contains("is committed, but this sparse checkout leaves it out")
            && ran.stderr().contains("git sparse-checkout add")
            && ran.stderr().contains("Nothing was written"),
        "{}",
        ran.stderr()
    );
    assert!(snapshot(&repository) == before);
    assert_eq!(
        lab.git(&repository, &["status", "--porcelain"]).stdout(),
        ""
    );
    lab.git(&repository, &["sparse-checkout", "add", "docs", ".github"])
        .success();
    lab.soroe(&repository, &["init"]).success();
    assert_eq!(
        lab.git(&repository, &["status", "--porcelain"]).stdout(),
        ""
    );
}

#[test]
fn the_change_that_adopts_soroe_passes_its_workflow_where_older_decision_records_were() {
    let lab = Lab::new("older-records");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let older = repository.join("docs/decisions/0001-use-postgres.md");
    fs::create_dir_all(older.parent().unwrap()).unwrap();
    fs::write(&older, "# Use Postgres\n").unwrap();
    committed(&lab, &repository, "Record a decision");
    lab.git(&repository, &["checkout", "-q", "-b", "adopt"])
        .success();
    fs::remove_file(&older).unwrap();
    lab.soroe(&repository, &["init", "--owner", "ana"])
        .success();
    committed(&lab, &repository, "Set up soroe");
    let review = ["amendments", "--base", "main", "--main", "main"];
    let ran = lab.soroe(&repository, &review);
    assert!(
        ran.success()
            .stdout()
            .contains("not compared: docs/decisions/0001-use-postgres.md at main: line 1"),
        "{}",
        ran.stdout()
    );
}

#[test]
fn a_kept_template_without_the_sections_the_workflow_asks_for_is_reported() {
    let lab = Lab::new("template-sections");
    let ours = fs::read_to_string(this_repository().join(TEMPLATE)).unwrap();
    for (name, text, lacking) in [
        (
            "none",
            "## What\n".to_string(),
            Some(
                "`Intent`, `Decisions applied`, `Decisions amended`, `Options discarded`, `Choices made alone`, `Gates`",
            ),
        ),
        (
            "one",
            ours.replace("## Gates", "## Checks"),
            Some("`Gates`"),
        ),
        ("all", format!("{ours}\n## Screenshots\n"), None),
    ] {
        let repository = lab.repository(name, Some(GITHUB_HTTPS));
        fs::create_dir(repository.join(".github")).unwrap();
        fs::write(repository.join(TEMPLATE), &text).unwrap();
        let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
        ran.success();
        assert_eq!(fs::read_to_string(repository.join(TEMPLATE)).unwrap(), text);
        let output = ran.stdout();
        match lacking {
            Some(sections) => assert!(
                output.contains(&format!(
                    "\nThe step `intent-record` of the workflow refuses a pull request written from {TEMPLATE} as it is: it lacks {sections}."
                )),
                "{name}: {output}"
            ),
            None => assert!(!output.contains("refuses a pull request"), "{output}"),
        }
    }
}

#[test]
fn a_template_under_another_name_that_github_reads_is_the_template() {
    let lab = Lab::new("other-templates");
    for (number, path) in [
        ".github/PULL_REQUEST_TEMPLATE.md",
        "pull_request_template.md",
        "docs/Pull_Request_Template.txt",
    ]
    .into_iter()
    .enumerate()
    {
        let repository = lab.repository(&format!("case-{number}"), Some(GITHUB_HTTPS));
        let file = repository.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "## What\n").unwrap();
        let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
        ran.success();
        let templates: Vec<String> = snapshot(&repository)
            .into_keys()
            .filter(|path| path.to_lowercase().contains("pull_request_template"))
            .collect();
        assert_eq!(templates, [path], "{}", ran.stdout());
        assert!(
            ran.stdout().contains(&format!(
                "  left out    {TEMPLATE}: {path} is there, and GitHub already reads it as the pull request template"
            )),
            "{}",
            ran.stdout()
        );
        assert!(
            ran.stdout()
                .contains(&format!("written from {path} as it is")),
            "{}",
            ran.stdout()
        );
    }
}

#[test]
fn a_claude_md_that_leads_to_agents_md_is_not_reported() {
    let lab = Lab::new("claude-md-leads");
    for (name, file, link, text) in [
        ("link", "CLAUDE.md", Some("AGENTS.md"), ""),
        ("nested-link", ".claude/CLAUDE.md", Some("../AGENTS.md"), ""),
        ("import", "CLAUDE.md", None, "Read @AGENTS.md first.\n"),
        (
            "nested-import",
            ".claude/CLAUDE.md",
            None,
            "@../AGENTS.md\n",
        ),
    ] {
        for agents_first in [true, false] {
            let repository = lab.repository(&format!("{name}-{agents_first}"), Some(GITHUB_HTTPS));
            if agents_first {
                fs::write(repository.join("AGENTS.md"), "# Ours\n").unwrap();
            }
            let path = repository.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            match link {
                Some(target) => symlink(target, &path).unwrap(),
                None => fs::write(&path, text).unwrap(),
            }
            fs::write(repository.join("CLAUDE.local.md"), "Mine.\n").unwrap();
            let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
            assert!(
                !ran.success().stdout().contains("in place of `AGENTS.md`"),
                "{name}: {}",
                ran.stdout()
            );
        }
    }
    let shown = lab.repository("shown", Some(GITHUB_HTTPS));
    fs::write(
        shown.join("CLAUDE.md"),
        "Never write `@AGENTS.md`:\n\n```\n@AGENTS.md\n```\n",
    )
    .unwrap();
    let ran = lab.soroe(&shown, &["init", "--owner", "ana"]);
    assert!(
        ran.success().stdout().contains("in place of `AGENTS.md`"),
        "{}",
        ran.stdout()
    );
}

#[test]
fn hooks_turned_off_leave_the_git_hook_out_and_write_the_rest() {
    let lab = Lab::new("hooks-off");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    lab.git(&repository, &["config", "core.hooksPath", "/dev/null"])
        .success();
    let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
    ran.success();
    assert!(
        ran.stdout()
            .contains("left out    /dev/null/prepare-commit-msg: git runs the hooks"),
        "{}",
        ran.stdout()
    );
    assert!(repository.join("AGENTS.md").is_file());
}

#[test]
fn the_origin_of_a_partial_clone_is_read() {
    let lab = Lab::new("partial-clone");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    for (key, value) in [
        ("remote.origin.promisor", "true"),
        ("remote.origin.partialclonefilter", "blob:none"),
    ] {
        lab.git(&repository, &["config", key, value]).success();
    }
    let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
    ran.success();
    assert!(
        line_of(&ran.stdout(), WORKFLOW).contains("written"),
        "{}",
        ran.stdout()
    );
}

#[test]
fn the_workflow_installs_the_commit_that_this_soroe_was_built_from() {
    let lab = Lab::new("pinned");
    let repository = lab.repository("repo", Some(GITHUB_HTTPS));
    let ran = lab.soroe(&repository, &["init", "--owner", "ana"]);
    ran.success();
    let head = lab.git(&this_repository(), &["rev-parse", "HEAD"]).stdout();
    let head = head.trim();
    let (_, steps) = steps_of(&fs::read_to_string(repository.join(WORKFLOW)).unwrap());
    assert_eq!(
        steps[0].run,
        format!(
            "git clone https://github.com/soroe-sh/soroe soroe && cd soroe && git checkout --detach {head} && cargo install --locked --path crates/soroe-cli"
        )
    );
    assert!(
        ran.stdout()
            .contains(&format!("installs soroe at the commit {head}")),
        "{}",
        ran.stdout()
    );
}
