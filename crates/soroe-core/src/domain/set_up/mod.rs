mod forge;

use super::{AtLeastOne, HookPlan, HookRefusal, Owner};

pub use forge::{Forge, ForgeOfOrigin, UnknownForge, forge_of};

pub const DECISIONS_FOLDER: &str = "docs/decisions";
pub const SCOPES_FOLDER: &str = "docs/scopes";
pub const GATES_FOLDER: &str = "docs/gates";
pub const TICKETS_FOLDER: &str = "docs/tickets";
pub const KNOWLEDGE_FOLDERS: [&str; 4] = [
    DECISIONS_FOLDER,
    SCOPES_FOLDER,
    GATES_FOLDER,
    TICKETS_FOLDER,
];
pub const FIRST_SCOPE_FILE: &str = "docs/scopes/cross-cutting.md";
pub const AGENTS_FILE: &str = "AGENTS.md";
pub const PULL_REQUEST_TEMPLATE_FILE: &str = ".github/pull_request_template.md";
pub const WORKFLOW_FILE: &str = ".github/workflows/soroe.yml";

pub const AGENTS_TEXT: &str = include_str!("agents-file.md");
pub const PULL_REQUEST_TEMPLATE_TEXT: &str = include_str!("pull-request-template.md");
const WORKFLOW_TEMPLATE: &str = include_str!("workflow.yml");
const PLACE_OF_THE_INSTALL: &str = "{soroe-install}";
pub const SOROE_INSTALL: &str = "git clone --depth 1 https://github.com/soroe-sh/soroe soroe && cd soroe && cargo install --locked --path crates/soroe-cli";
pub const UNTIL_A_RELEASE: &str = "soroe has no release yet, so this installs the head of the default branch of soroe, and moves with it until soroe has releases. That branch holds no code until the first pull requests of soroe are merged, and the install fails until then.";

const FIRST_SCOPE_ID: &str = "cross-cutting";
const FIRST_SCOPE_TITLE: &str = "Cross-cutting";
const FIRST_SCOPE_PATTERN: &str = "**";
const FIRST_SCOPE_BODY: &str = "What holds for the whole repository. Knowledge with no narrower scope lands here, and a narrower scope can inherit from this one.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    Absent,
    File,
    Folder,
    Other,
    UnderAFile,
    Link(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Harness {
    ClaudeCode,
}

impl Harness {
    pub const ALL: [Self; 1] = [Self::ClaudeCode];

    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|harness| harness.name() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarnessSettings {
    Absent,
    HoldTheHook,
    HoldOtherSettings,
    Unusable(String),
    NotAFile(&'static str),
    ThroughALink { path: &'static str, link: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessSurvey {
    pub harness: Harness,
    pub in_use: bool,
    pub settings: HarnessSettings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Survey {
    pub folders: Vec<(&'static str, Presence)>,
    pub holds_a_scope: bool,
    pub first_scope: Presence,
    pub agents_file: Presence,
    pub pull_request_template: Presence,
    pub workflow: Presence,
    pub origin: Option<String>,
    pub git_hook: Result<HookPlan, HookRefusal>,
    pub git_hooks_of_this_clone: bool,
    pub harnesses: Vec<HarnessSurvey>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetUpRequest {
    pub owners: Vec<Owner>,
    pub harnesses: Vec<Harness>,
    pub forge: Option<Forge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    KnowledgeFolder(&'static str),
    FirstScope,
    AgentsFile,
    PullRequestTemplate,
    Workflow,
    GitHook,
    HarnessHook(Harness),
}

impl Item {
    pub fn path(self) -> Option<&'static str> {
        match self {
            Self::KnowledgeFolder(folder) => Some(folder),
            Self::FirstScope => Some(FIRST_SCOPE_FILE),
            Self::AgentsFile => Some(AGENTS_FILE),
            Self::PullRequestTemplate => Some(PULL_REQUEST_TEMPLATE_FILE),
            Self::Workflow => Some(WORKFLOW_FILE),
            Self::GitHook | Self::HarnessHook(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeftOut {
    AnotherScopeIsThere,
    NoOrigin,
    OriginNotOnGitHub(ForgeOfOrigin),
    HarnessNotFound,
    GitHooksElsewhere,
    GitHookNeedsItsCommand(HookPlan),
    GitHookRefused(HookRefusal),
    SettingsHoldOtherSettings,
    SettingsUnusable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Write,
    Keep,
    LeaveOut(LeftOut),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub item: Item,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetUpRefusal {
    OwnerNeeded,
    NotAFolder(&'static str),
    NotAFile(&'static str),
    ThroughALink { path: &'static str, link: String },
}

impl SetUpRefusal {
    pub fn is_something_in_the_way(&self) -> bool {
        !matches!(self, Self::OwnerNeeded)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetUpPlan {
    pub steps: Vec<Step>,
    pub scope_owners: Option<AtLeastOne<Owner>>,
    pub unused_owners: Vec<Owner>,
}

impl SetUpPlan {
    pub fn writes_nothing(&self) -> bool {
        self.steps.iter().all(|step| step.outcome != Outcome::Write)
    }

    pub fn text_of(&self, item: Item) -> Option<String> {
        match item {
            Item::FirstScope => self.scope_owners.as_ref().map(first_scope_text),
            Item::AgentsFile => Some(AGENTS_TEXT.to_string()),
            Item::PullRequestTemplate => Some(PULL_REQUEST_TEMPLATE_TEXT.to_string()),
            Item::Workflow => Some(workflow_text()),
            Item::KnowledgeFolder(_) | Item::GitHook | Item::HarnessHook(_) => None,
        }
    }
}

pub fn workflow_text() -> String {
    WORKFLOW_TEMPLATE.replace(PLACE_OF_THE_INSTALL, SOROE_INSTALL)
}

pub fn first_scope_text(owners: &AtLeastOne<Owner>) -> String {
    let owners: Vec<&str> = owners.as_slice().iter().map(Owner::as_str).collect();
    format!(
        "---\nid: {FIRST_SCOPE_ID}\ntitle: {FIRST_SCOPE_TITLE}\nowners: [{}]\npaths: [\"{FIRST_SCOPE_PATTERN}\"]\n---\n\n# {FIRST_SCOPE_TITLE}\n\n{FIRST_SCOPE_BODY}\n",
        owners.join(", ")
    )
}

pub fn plan_set_up(request: &SetUpRequest, survey: &Survey) -> Result<SetUpPlan, SetUpRefusal> {
    let mut steps = Vec::new();
    for (folder, presence) in &survey.folders {
        let outcome = match presence {
            Presence::Absent => Outcome::Write,
            Presence::Folder => Outcome::Keep,
            Presence::Link(link) => return Err(through_a_link(folder, link)),
            Presence::File | Presence::Other | Presence::UnderAFile => {
                return Err(SetUpRefusal::NotAFolder(folder));
            }
        };
        steps.push(Step {
            item: Item::KnowledgeFolder(folder),
            outcome,
        });
    }
    let first_scope = match &survey.first_scope {
        Presence::Absent | Presence::Link(_) if survey.holds_a_scope => {
            Outcome::LeaveOut(LeftOut::AnotherScopeIsThere)
        }
        presence => file_outcome(FIRST_SCOPE_FILE, presence)?,
    };
    let scope_owners = if first_scope == Outcome::Write {
        Some(AtLeastOne::from_vec(request.owners.clone()).ok_or(SetUpRefusal::OwnerNeeded)?)
    } else {
        None
    };
    let unused_owners = if scope_owners.is_some() {
        Vec::new()
    } else {
        request.owners.clone()
    };
    steps.push(Step {
        item: Item::FirstScope,
        outcome: first_scope,
    });
    steps.push(Step {
        item: Item::AgentsFile,
        outcome: file_outcome(AGENTS_FILE, &survey.agents_file)?,
    });
    let on_github = on_github(request, survey);
    for (item, presence) in [
        (Item::PullRequestTemplate, &survey.pull_request_template),
        (Item::Workflow, &survey.workflow),
    ] {
        let path = item.path().unwrap_or_default();
        let outcome = match (presence, &on_github) {
            (Presence::Absent | Presence::Link(_), Err(left_out)) => {
                Outcome::LeaveOut(left_out.clone())
            }
            _ => file_outcome(path, presence)?,
        };
        steps.push(Step { item, outcome });
    }
    steps.push(Step {
        item: Item::GitHook,
        outcome: match survey.git_hook {
            _ if !survey.git_hooks_of_this_clone => Outcome::LeaveOut(LeftOut::GitHooksElsewhere),
            Ok(HookPlan::Create) => Outcome::Write,
            Ok(HookPlan::Unchanged) => Outcome::Keep,
            Ok(plan) => Outcome::LeaveOut(LeftOut::GitHookNeedsItsCommand(plan)),
            Err(refusal) => Outcome::LeaveOut(LeftOut::GitHookRefused(refusal)),
        },
    });
    for harness in &survey.harnesses {
        let asked = request.harnesses.contains(&harness.harness);
        let outcome = match &harness.settings {
            HarnessSettings::HoldTheHook => Outcome::Keep,
            _ if !harness.in_use && !asked => Outcome::LeaveOut(LeftOut::HarnessNotFound),
            HarnessSettings::Absent => Outcome::Write,
            HarnessSettings::ThroughALink { path, link } => {
                return Err(through_a_link(path, link));
            }
            HarnessSettings::NotAFile(path) => return Err(SetUpRefusal::NotAFile(path)),
            HarnessSettings::HoldOtherSettings => {
                Outcome::LeaveOut(LeftOut::SettingsHoldOtherSettings)
            }
            HarnessSettings::Unusable(reason) => {
                Outcome::LeaveOut(LeftOut::SettingsUnusable(reason.clone()))
            }
        };
        steps.push(Step {
            item: Item::HarnessHook(harness.harness),
            outcome,
        });
    }
    Ok(SetUpPlan {
        steps,
        scope_owners,
        unused_owners,
    })
}

fn through_a_link(path: &'static str, link: &str) -> SetUpRefusal {
    SetUpRefusal::ThroughALink {
        path,
        link: link.to_string(),
    }
}

fn file_outcome(path: &'static str, presence: &Presence) -> Result<Outcome, SetUpRefusal> {
    match presence {
        Presence::Absent => Ok(Outcome::Write),
        Presence::File => Ok(Outcome::Keep),
        Presence::Link(link) => Err(through_a_link(path, link)),
        Presence::Folder | Presence::Other | Presence::UnderAFile => {
            Err(SetUpRefusal::NotAFile(path))
        }
    }
}

fn on_github(request: &SetUpRequest, survey: &Survey) -> Result<(), LeftOut> {
    if request.forge == Some(Forge::GitHub) {
        return Ok(());
    }
    match survey.origin.as_deref().map(forge_of) {
        None => Err(LeftOut::NoOrigin),
        Some(ForgeOfOrigin::GitHub) => Ok(()),
        Some(other) => Err(LeftOut::OriginNotOnGitHub(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty() -> Survey {
        Survey {
            folders: KNOWLEDGE_FOLDERS
                .iter()
                .map(|folder| (*folder, Presence::Absent))
                .collect(),
            holds_a_scope: false,
            first_scope: Presence::Absent,
            agents_file: Presence::Absent,
            pull_request_template: Presence::Absent,
            workflow: Presence::Absent,
            origin: Some("git@github.com:acme/shop.git".to_string()),
            git_hook: Ok(HookPlan::Create),
            git_hooks_of_this_clone: true,
            harnesses: vec![HarnessSurvey {
                harness: Harness::ClaudeCode,
                in_use: false,
                settings: HarnessSettings::Absent,
            }],
        }
    }

    fn set_up() -> Survey {
        Survey {
            folders: KNOWLEDGE_FOLDERS
                .iter()
                .map(|folder| (*folder, Presence::Folder))
                .collect(),
            holds_a_scope: true,
            first_scope: Presence::File,
            agents_file: Presence::File,
            pull_request_template: Presence::File,
            workflow: Presence::File,
            git_hook: Ok(HookPlan::Unchanged),
            ..empty()
        }
    }

    fn ana() -> SetUpRequest {
        SetUpRequest {
            owners: vec![Owner::parse("ana").unwrap()],
            ..SetUpRequest::default()
        }
    }

    fn outcome_of(plan: &SetUpPlan, item: Item) -> Outcome {
        plan.steps
            .iter()
            .find(|step| step.item == item)
            .map(|step| step.outcome.clone())
            .unwrap()
    }

    #[test]
    fn an_empty_repository_gets_everything_but_the_harness_it_does_not_use() {
        let plan = plan_set_up(&ana(), &empty()).unwrap();
        let written: Vec<Item> = plan
            .steps
            .iter()
            .filter(|step| step.outcome == Outcome::Write)
            .map(|step| step.item)
            .collect();
        assert_eq!(
            written,
            [
                Item::KnowledgeFolder(DECISIONS_FOLDER),
                Item::KnowledgeFolder(SCOPES_FOLDER),
                Item::KnowledgeFolder(GATES_FOLDER),
                Item::KnowledgeFolder(TICKETS_FOLDER),
                Item::FirstScope,
                Item::AgentsFile,
                Item::PullRequestTemplate,
                Item::Workflow,
                Item::GitHook,
            ]
        );
        assert_eq!(
            outcome_of(&plan, Item::HarnessHook(Harness::ClaudeCode)),
            Outcome::LeaveOut(LeftOut::HarnessNotFound)
        );
        assert!(plan.unused_owners.is_empty());
        assert_eq!(
            plan.text_of(Item::FirstScope).unwrap(),
            "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n\n# Cross-cutting\n\nWhat holds for the whole repository. Knowledge with no narrower scope lands here, and a narrower scope can inherit from this one.\n"
        );
    }

    #[test]
    fn a_set_up_repository_plans_to_write_nothing_and_leaves_the_owners_unused() {
        let plan = plan_set_up(&ana(), &set_up()).unwrap();
        assert!(plan.writes_nothing());
        assert_eq!(plan.unused_owners, ana().owners);
        assert_eq!(plan.scope_owners, None);
        assert_eq!(plan.text_of(Item::FirstScope), None);
    }

    #[test]
    fn a_scope_is_written_only_where_there_is_none_and_never_without_an_owner() {
        assert_eq!(
            plan_set_up(&SetUpRequest::default(), &empty()),
            Err(SetUpRefusal::OwnerNeeded)
        );
        let another_scope = Survey {
            holds_a_scope: true,
            folders: set_up().folders,
            ..empty()
        };
        let plan = plan_set_up(&SetUpRequest::default(), &another_scope).unwrap();
        assert_eq!(
            outcome_of(&plan, Item::FirstScope),
            Outcome::LeaveOut(LeftOut::AnotherScopeIsThere)
        );
        let two = SetUpRequest {
            owners: vec![
                Owner::parse("ana").unwrap(),
                Owner::parse("acme/core").unwrap(),
            ],
            ..SetUpRequest::default()
        };
        let plan = plan_set_up(&two, &empty()).unwrap();
        assert!(
            plan.text_of(Item::FirstScope)
                .unwrap()
                .contains("owners: [ana, acme/core]\n")
        );
    }

    #[test]
    fn something_of_the_wrong_kind_in_the_way_is_refused() {
        let mut survey = empty();
        survey.folders[2].1 = Presence::File;
        assert_eq!(
            plan_set_up(&ana(), &survey),
            Err(SetUpRefusal::NotAFolder(GATES_FOLDER))
        );
        for presence in [Presence::Folder, Presence::Other, Presence::UnderAFile] {
            let survey = Survey {
                agents_file: presence,
                ..empty()
            };
            assert_eq!(
                plan_set_up(&ana(), &survey),
                Err(SetUpRefusal::NotAFile(AGENTS_FILE))
            );
        }
    }

    #[test]
    fn a_symbolic_link_where_it_would_write_is_refused_and_named() {
        let link = |path: &str| Presence::Link(path.to_string());
        let mut survey = empty();
        survey.folders[0].1 = link("docs");
        assert_eq!(
            plan_set_up(&ana(), &survey),
            Err(SetUpRefusal::ThroughALink {
                path: DECISIONS_FOLDER,
                link: "docs".to_string()
            })
        );
        let survey = Survey {
            workflow: link(".github"),
            ..empty()
        };
        assert_eq!(
            plan_set_up(&ana(), &survey),
            Err(SetUpRefusal::ThroughALink {
                path: WORKFLOW_FILE,
                link: ".github".to_string()
            })
        );
        let survey = Survey {
            harnesses: vec![HarnessSurvey {
                harness: Harness::ClaudeCode,
                in_use: true,
                settings: HarnessSettings::ThroughALink {
                    path: ".claude/settings.json",
                    link: ".claude".to_string(),
                },
            }],
            ..empty()
        };
        let refusal = plan_set_up(&ana(), &survey).unwrap_err();
        assert!(refusal.is_something_in_the_way());
        assert!(!SetUpRefusal::OwnerNeeded.is_something_in_the_way());
    }

    #[test]
    fn a_symbolic_link_where_nothing_would_be_written_is_left_out_as_an_absent_path() {
        let survey = Survey {
            origin: Some("https://gitlab.com/acme/shop.git".to_string()),
            workflow: Presence::Link(".github".to_string()),
            first_scope: Presence::Link("docs/scopes/cross-cutting.md".to_string()),
            holds_a_scope: true,
            folders: set_up().folders,
            ..empty()
        };
        let plan = plan_set_up(&SetUpRequest::default(), &survey).unwrap();
        assert_eq!(
            outcome_of(&plan, Item::Workflow),
            Outcome::LeaveOut(LeftOut::OriginNotOnGitHub(ForgeOfOrigin::GitLab))
        );
        assert_eq!(
            outcome_of(&plan, Item::FirstScope),
            Outcome::LeaveOut(LeftOut::AnotherScopeIsThere)
        );
    }

    #[test]
    fn the_github_files_follow_the_forge_of_origin_or_the_one_asked_for() {
        for (origin, left_out) in [
            (None, Some(LeftOut::NoOrigin)),
            (
                Some("https://gitlab.com/acme/shop.git"),
                Some(LeftOut::OriginNotOnGitHub(ForgeOfOrigin::GitLab)),
            ),
            (Some("https://github.com/acme/shop"), None),
            (Some("ssh://git@github.com/acme/shop.git"), None),
        ] {
            let survey = Survey {
                origin: origin.map(str::to_string),
                ..empty()
            };
            let plan = plan_set_up(&ana(), &survey).unwrap();
            let expected = left_out.map_or(Outcome::Write, Outcome::LeaveOut);
            assert_eq!(outcome_of(&plan, Item::PullRequestTemplate), expected);
            assert_eq!(outcome_of(&plan, Item::Workflow), expected);
            let forced = SetUpRequest {
                forge: Some(Forge::GitHub),
                ..ana()
            };
            let plan = plan_set_up(&forced, &survey).unwrap();
            assert_eq!(outcome_of(&plan, Item::Workflow), Outcome::Write);
        }
        let kept = Survey {
            origin: None,
            workflow: Presence::File,
            ..empty()
        };
        let plan = plan_set_up(&ana(), &kept).unwrap();
        assert_eq!(outcome_of(&plan, Item::Workflow), Outcome::Keep);
    }

    #[test]
    fn the_git_hook_is_written_only_where_none_is() {
        for (hook, outcome) in [
            (Ok(HookPlan::Create), Outcome::Write),
            (Ok(HookPlan::Unchanged), Outcome::Keep),
            (
                Ok(HookPlan::SetAsideThenCreate),
                Outcome::LeaveOut(LeftOut::GitHookNeedsItsCommand(
                    HookPlan::SetAsideThenCreate,
                )),
            ),
            (
                Err(HookRefusal::EditedSoroeHook),
                Outcome::LeaveOut(LeftOut::GitHookRefused(HookRefusal::EditedSoroeHook)),
            ),
        ] {
            let survey = Survey {
                git_hook: hook,
                ..empty()
            };
            let plan = plan_set_up(&ana(), &survey).unwrap();
            assert_eq!(outcome_of(&plan, Item::GitHook), outcome);
        }
    }

    #[test]
    fn the_git_hook_is_left_out_where_the_configuration_sends_hooks_elsewhere() {
        for hook in [Ok(HookPlan::Create), Ok(HookPlan::Unchanged)] {
            let survey = Survey {
                git_hook: hook,
                git_hooks_of_this_clone: false,
                ..empty()
            };
            let plan = plan_set_up(&ana(), &survey).unwrap();
            assert_eq!(
                outcome_of(&plan, Item::GitHook),
                Outcome::LeaveOut(LeftOut::GitHooksElsewhere)
            );
        }
    }

    #[test]
    fn the_hook_of_a_harness_is_written_where_it_is_used_or_asked_for() {
        let claude = |in_use: bool, settings: HarnessSettings| Survey {
            harnesses: vec![HarnessSurvey {
                harness: Harness::ClaudeCode,
                in_use,
                settings,
            }],
            ..empty()
        };
        let asked = SetUpRequest {
            harnesses: vec![Harness::ClaudeCode],
            ..ana()
        };
        let item = Item::HarnessHook(Harness::ClaudeCode);
        for (request, survey, outcome) in [
            (ana(), claude(true, HarnessSettings::Absent), Outcome::Write),
            (
                asked.clone(),
                claude(false, HarnessSettings::Absent),
                Outcome::Write,
            ),
            (
                ana(),
                claude(false, HarnessSettings::Absent),
                Outcome::LeaveOut(LeftOut::HarnessNotFound),
            ),
            (
                ana(),
                claude(true, HarnessSettings::HoldTheHook),
                Outcome::Keep,
            ),
            (
                ana(),
                claude(true, HarnessSettings::HoldOtherSettings),
                Outcome::LeaveOut(LeftOut::SettingsHoldOtherSettings),
            ),
            (
                asked,
                claude(true, HarnessSettings::Unusable("not JSON".to_string())),
                Outcome::LeaveOut(LeftOut::SettingsUnusable("not JSON".to_string())),
            ),
        ] {
            let plan = plan_set_up(&request, &survey).unwrap();
            assert_eq!(outcome_of(&plan, item), outcome);
        }
    }

    #[test]
    fn the_template_is_the_one_of_this_repository_byte_for_byte() {
        let ours = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../")
                .join(PULL_REQUEST_TEMPLATE_FILE),
        )
        .unwrap();
        assert_eq!(PULL_REQUEST_TEMPLATE_TEXT, ours);
    }

    #[test]
    fn the_harnesses_are_named_as_on_the_command_line() {
        assert_eq!(Harness::parse("claude-code"), Some(Harness::ClaudeCode));
        assert_eq!(Harness::parse("codex"), None);
    }

    #[test]
    fn the_texts_carry_no_comment_and_the_workflow_runs_the_checks() {
        let workflow = workflow_text();
        assert!(
            workflow
                .lines()
                .all(|line| !line.trim_start().starts_with('#'))
        );
        assert!(workflow.contains(&format!("        run: {SOROE_INSTALL}\n")));
        assert!(!workflow.contains(PLACE_OF_THE_INSTALL));
        assert!(AGENTS_TEXT.contains("soroe context <path>"));
        assert!(PULL_REQUEST_TEMPLATE_TEXT.contains("## Choices made alone"));
    }
}
