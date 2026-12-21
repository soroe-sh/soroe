use std::fmt;

use super::check::{Finding, KnowledgeSource, SourceUnavailable, check};
use super::commit_trailer::GitUnavailable;
use super::git_hook::{
    GitHookNotChanged, GitRepository, HookFiles, HookFilesUnavailable, HooksDirectory,
    install_git_hook,
};
use crate::domain::{
    AGENTS_FILE, FILES_READ_IN_PLACE_OF_AGENTS, FIRST_SCOPE_FILE, Harness, HarnessSurvey, Item,
    KNOWLEDGE_FOLDERS, Outcome, PULL_REQUEST_TEMPLATE_FILE, SetUpPlan, SetUpRefusal, SetUpRequest,
    Step, Survey, WORKFLOW_FILE, plan_set_up,
};
use crate::domain::{LeftOut, Presence};

const HOOK_CHANGED: &str = "the git hook changed while soroe was working, so it was left as it is: run `soroe hook install git` to see why";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeUnavailable(pub String);

impl fmt::Display for TreeUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Creation {
    Created,
    AlreadyThere,
}

pub trait WorkingTree {
    fn presence(&self, path: &str) -> Result<Presence, TreeUnavailable>;
    fn read_text(&self, path: &str) -> Result<Option<String>, TreeUnavailable>;
    fn create_folder(&self, path: &str) -> Result<Creation, TreeUnavailable>;
    fn create_file(&self, path: &str, text: &str) -> Result<Creation, TreeUnavailable>;
}

pub trait Remotes {
    fn origin_url(&self) -> Result<Option<String>, GitUnavailable>;
}

pub trait HarnessHook {
    fn harness(&self) -> Harness;
    fn survey(&self) -> Result<HarnessSurvey, TreeUnavailable>;
    fn install(&self) -> Result<Creation, TreeUnavailable>;
}

pub trait Programs {
    fn soroe_is_on_the_path(&self) -> bool;
}

pub struct RepositoryToSetUp<'a, T, K, G, F, P> {
    pub tree: &'a T,
    pub knowledge: &'a K,
    pub git: &'a G,
    pub hook_files: &'a F,
    pub harnesses: &'a [&'a dyn HarnessHook],
    pub programs: &'a P,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetUpNotPossible {
    Refused(SetUpRefusal),
    KnowledgeHasProblems(Vec<Finding>),
    Knowledge(SourceUnavailable),
    Git(GitUnavailable),
    HookFiles {
        directory: HooksDirectory,
        error: String,
    },
    Tree(TreeUnavailable),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedSetUp {
    pub plan: SetUpPlan,
    pub hooks_directory: HooksDirectory,
    pub soroe_on_the_path: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Written,
    AppearedMeanwhile,
    Kept,
    LeftOut(LeftOut),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepDone {
    pub item: Item,
    pub done: Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetUpFailure {
    pub item: Item,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetUpDone {
    pub planned: PlannedSetUp,
    pub steps: Vec<StepDone>,
    pub failure: Option<SetUpFailure>,
}

impl<T, K, G, F, P> RepositoryToSetUp<'_, T, K, G, F, P>
where
    T: WorkingTree,
    K: KnowledgeSource,
    G: GitRepository + Remotes,
    F: HookFiles,
    P: Programs,
{
    pub fn plan(&self, request: &SetUpRequest) -> Result<PlannedSetUp, SetUpNotPossible> {
        let report = check(self.knowledge).map_err(SetUpNotPossible::Knowledge)?;
        let (not_set_up, problems): (Vec<Finding>, Vec<Finding>) = report
            .findings
            .into_iter()
            .partition(Finding::is_not_set_up);
        let hooks_directory = self.git.hooks_directory().map_err(SetUpNotPossible::Git)?;
        let slots = self.hook_files.slots(hooks_directory.as_path()).map_err(
            |HookFilesUnavailable(error)| SetUpNotPossible::HookFiles {
                directory: hooks_directory.clone(),
                error,
            },
        )?;
        let presence = |path: &str| self.tree.presence(path).map_err(SetUpNotPossible::Tree);
        let mut folders = Vec::new();
        for folder in KNOWLEDGE_FOLDERS {
            folders.push((folder, presence(folder)?));
        }
        let harnesses = self
            .harnesses
            .iter()
            .map(|harness| harness.survey())
            .collect::<Result<Vec<HarnessSurvey>, TreeUnavailable>>()
            .map_err(SetUpNotPossible::Tree)?;
        let mut read_in_place_of_agents = Vec::new();
        for file in FILES_READ_IN_PLACE_OF_AGENTS {
            if presence(file)? != Presence::Absent {
                read_in_place_of_agents.push(file);
            }
        }
        let survey = Survey {
            folders,
            holds_a_scope: not_set_up.is_empty(),
            first_scope: presence(FIRST_SCOPE_FILE)?,
            agents_file: presence(AGENTS_FILE)?,
            pull_request_template: presence(PULL_REQUEST_TEMPLATE_FILE)?,
            workflow: presence(WORKFLOW_FILE)?,
            origin: self.git.origin_url().map_err(SetUpNotPossible::Git)?,
            git_hook: slots.plan(),
            git_hooks_of_this_clone: hooks_directory.of_this_clone,
            harnesses,
            read_in_place_of_agents,
        };
        let plan = match plan_set_up(request, &survey) {
            Err(refusal) if refusal.is_something_in_the_way() => {
                return Err(SetUpNotPossible::Refused(refusal));
            }
            _ if !problems.is_empty() => {
                return Err(SetUpNotPossible::KnowledgeHasProblems(problems));
            }
            planned => planned.map_err(SetUpNotPossible::Refused)?,
        };
        Ok(PlannedSetUp {
            plan,
            hooks_directory,
            soroe_on_the_path: self.programs.soroe_is_on_the_path(),
        })
    }

    pub fn carry_out(&self, planned: PlannedSetUp) -> SetUpDone {
        let mut steps = Vec::new();
        let mut failure = None;
        for Step { item, outcome } in &planned.plan.steps {
            let done = match outcome {
                Outcome::Keep => Ok(Done::Kept),
                Outcome::LeaveOut(left_out) => Ok(Done::LeftOut(left_out.clone())),
                Outcome::Write => self.write(&planned.plan, *item),
            };
            match done {
                Ok(done) => steps.push(StepDone { item: *item, done }),
                Err(error) => {
                    failure = Some(SetUpFailure { item: *item, error });
                    break;
                }
            }
        }
        SetUpDone {
            planned,
            steps,
            failure,
        }
    }

    fn write(&self, plan: &SetUpPlan, item: Item) -> Result<Done, String> {
        let creation = match item {
            Item::KnowledgeFolder(folder) => self.tree.create_folder(folder),
            Item::GitHook => {
                return install_git_hook(self.git, self.hook_files)
                    .map(|_| Done::Written)
                    .map_err(|not_changed| match not_changed {
                        GitHookNotChanged::Git(GitUnavailable(error))
                        | GitHookNotChanged::Files { error, .. } => error,
                        GitHookNotChanged::Refused { .. } => HOOK_CHANGED.to_string(),
                    });
            }
            Item::HarnessHook(harness) => self.harness(harness)?.install(),
            Item::FirstScope | Item::AgentsFile | Item::PullRequestTemplate | Item::Workflow => {
                let path = item.path().unwrap_or_default();
                let text = plan
                    .text_of(item)
                    .ok_or_else(|| format!("soroe has no text to write in {path}"))?;
                self.tree.create_file(path, &text)
            }
        };
        match creation.map_err(|TreeUnavailable(error)| error)? {
            Creation::Created => Ok(Done::Written),
            Creation::AlreadyThere => Ok(Done::AppearedMeanwhile),
        }
    }

    fn harness(&self, wanted: Harness) -> Result<&dyn HarnessHook, String> {
        self.harnesses
            .iter()
            .copied()
            .find(|harness| harness.harness() == wanted)
            .ok_or_else(|| format!("soroe cannot install the hook of {}", wanted.name()))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use super::*;
    use crate::application::{KeptBy, Reading};
    use crate::domain::{HookFile, HookSlots, Owner};

    #[derive(Default)]
    struct Tree {
        entries: RefCell<BTreeMap<String, Option<String>>>,
        broken: Option<&'static str>,
    }

    impl WorkingTree for Tree {
        fn presence(&self, path: &str) -> Result<Presence, TreeUnavailable> {
            Ok(match self.entries.borrow().get(path) {
                None => Presence::Absent,
                Some(None) => Presence::Folder,
                Some(Some(_)) => Presence::File,
            })
        }

        fn read_text(&self, path: &str) -> Result<Option<String>, TreeUnavailable> {
            Ok(self.entries.borrow().get(path).cloned().flatten())
        }

        fn create_folder(&self, path: &str) -> Result<Creation, TreeUnavailable> {
            self.create(path, None)
        }

        fn create_file(&self, path: &str, text: &str) -> Result<Creation, TreeUnavailable> {
            self.create(path, Some(text.to_string()))
        }
    }

    impl Tree {
        fn create(&self, path: &str, text: Option<String>) -> Result<Creation, TreeUnavailable> {
            if self.broken == Some(path) {
                return Err(TreeUnavailable(format!("cannot create {path}: disk full")));
            }
            let mut entries = self.entries.borrow_mut();
            if entries.contains_key(path) {
                return Ok(Creation::AlreadyThere);
            }
            entries.insert(path.to_string(), text);
            Ok(Creation::Created)
        }
    }

    struct Knowledge<'t>(&'t Tree, Vec<Finding>);

    impl KnowledgeSource for Knowledge<'_> {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            let mut findings = self.1.clone();
            if !self.0.entries.borrow().contains_key(FIRST_SCOPE_FILE) {
                findings.push(Finding::not_set_up());
            }
            Ok(Reading {
                findings,
                ..Reading::default()
            })
        }
    }

    struct Git(Option<String>);

    impl GitRepository for Git {
        fn hooks_directory(&self) -> Result<HooksDirectory, GitUnavailable> {
            Ok(HooksDirectory::at(PathBuf::from("/repo/.git/hooks"), false))
        }
    }

    impl Remotes for Git {
        fn origin_url(&self) -> Result<Option<String>, GitUnavailable> {
            Ok(self.0.clone())
        }
    }

    #[derive(Default)]
    struct Hooks(RefCell<Option<String>>);

    impl HookFiles for Hooks {
        fn slots(&self, _directory: &Path) -> Result<HookSlots, HookFilesUnavailable> {
            Ok(HookSlots {
                hook: self.0.borrow().as_ref().map_or(HookFile::Absent, |script| {
                    HookFile::File(script.as_bytes().to_vec())
                }),
                set_aside: HookFile::Absent,
                one_file_under_both_names: false,
            })
        }

        fn set_aside(&self, _directory: &Path) -> Result<KeptBy, HookFilesUnavailable> {
            Err(HookFilesUnavailable("not expected".to_string()))
        }

        fn restore(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            Err(HookFilesUnavailable("not expected".to_string()))
        }

        fn forget_set_aside(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            Err(HookFilesUnavailable("not expected".to_string()))
        }

        fn write(&self, _directory: &Path, script: &str) -> Result<(), HookFilesUnavailable> {
            *self.0.borrow_mut() = Some(script.to_string());
            Ok(())
        }

        fn remove(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            Err(HookFilesUnavailable("not expected".to_string()))
        }
    }

    struct OnThePath(bool);

    impl Programs for OnThePath {
        fn soroe_is_on_the_path(&self) -> bool {
            self.0
        }
    }

    fn ana() -> SetUpRequest {
        SetUpRequest {
            owners: vec![Owner::parse("ana").unwrap()],
            ..SetUpRequest::default()
        }
    }

    fn written(done: &SetUpDone) -> Vec<Item> {
        done.steps
            .iter()
            .filter(|step| step.done == Done::Written)
            .map(|step| step.item)
            .collect()
    }

    #[test]
    fn writes_what_is_missing_once_and_nothing_the_second_time() {
        let tree = Tree::default();
        let knowledge = Knowledge(&tree, Vec::new());
        let git = Git(Some("https://github.com/acme/shop".to_string()));
        let hooks = Hooks::default();
        let repository = RepositoryToSetUp {
            tree: &tree,
            knowledge: &knowledge,
            git: &git,
            hook_files: &hooks,
            harnesses: &[],
            programs: &OnThePath(false),
        };
        let planned = repository.plan(&ana()).unwrap();
        assert!(!planned.soroe_on_the_path);
        let done = repository.carry_out(planned);
        assert_eq!(done.failure, None);
        assert_eq!(written(&done).len(), 9);
        assert_eq!(
            tree.read_text(AGENTS_FILE).unwrap().as_deref(),
            Some(crate::domain::AGENTS_TEXT)
        );
        assert!(hooks.0.borrow().is_some());
        let again = repository.plan(&SetUpRequest::default()).unwrap();
        assert!(again.plan.writes_nothing());
        assert!(written(&repository.carry_out(again)).is_empty());
    }

    #[test]
    fn writes_nothing_into_knowledge_that_has_problems_or_without_an_owner() {
        let tree = Tree::default();
        let problem = Finding {
            path: PathBuf::from("docs/decisions/D-0001-a.md"),
            line: 1,
            message: "must start with a `---` line".to_string(),
        };
        let git = Git(None);
        let hooks = Hooks::default();
        let plan = |knowledge: &Knowledge, request: &SetUpRequest| {
            RepositoryToSetUp {
                tree: &tree,
                knowledge,
                git: &git,
                hook_files: &hooks,
                harnesses: &[],
                programs: &OnThePath(true),
            }
            .plan(request)
        };
        assert_eq!(
            plan(&Knowledge(&tree, vec![problem.clone()]), &ana()),
            Err(SetUpNotPossible::KnowledgeHasProblems(vec![problem]))
        );
        assert_eq!(
            plan(&Knowledge(&tree, Vec::new()), &SetUpRequest::default()),
            Err(SetUpNotPossible::Refused(SetUpRefusal::OwnerNeeded))
        );
        assert!(tree.entries.borrow().is_empty());
    }

    #[test]
    fn something_in_the_way_is_refused_before_the_problems_of_the_knowledge() {
        let tree = Tree::default();
        tree.entries.borrow_mut().insert(
            crate::domain::DECISIONS_FOLDER.to_string(),
            Some(String::new()),
        );
        let problem = Finding {
            path: PathBuf::from(crate::domain::DECISIONS_FOLDER),
            line: 1,
            message: "this is not a folder".to_string(),
        };
        let knowledge = Knowledge(&tree, vec![problem]);
        let git = Git(None);
        let hooks = Hooks::default();
        let planned = RepositoryToSetUp {
            tree: &tree,
            knowledge: &knowledge,
            git: &git,
            hook_files: &hooks,
            harnesses: &[],
            programs: &OnThePath(true),
        }
        .plan(&SetUpRequest::default());
        assert_eq!(
            planned,
            Err(SetUpNotPossible::Refused(SetUpRefusal::NotAFolder(
                crate::domain::DECISIONS_FOLDER
            )))
        );
    }

    #[test]
    fn stops_at_the_first_write_that_fails_and_says_which() {
        let tree = Tree {
            broken: Some(AGENTS_FILE),
            ..Tree::default()
        };
        let knowledge = Knowledge(&tree, Vec::new());
        let git = Git(None);
        let hooks = Hooks::default();
        let repository = RepositoryToSetUp {
            tree: &tree,
            knowledge: &knowledge,
            git: &git,
            hook_files: &hooks,
            harnesses: &[],
            programs: &OnThePath(true),
        };
        let done = repository.carry_out(repository.plan(&ana()).unwrap());
        assert_eq!(
            done.failure,
            Some(SetUpFailure {
                item: Item::AgentsFile,
                error: "cannot create AGENTS.md: disk full".to_string()
            })
        );
        assert_eq!(written(&done).last(), Some(&Item::FirstScope));
    }
}
