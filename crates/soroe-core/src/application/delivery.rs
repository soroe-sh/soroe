use std::fmt;
use std::path::{Path, PathBuf};

use super::check::sound_knowledge;
use super::{Finding, KnowledgeSource, NoAnswer, SourceUnavailable};
use crate::domain::{Delivery, DeliveryRecord, Recipient, RepositoryPath, Shown};

pub trait Workspace {
    type Source: KnowledgeSource;

    fn locate(&self, file: &str) -> Option<Located<Self::Source>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located<S> {
    pub knowledge: S,
    pub path: RepositoryPath,
    pub repository: RepositoryRoot,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RepositoryRoot(PathBuf);

impl RepositoryRoot {
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self(root.into())
    }

    pub(crate) fn as_path(&self) -> &Path {
        &self.0
    }
}

pub trait SessionMemory {
    type Held<'a>: HeldRecord
    where
        Self: 'a;

    fn hold(
        &self,
        recipient: &Recipient,
        repository: &RepositoryRoot,
    ) -> Result<Self::Held<'_>, MemoryUnavailable>;

    fn forget(&self, recipient: &Recipient) -> Result<(), MemoryUnavailable>;
}

pub trait HeldRecord {
    fn recall(&mut self) -> DeliveryRecord;

    fn keep(&mut self, record: &DeliveryRecord) -> Result<(), MemoryUnavailable>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryUnavailable(pub String);

impl fmt::Display for MemoryUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Decisions(Delivery),
    KnowledgeHasProblems {
        path: RepositoryPath,
        findings: Vec<Finding>,
    },
    KnowledgeUnavailable {
        path: RepositoryPath,
        error: SourceUnavailable,
    },
}

pub struct Briefing<H> {
    pub news: Option<News>,
    pub forgetful: Option<MemoryUnavailable>,
    pending: Option<PendingRecord<H>>,
}

struct PendingRecord<H> {
    held: H,
    recalled: DeliveryRecord,
    record: DeliveryRecord,
}

impl<H> Briefing<H> {
    pub fn silent() -> Self {
        Self {
            news: None,
            forgetful: None,
            pending: None,
        }
    }
}

impl<H: HeldRecord> Briefing<H> {
    pub fn shown(self, shown: &Shown) -> Result<(), MemoryUnavailable> {
        let Some(mut pending) = self.pending else {
            return Ok(());
        };
        if let Some(News::Decisions(delivery)) = &self.news {
            pending.record.receive(delivery, shown);
        }
        if pending.record == pending.recalled {
            return Ok(());
        }
        pending.held.keep(&pending.record)
    }
}

pub fn brief_on_edit<'m, M: SessionMemory>(
    workspace: &impl Workspace,
    memory: &'m M,
    recipient: Option<&Recipient>,
    file: &str,
) -> Briefing<M::Held<'m>> {
    let Some(located) = workspace.locate(file) else {
        return Briefing::silent();
    };
    let answer = sound_knowledge(&located.knowledge);
    let held = match recipient {
        Some(recipient) => memory.hold(recipient, &located.repository),
        None => Err(MemoryUnavailable(
            "the harness gave no session id that soroe can keep".to_string(),
        )),
    };
    let (mut held, forgetful) = match held {
        Ok(held) => (Some(held), None),
        Err(unavailable) => (None, Some(unavailable)),
    };
    let recalled = held.as_mut().map(HeldRecord::recall).unwrap_or_default();
    let mut record = recalled.clone();
    let news = match answer {
        Ok(knowledge) => {
            record.knowledge_answered();
            let delivery = record.pending(&knowledge, &located.path);
            (!delivery.brings_nothing_new()).then_some(News::Decisions(delivery))
        }
        Err(NoAnswer::KnowledgeHasProblems(findings)) => {
            record
                .report_problems()
                .then_some(News::KnowledgeHasProblems {
                    path: located.path,
                    findings,
                })
        }
        Err(NoAnswer::Unavailable(error)) => {
            record
                .report_problems()
                .then_some(News::KnowledgeUnavailable {
                    path: located.path,
                    error,
                })
        }
    };
    Briefing {
        news,
        forgetful,
        pending: held.map(|held| PendingRecord {
            held,
            recalled,
            record,
        }),
    }
}

pub fn forget_deliveries(
    memory: &impl SessionMemory,
    recipient: &Recipient,
) -> Result<(), MemoryUnavailable> {
    memory.forget(recipient)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::application::Reading;
    use crate::domain::{
        AgentId, AtLeastOne, Day, Decision, DecisionId, DecisionText, Form, Origin, PathPattern,
        Scope, ScopeId, SessionId, Status,
    };

    #[derive(Clone)]
    struct InMemory(Result<Reading, SourceUnavailable>);

    impl KnowledgeSource for InMemory {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            self.0.clone()
        }
    }

    struct Repositories(Vec<(&'static str, InMemory)>);

    impl Workspace for Repositories {
        type Source = InMemory;

        fn locate(&self, file: &str) -> Option<Located<InMemory>> {
            self.0.iter().find_map(|(root, knowledge)| {
                let relative = file.strip_prefix(root)?.strip_prefix('/')?;
                Some(Located {
                    knowledge: knowledge.clone(),
                    path: RepositoryPath::parse(relative).ok()?,
                    repository: RepositoryRoot::at(*root),
                })
            })
        }
    }

    type Records = BTreeMap<(Recipient, RepositoryRoot), DeliveryRecord>;

    #[derive(Default)]
    struct Memory {
        records: RefCell<Records>,
        broken: bool,
    }

    struct Held<'a> {
        memory: &'a Memory,
        key: (Recipient, RepositoryRoot),
    }

    impl SessionMemory for Memory {
        type Held<'a> = Held<'a>;

        fn hold(
            &self,
            recipient: &Recipient,
            repository: &RepositoryRoot,
        ) -> Result<Held<'_>, MemoryUnavailable> {
            if self.broken {
                return Err(MemoryUnavailable("the memory is gone".to_string()));
            }
            Ok(Held {
                memory: self,
                key: (recipient.clone(), repository.clone()),
            })
        }

        fn forget(&self, recipient: &Recipient) -> Result<(), MemoryUnavailable> {
            self.records
                .borrow_mut()
                .retain(|(kept, _), _| kept != recipient);
            Ok(())
        }
    }

    impl HeldRecord for Held<'_> {
        fn recall(&mut self) -> DeliveryRecord {
            self.memory
                .records
                .borrow()
                .get(&self.key)
                .cloned()
                .unwrap_or_default()
        }

        fn keep(&mut self, record: &DeliveryRecord) -> Result<(), MemoryUnavailable> {
            self.memory
                .records
                .borrow_mut()
                .insert(self.key.clone(), record.clone());
            Ok(())
        }
    }

    fn scope(id: &str, pattern: &str, inherits: Option<&str>) -> Scope {
        Scope {
            id: ScopeId::parse(id).unwrap(),
            title: id.to_string(),
            owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                .unwrap(),
            paths: AtLeastOne::from_vec(vec![PathPattern::parse(pattern).unwrap()]).unwrap(),
            inherits: inherits.map(|parent| ScopeId::parse(parent).unwrap()),
        }
    }

    fn decision(id: &str, scope: &str) -> Decision {
        Decision {
            id: DecisionId::parse(id).unwrap(),
            title: id.to_string(),
            status: Status::Accepted,
            scope: ScopeId::parse(scope).unwrap(),
            origin: Origin::Stated,
            date: Day::parse("2026-12-21").unwrap(),
            amended: None,
            replaces: Vec::new(),
            text: DecisionText::default(),
        }
    }

    fn reading() -> Reading {
        let mut reading = Reading::default();
        reading
            .knowledge
            .add_scope(scope("cross-cutting", "**", None))
            .unwrap();
        reading
            .knowledge
            .add_scope(scope("billing", "src/billing/**", Some("cross-cutting")))
            .unwrap();
        reading
            .knowledge
            .add_decision(decision("D-0001", "cross-cutting"))
            .unwrap();
        reading
            .knowledge
            .add_decision(decision("D-0002", "billing"))
            .unwrap();
        reading
    }

    fn workspace(knowledge: Result<Reading, SourceUnavailable>) -> Repositories {
        Repositories(vec![("/work/repo", InMemory(knowledge))])
    }

    fn main_agent(session: &str) -> Recipient {
        Recipient::main_agent_of(SessionId::parse(session).unwrap())
    }

    fn subagent(session: &str, agent: &str) -> Recipient {
        Recipient::subagent(
            SessionId::parse(session).unwrap(),
            AgentId::parse(agent).unwrap(),
        )
    }

    fn offered<H>(briefing: &Briefing<H>) -> Vec<String> {
        match &briefing.news {
            Some(News::Decisions(delivery)) => delivery
                .decisions
                .iter()
                .map(|delivered| delivered.decision.id.to_string())
                .collect(),
            _ => Vec::new(),
        }
    }

    fn all_in_full<H>(briefing: &Briefing<H>) -> Shown {
        let mut shown = Shown::nothing();
        if let Some(News::Decisions(delivery)) = &briefing.news {
            for delivered in &delivery.decisions {
                shown.note(&delivered.decision.id, Form::InFull);
            }
        }
        shown
    }

    fn edit(
        workspace: &Repositories,
        memory: &Memory,
        recipient: &Recipient,
        file: &str,
    ) -> Vec<String> {
        let briefing = brief_on_edit(workspace, memory, Some(recipient), file);
        let offered = offered(&briefing);
        let shown = all_in_full(&briefing);
        briefing.shown(&shown).unwrap();
        offered
    }

    #[test]
    fn an_edit_brings_the_decisions_in_force_once_per_session() {
        let workspace = workspace(Ok(reading()));
        let memory = Memory::default();
        let s1 = main_agent("s1");
        assert_eq!(
            edit(&workspace, &memory, &s1, "/work/repo/src/a.rs"),
            ["D-0001"]
        );
        assert!(edit(&workspace, &memory, &s1, "/work/repo/src/b.rs").is_empty());
        assert_eq!(
            edit(&workspace, &memory, &s1, "/work/repo/src/billing/a.rs"),
            ["D-0002"]
        );
        assert_eq!(
            edit(
                &workspace,
                &memory,
                &main_agent("s2"),
                "/work/repo/src/a.rs"
            ),
            ["D-0001"]
        );
    }

    #[test]
    fn nothing_is_given_until_the_surface_says_what_it_showed() {
        let workspace = workspace(Ok(reading()));
        let memory = Memory::default();
        let s1 = main_agent("s1");
        let unconfirmed = brief_on_edit(&workspace, &memory, Some(&s1), "/work/repo/src/a.rs");
        assert_eq!(offered(&unconfirmed), ["D-0001"]);
        drop(unconfirmed);
        let announced = brief_on_edit(&workspace, &memory, Some(&s1), "/work/repo/src/a.rs");
        assert_eq!(offered(&announced), ["D-0001"]);
        let mut shown = Shown::nothing();
        shown.note(
            &DecisionId::parse("D-0001").unwrap(),
            Form::AnnouncedForLater,
        );
        announced.shown(&shown).unwrap();
        assert_eq!(
            edit(&workspace, &memory, &s1, "/work/repo/src/a.rs"),
            ["D-0001"]
        );
        assert!(edit(&workspace, &memory, &s1, "/work/repo/src/a.rs").is_empty());
    }

    #[test]
    fn two_repositories_that_share_ids_are_remembered_apart() {
        let workspace = Repositories(vec![
            ("/work/one", InMemory(Ok(reading()))),
            ("/work/two", InMemory(Ok(reading()))),
        ]);
        let memory = Memory::default();
        let s1 = main_agent("s1");
        assert_eq!(
            edit(&workspace, &memory, &s1, "/work/one/src/a.rs"),
            ["D-0001"]
        );
        assert_eq!(
            edit(&workspace, &memory, &s1, "/work/two/src/a.rs"),
            ["D-0001"]
        );
        assert!(edit(&workspace, &memory, &s1, "/work/two/src/b.rs").is_empty());
    }

    #[test]
    fn a_subagent_is_given_the_decisions_itself() {
        let workspace = workspace(Ok(reading()));
        let memory = Memory::default();
        assert_eq!(
            edit(
                &workspace,
                &memory,
                &main_agent("s1"),
                "/work/repo/src/a.rs"
            ),
            ["D-0001"]
        );
        assert_eq!(
            edit(
                &workspace,
                &memory,
                &subagent("s1", "agent-1"),
                "/work/repo/src/a.rs"
            ),
            ["D-0001"]
        );
        assert!(
            edit(
                &workspace,
                &memory,
                &subagent("s1", "agent-1"),
                "/work/repo/src/a.rs"
            )
            .is_empty()
        );
    }

    #[test]
    fn forgetting_the_main_agent_forgets_every_repository_and_no_subagent() {
        let workspace = Repositories(vec![
            ("/work/one", InMemory(Ok(reading()))),
            ("/work/two", InMemory(Ok(reading()))),
        ]);
        let memory = Memory::default();
        let main = main_agent("s1");
        let sub = subagent("s1", "agent-1");
        for file in ["/work/one/src/a.rs", "/work/two/src/a.rs"] {
            edit(&workspace, &memory, &main, file);
            edit(&workspace, &memory, &sub, file);
        }
        forget_deliveries(&memory, &main).unwrap();
        for file in ["/work/one/src/a.rs", "/work/two/src/a.rs"] {
            assert_eq!(edit(&workspace, &memory, &main, file), ["D-0001"]);
            assert!(edit(&workspace, &memory, &sub, file).is_empty());
        }
    }

    #[test]
    fn a_file_outside_every_repository_brings_nothing_and_touches_no_memory() {
        let memory = Memory::default();
        let briefing = brief_on_edit(
            &workspace(Ok(reading())),
            &memory,
            Some(&main_agent("s1")),
            "/elsewhere/a.rs",
        );
        assert_eq!(briefing.news, None);
        assert_eq!(briefing.forgetful, None);
        assert!(memory.records.borrow().is_empty());
    }

    #[test]
    fn without_a_memory_every_edit_brings_the_decisions_and_says_why() {
        let workspace = workspace(Ok(reading()));
        let memory = Memory {
            broken: true,
            ..Memory::default()
        };
        for _ in 0..2 {
            let briefing = brief_on_edit(
                &workspace,
                &memory,
                Some(&main_agent("s1")),
                "/work/repo/src/a.rs",
            );
            assert_eq!(offered(&briefing), ["D-0001"]);
            assert_eq!(
                briefing.forgetful,
                Some(MemoryUnavailable("the memory is gone".to_string()))
            );
            let shown = all_in_full(&briefing);
            assert_eq!(briefing.shown(&shown), Ok(()));
        }
        let anonymous = brief_on_edit(&workspace, &memory, None, "/work/repo/src/a.rs");
        assert_eq!(offered(&anonymous), ["D-0001"]);
        assert!(anonymous.forgetful.is_some());
    }

    #[test]
    fn knowledge_with_problems_is_reported_once_per_session() {
        let mut broken = reading();
        let finding = Finding {
            path: PathBuf::from("docs/scopes/billing.md"),
            line: 3,
            message: "unknown key `owner`".to_string(),
        };
        broken.findings.push(finding.clone());
        let workspace = workspace(Ok(broken));
        let memory = Memory::default();
        let s1 = main_agent("s1");
        let first = brief_on_edit(&workspace, &memory, Some(&s1), "/work/repo/src/a.rs");
        assert_eq!(
            first.news,
            Some(News::KnowledgeHasProblems {
                path: RepositoryPath::parse("src/a.rs").unwrap(),
                findings: vec![finding]
            })
        );
        first.shown(&Shown::nothing()).unwrap();
        let again = brief_on_edit(&workspace, &memory, Some(&s1), "/work/repo/src/a.rs");
        assert_eq!(again.news, None);
    }

    #[test]
    fn problems_not_written_are_reported_again() {
        let mut broken = reading();
        broken.findings.push(Finding {
            path: PathBuf::from("docs/scopes/billing.md"),
            line: 3,
            message: "unknown key `owner`".to_string(),
        });
        let workspace = workspace(Ok(broken));
        let memory = Memory::default();
        let s1 = main_agent("s1");
        drop(brief_on_edit(
            &workspace,
            &memory,
            Some(&s1),
            "/work/repo/src/a.rs",
        ));
        let again = brief_on_edit(&workspace, &memory, Some(&s1), "/work/repo/src/a.rs");
        assert!(again.news.is_some());
    }

    #[test]
    fn unreadable_knowledge_is_reported_once_and_decisions_follow_once_it_reads_again() {
        let memory = Memory::default();
        let s1 = main_agent("s1");
        let unreadable = workspace(Err(SourceUnavailable("the disk is gone".to_string())));
        let first = brief_on_edit(&unreadable, &memory, Some(&s1), "/work/repo/src/a.rs");
        assert!(matches!(
            first.news,
            Some(News::KnowledgeUnavailable { .. })
        ));
        first.shown(&Shown::nothing()).unwrap();
        let again = brief_on_edit(&unreadable, &memory, Some(&s1), "/work/repo/src/a.rs");
        assert_eq!(again.news, None);
        drop(again);
        let readable = workspace(Ok(reading()));
        assert_eq!(
            edit(&readable, &memory, &s1, "/work/repo/src/a.rs"),
            ["D-0001"]
        );
    }
}
