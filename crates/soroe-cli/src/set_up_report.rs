use std::fmt::Write as _;
use std::path::Path;

use soroe_core::application::{
    Done, HooksDirectory, PlannedSetUp, SetUpDone, SetUpNotPossible, SourceUnavailable,
};
use soroe_core::domain::{
    AGENTS_FILE, ForgeOfOrigin, GIT_HOOK_WITHOUT_SOROE, Harness, HookPlan, HookRefusal, Item,
    KNOWLEDGE_FOLDERS, LeftOut, Outcome as Planned, SET_ASIDE_HOOK, SOROE_INSTALL, SetUpRefusal,
    UNTIL_A_RELEASE, soroe_install_at,
};
use soroe_hooks::claude_code::{CLAUDE_CODE_HOOK_WITHOUT_SOROE, PROJECT_FOLDER, SETTINGS_FILE};

use crate::presentation::{Outcome, problems_in};

const NAME: &str = "soroe init";
const GIT_DIRECTORY: &str = ".git";
const WRITTEN: &str = "written";
const WOULD_WRITE: &str = "would write";
const KEPT: &str = "kept";
const LEFT_OUT: &str = "left out";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    DryRun,
    Done,
}

pub fn planned(root: &Path, planned: &PlannedSetUp) -> Outcome {
    let lines: Vec<(Item, Line)> = planned
        .plan
        .steps
        .iter()
        .map(|step| {
            let line = match &step.outcome {
                Planned::Write => Line::Write,
                Planned::Keep => Line::Kept,
                Planned::LeaveOut(left_out) => Line::LeftOut(left_out.clone()),
            };
            (step.item, line)
        })
        .collect();
    Outcome {
        text: report(root, planned, &lines, Mode::DryRun),
        ok: true,
    }
}

pub fn done(root: &Path, done: SetUpDone) -> Result<Outcome, SourceUnavailable> {
    let lines: Vec<(Item, Line)> = done
        .steps
        .iter()
        .map(|step| {
            let line = match &step.done {
                Done::Written => Line::Write,
                Done::Kept => Line::Kept,
                Done::AppearedMeanwhile => Line::AppearedMeanwhile,
                Done::LeftOut(left_out) => Line::LeftOut(left_out.clone()),
            };
            (step.item, line)
        })
        .collect();
    let text = report(root, &done.planned, &lines, Mode::Done);
    match done.failure {
        None => Ok(Outcome { text, ok: true }),
        Some(failure) => Err(SourceUnavailable(format!(
            "{NAME} stopped at {}: {}. What it did before that:\n{}",
            shown_item(root, &done.planned.hooks_directory, failure.item),
            failure.error,
            items_text(root, &done.planned.hooks_directory, &lines, Mode::Done)
        ))),
    }
}

pub fn not_possible(
    root: &Path,
    not_possible: SetUpNotPossible,
) -> Result<Outcome, SourceUnavailable> {
    let root_shown = root.display();
    Err(SourceUnavailable(match not_possible {
        SetUpNotPossible::KnowledgeHasProblems(findings) => {
            let mut outcome = problems_in(&findings);
            outcome.text.push_str(&format!(
                "{NAME}: the knowledge already in {root_shown} has problems, and soroe writes only into knowledge that holds together (D-0033). Nothing was written. Correct them and run `soroe init` again.\n"
            ));
            return Ok(outcome);
        }
        SetUpNotPossible::Refused(SetUpRefusal::OwnerNeeded) => format!(
            "{root_shown} holds no scope yet, so soroe init would write the scope `cross-cutting` over every path, and a scope needs at least one owner, who validates the knowledge in it. soroe cannot guess an owner. Name each with `--owner`, as a forge login, for instance `soroe init --owner ana --owner acme/core`. Nothing was written"
        ),
        SetUpNotPossible::Refused(SetUpRefusal::NotAFolder(path)) => format!(
            "{path} is in {root_shown} and is not a folder, or a folder on its way is a file, so soroe cannot set up the knowledge there. Nothing was written. Move it away and run `soroe init` again"
        ),
        SetUpNotPossible::Refused(SetUpRefusal::NotAFile(path)) => format!(
            "{path} is in {root_shown} and is not a file, or a folder on its way is a file, so soroe neither keeps it nor writes it. Nothing was written. Move it away and run `soroe init` again"
        ),
        SetUpNotPossible::Refused(SetUpRefusal::ThroughALink { path, link }) => format!(
            "in {root_shown}, {}, and soroe init writes nothing through a symbolic link and keeps none in the place of what it writes, wherever the link points. Nothing was written. Put the folder or file itself in place of the link, or move the link away, and run `soroe init` again",
            if link == path {
                format!("{link} is a symbolic link where soroe init would write")
            } else {
                format!("{link} is a symbolic link on the way to {path}")
            }
        ),
        SetUpNotPossible::Refused(SetUpRefusal::NotCheckedOut(path)) => format!(
            "{path} is committed, but this sparse checkout leaves it out, so soroe init cannot see what it holds and could write over it. Nothing was written. Check it out, for instance with `git sparse-checkout add {}`, and run `soroe init` again",
            path.rsplit_once('/')
                .map_or(format!("/{path}"), |(folder, _)| folder.to_string())
        ),
        SetUpNotPossible::Knowledge(error) => format!("{error}. Nothing was written"),
        SetUpNotPossible::Git(error) => format!(
            "{error}. soroe init needs git to find where the hooks go and which forge `origin` is on. Nothing was written"
        ),
        SetUpNotPossible::HookFiles { error, .. } => format!("{error}. Nothing was written"),
        SetUpNotPossible::Tree(error) => format!("{error}. Nothing was written"),
    }))
}

pub fn not_a_working_tree(directory: &Path) -> SourceUnavailable {
    SourceUnavailable(format!(
        "{} is not in the working tree of a git repository. soroe init sets up a git repository and never runs git for you: run `git init` first, then `soroe init` again. Nothing was written",
        directory.display()
    ))
}

pub fn in_the_git_directory(start: &Path, named: bool, git_directory: &Path) -> SourceUnavailable {
    let start = if named {
        format!("`--root` names {}", start.display())
    } else {
        format!("soroe init runs in {}", start.display())
    };
    let working_tree = git_directory
        .file_name()
        .filter(|name| *name == GIT_DIRECTORY)
        .and(git_directory.parent());
    SourceUnavailable(match working_tree {
        Some(top) => format!(
            "{start}, inside {}, the directory where git keeps the repository, not its working tree. soroe init sets up the top of the working tree: run it in {}, or name it with `--root {}`. Nothing was written",
            git_directory.display(),
            top.display(),
            top.display()
        ),
        None => format!(
            "{start}, inside {}, the directory where git keeps a repository, with no working tree beside it. soroe init sets up the top of a working tree: run it in one, or name one with `--root`. Nothing was written",
            git_directory.display()
        ),
    })
}

pub fn below_the_top(named: &Path, top: &Path) -> SourceUnavailable {
    SourceUnavailable(format!(
        "`--root` names {}, a directory inside the repository at {}, and soroe init sets up the top of a working tree. Name it with `--root {}`, or leave `--root` out. Nothing was written",
        named.display(),
        top.display(),
        top.display()
    ))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    Write,
    Kept,
    AppearedMeanwhile,
    LeftOut(LeftOut),
}

fn report(root: &Path, planned: &PlannedSetUp, lines: &[(Item, Line)], mode: Mode) -> String {
    let hooks = &planned.hooks_directory;
    let mut text = format!("{NAME}: {}\n", root.display());
    text.push_str(&items_text(root, hooks, lines, mode));
    let written = |item: &Item| {
        lines
            .iter()
            .any(|(listed, line)| listed == item && *line == Line::Write)
    };
    let present = |item: &Item| {
        lines
            .iter()
            .any(|(listed, line)| listed == item && matches!(line, Line::Write | Line::Kept))
    };
    let mut notes = Vec::new();
    if !planned.plan.unused_owners.is_empty() {
        let owners: Vec<String> = planned
            .plan
            .unused_owners
            .iter()
            .map(|owner| format!("`--owner {owner}`"))
            .collect();
        notes.push(format!(
            "Unused: {}. docs/scopes already holds a scope, so no scope was written and no owner was applied. Owners are changed in the `owners` key of a scope.",
            owners.join(", ")
        ));
    }
    if let Some(note) = read_in_place_of_agents(&planned.plan.read_in_place_of_agents) {
        notes.push(note);
    }
    if KNOWLEDGE_FOLDERS
        .iter()
        .any(|folder| written(&Item::KnowledgeFolder(folder)))
    {
        notes.push(
            "Git keeps no empty folder, so a clone has only the folders that hold a file. soroe reads an absent docs/decisions, docs/gates or docs/tickets as empty wherever docs/scopes holds a scope.".to_string(),
        );
    }
    if let (true, Some(commit)) = (written(&Item::Workflow), &planned.plan.installed_commit) {
        notes.push(format!(
            "On each run, the workflow installs soroe at the commit {commit}, the one this soroe was built from, with `{}` in the temporary folder of the runner, so that it builds soroe from its source with the Rust toolchain that soroe pins, which takes a few minutes. It stays on that commit until you change it in the workflow, and the install fails if the repository of soroe does not hold that commit.",
            soroe_install_at(commit)
        ));
    }
    if let Some(kept) = &planned.plan.template_the_workflow_refuses {
        let lacks: Vec<String> = kept
            .lacks
            .iter()
            .map(|section| format!("`{section}`"))
            .collect();
        notes.push(format!(
            "The step `intent-record` of the workflow refuses a pull request written from {} as it is: it lacks {}. Add each as a `##` heading, or remove that step.",
            kept.path,
            lacks.join(", ")
        ));
    }
    if present(&Item::GitHook) {
        notes.push(
            "The git hook is local to this clone: git does not share hooks, so every teammate runs `soroe init` or `soroe hook install git` once in their clone.".to_string(),
        );
    }
    let hooks_present: Vec<&str> = [
        (Item::GitHook, GIT_HOOK_WITHOUT_SOROE),
        (
            Item::HarnessHook(Harness::ClaudeCode),
            CLAUDE_CODE_HOOK_WITHOUT_SOROE,
        ),
    ]
    .into_iter()
    .filter(|(item, _)| present(item))
    .map(|(_, wording)| wording)
    .collect();
    if !planned.soroe_on_the_path && !hooks_present.is_empty() {
        notes.push(format!(
            "{} `soroe` is not on the PATH here: install it, from a directory outside the repository, with `{SOROE_INSTALL}`. {UNTIL_A_RELEASE}",
            hooks_present.join(" ")
        ));
    }
    let count = lines
        .iter()
        .filter(|(_, line)| *line == Line::Write)
        .count();
    notes.push(match (mode, count) {
        (Mode::DryRun, 0) => {
            "Dry run: nothing would be written, the repository already holds what soroe init gives."
                .to_string()
        }
        (Mode::DryRun, count) => format!(
            "Dry run: nothing was written. {count} item{} would be written.",
            plural(count)
        ),
        (Mode::Done, 0) => {
            "Nothing was written: the repository already holds what soroe init gives.".to_string()
        }
        (Mode::Done, count) if lines.iter().any(|(item, line)| *line == Line::Write && git_tracks(*item)) => format!(
            "Wrote {count} item{}. Commit the files, so that every clone gets them.",
            plural(count)
        ),
        (Mode::Done, count) => format!(
            "Wrote {count} item{}. Git tracks none of them, as it keeps no empty folder and no hook, so there is nothing to commit.",
            plural(count)
        ),
    });
    for note in notes {
        let _ = write!(text, "\n{note}\n");
    }
    text
}

fn read_in_place_of_agents(files: &[&str]) -> Option<String> {
    let (first, others) = files.split_first()?;
    let named: Vec<String> = files.iter().map(|file| format!("`{file}`")).collect();
    let (holds, them) = if others.is_empty() {
        (format!("{first} holds"), "it")
    } else {
        ("they hold".to_string(), "them")
    };
    Some(format!(
        "Kept as {} found: {}. The documentation of Claude Code says that, by default, Claude Code reads a `CLAUDE.md`, `.claude/CLAUDE.md` or `CLAUDE.local.md` of its working directory in place of `AGENTS.md`, so, with that default, Claude Code does not read the {AGENTS_FILE} of this repository. Move what {holds} into {AGENTS_FILE} and remove {them}.",
        if others.is_empty() {
            "it was"
        } else {
            "they were"
        },
        named.join(", "),
    ))
}

fn git_tracks(item: Item) -> bool {
    match item {
        Item::FirstScope
        | Item::AgentsFile
        | Item::PullRequestTemplate
        | Item::Workflow
        | Item::HarnessHook(_) => true,
        Item::KnowledgeFolder(_) | Item::GitHook => false,
    }
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

fn items_text(root: &Path, hooks: &HooksDirectory, lines: &[(Item, Line)], mode: Mode) -> String {
    let mut text = String::new();
    for (item, line) in lines {
        let path = shown_item(root, hooks, *item);
        let _ = match line {
            Line::Write => writeln!(
                text,
                "  {:<12}{path}",
                if mode == Mode::DryRun {
                    WOULD_WRITE
                } else {
                    WRITTEN
                }
            ),
            Line::Kept => writeln!(text, "  {KEPT:<12}{path}: already there, left as it is"),
            Line::AppearedMeanwhile => writeln!(
                text,
                "  {KEPT:<12}{path}: it appeared while soroe was working, left as it is"
            ),
            Line::LeftOut(left_out) => {
                writeln!(
                    text,
                    "  {LEFT_OUT:<12}{path}: {}",
                    reason(*item, left_out, hooks)
                )
            }
        };
    }
    text
}

fn shown_item(root: &Path, hooks: &HooksDirectory, item: Item) -> String {
    match item {
        Item::KnowledgeFolder(folder) => format!("{folder}/"),
        Item::GitHook => {
            let hook = hooks.hook_shown();
            Path::new(&hook)
                .strip_prefix(root)
                .map_or(hook.clone(), |relative| relative.display().to_string())
        }
        Item::HarnessHook(_) => SETTINGS_FILE.to_string(),
        Item::FirstScope | Item::AgentsFile | Item::PullRequestTemplate | Item::Workflow => {
            item.path().unwrap_or_default().to_string()
        }
    }
}

fn reason(item: Item, left_out: &LeftOut, hooks: &HooksDirectory) -> String {
    match left_out {
        LeftOut::AnotherScopeIsThere => {
            "docs/scopes already holds a scope, so the repository needs no first one".to_string()
        }
        LeftOut::AnotherTemplateIsThere(path) => format!(
            "{path} is there, and GitHub already reads it as the pull request template"
        ),
        LeftOut::NoCommitToInstall => {
            "this soroe was not built in a clone of its repository, so it cannot name the commit that the workflow would install: install soroe as its README says and run `soroe init` again".to_string()
        }
        LeftOut::NoOrigin => {
            "there is no `origin` remote, so soroe cannot tell the forge: pass `--forge github` if the repository is on GitHub".to_string()
        }
        LeftOut::OriginNotOnGitHub(ForgeOfOrigin::GitLab) => {
            "the `origin` remote is on GitLab, which soroe does not support yet".to_string()
        }
        LeftOut::OriginNotOnGitHub(ForgeOfOrigin::Host(host)) => format!(
            "the `origin` remote is on {host}, and soroe writes these files for GitHub only: pass `--forge github` if {host} is a GitHub server"
        ),
        LeftOut::OriginNotOnGitHub(ForgeOfOrigin::NoHost(url)) => format!(
            "the `origin` remote, {url}, names no forge: pass `--forge github` if the repository is on GitHub"
        ),
        LeftOut::OriginNotOnGitHub(ForgeOfOrigin::GitHub) => {
            "the `origin` remote is on GitHub".to_string()
        }
        LeftOut::HarnessNotFound => match item {
            Item::HarnessHook(harness) => format!(
                "the root holds no `{PROJECT_FOLDER}` folder: to install the hook of Claude Code later, run `soroe hook install claude-code`, or `soroe init --harness {}`",
                harness.name()
            ),
            _ => "the harness is not used here".to_string(),
        },
        LeftOut::GitHooksElsewhere => format!(
            "git runs the hooks of this clone from {}, as its configuration sets it, such as `core.hooksPath`, and not from the `.git/hooks` of this clone{}. soroe init writes the git hook only in the `.git/hooks` of this clone, so it leaves it out: run `soroe hook install git` to install it in {} knowingly",
            hooks.shown(),
            if hooks.inside_working_tree {
                ": that directory is inside the working tree, where a hook that is committed reaches every clone"
            } else {
                ": that directory may be shared with other repositories"
            },
            hooks.shown()
        ),
        LeftOut::GitHookNeedsItsCommand(HookPlan::SetAsideThenCreate) => format!(
            "a `prepare-commit-msg` hook that is not soroe's is there, and soroe init changes nothing that exists: `soroe hook install git` keeps it under the name {SET_ASIDE_HOOK} and runs it first"
        ),
        LeftOut::GitHookNeedsItsCommand(HookPlan::ReplaceEarlierVersion) => {
            "it holds the hook of an earlier version of soroe, and soroe init changes nothing that exists: `soroe hook install git` replaces it".to_string()
        }
        LeftOut::GitHookNeedsItsCommand(_) => {
            "an install of the hook stopped half-way: `soroe hook install git` finishes it".to_string()
        }
        LeftOut::GitHookRefused(HookRefusal::EditedSoroeHook) => {
            "it holds an edited copy of the hook of soroe, which soroe leaves alone: `soroe hook install git` says what to do".to_string()
        }
        LeftOut::GitHookRefused(HookRefusal::HookIsNotAFile) => {
            "it is not a file that soroe can read: `soroe hook install git` says what to do".to_string()
        }
        LeftOut::GitHookRefused(HookRefusal::SetAsideNameTaken) => format!(
            "a hook that is not soroe's is there and {SET_ASIDE_HOOK} is taken: `soroe hook install git` says what to do"
        ),
        LeftOut::SettingsHoldOtherSettings => {
            "it holds settings without the hook of soroe, and soroe init changes no file that exists: `soroe hook install claude-code` adds the hook to it".to_string()
        }
        LeftOut::SettingsUnusable(why) => format!(
            "soroe cannot read it as settings of Claude Code ({why}), and leaves it as it is"
        ),
    }
}
