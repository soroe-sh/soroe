use std::fmt;

use super::check::sound_knowledge;
use super::{Finding, KnowledgeSource, NoAnswer, SourceUnavailable};
use crate::domain::{Delivery, DeliveryRecord, RepositoryPath, SessionId};

pub trait Workspace {
    type Source: KnowledgeSource;

    fn locate(&self, file: &str) -> Option<Located<Self::Source>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located<S> {
    pub knowledge: S,
    pub path: RepositoryPath,
}

pub trait SessionMemory {
    type Held<'a>: HeldRecord
    where
        Self: 'a;

    fn hold(&self, session: &SessionId) -> Result<Self::Held<'_>, MemoryUnavailable>;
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

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Briefing {
    pub news: Option<News>,
    pub forgetful: Option<MemoryUnavailable>,
}

pub fn brief_on_edit(
    workspace: &impl Workspace,
    memory: &impl SessionMemory,
    session: Option<&SessionId>,
    file: &str,
) -> Briefing {
    let Some(located) = workspace.locate(file) else {
        return Briefing::default();
    };
    let answer =
        sound_knowledge(&located.knowledge).map(|knowledge| knowledge.context_of(&located.path));
    let mut held = match session {
        Some(session) => memory.hold(session),
        None => Err(MemoryUnavailable(
            "the harness gave no session id that soroe can keep".to_string(),
        )),
    };
    let recalled = held.as_mut().map(|held| held.recall()).unwrap_or_default();
    let mut record = recalled.clone();
    let news = match answer {
        Ok(context) => {
            let delivery = record.hand_over(&context);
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
    let forgetful = match held {
        Ok(mut held) if record != recalled => held.keep(&record).err(),
        Ok(_) => None,
        Err(unavailable) => Some(unavailable),
    };
    Briefing { news, forgetful }
}

pub fn forget_deliveries(
    memory: &impl SessionMemory,
    session: &SessionId,
) -> Result<(), MemoryUnavailable> {
    memory.hold(session)?.keep(&DeliveryRecord::default())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::application::Reading;
    use crate::domain::{
        AtLeastOne, Day, Decision, DecisionId, DecisionText, Origin, PathPattern, Scope, ScopeId,
        Status,
    };

    #[derive(Clone)]
    struct InMemory(Result<Reading, SourceUnavailable>);

    impl KnowledgeSource for InMemory {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            self.0.clone()
        }
    }

    struct OneRepository {
        root: &'static str,
        knowledge: InMemory,
    }

    impl Workspace for OneRepository {
        type Source = InMemory;

        fn locate(&self, file: &str) -> Option<Located<InMemory>> {
            let relative = file.strip_prefix(self.root)?.strip_prefix('/')?;
            Some(Located {
                knowledge: self.knowledge.clone(),
                path: RepositoryPath::parse(relative).ok()?,
            })
        }
    }

    #[derive(Default)]
    struct Memory {
        records: RefCell<BTreeMap<SessionId, DeliveryRecord>>,
        broken: bool,
    }

    struct Held<'a> {
        memory: &'a Memory,
        session: SessionId,
    }

    impl SessionMemory for Memory {
        type Held<'a> = Held<'a>;

        fn hold(&self, session: &SessionId) -> Result<Held<'_>, MemoryUnavailable> {
            if self.broken {
                return Err(MemoryUnavailable("the memory is gone".to_string()));
            }
            Ok(Held {
                memory: self,
                session: session.clone(),
            })
        }
    }

    impl HeldRecord for Held<'_> {
        fn recall(&mut self) -> DeliveryRecord {
            self.memory
                .records
                .borrow()
                .get(&self.session)
                .cloned()
                .unwrap_or_default()
        }

        fn keep(&mut self, record: &DeliveryRecord) -> Result<(), MemoryUnavailable> {
            self.memory
                .records
                .borrow_mut()
                .insert(self.session.clone(), record.clone());
            Ok(())
        }
    }

    fn scope(id: &str, pattern: &str, inherits: Option<&str>) -> Scope {
        Scope {
            id: ScopeId::parse(id).unwrap(),
            title: id.to_string(),
            owners: AtLeastOne::from_vec(vec!["ana".to_string()]).unwrap(),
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

    fn workspace(knowledge: Result<Reading, SourceUnavailable>) -> OneRepository {
        OneRepository {
            root: "/work/repo",
            knowledge: InMemory(knowledge),
        }
    }

    fn session(text: &str) -> SessionId {
        SessionId::parse(text).unwrap()
    }

    fn delivered(briefing: &Briefing) -> Vec<&str> {
        match &briefing.news {
            Some(News::Decisions(delivery)) => delivery
                .decisions
                .iter()
                .map(|delivered| delivered.decision.id.as_str())
                .collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn an_edit_brings_the_decisions_in_force_once_per_session() {
        let workspace = workspace(Ok(reading()));
        let memory = Memory::default();
        let first = brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        assert_eq!(delivered(&first), ["D-0001"]);
        assert_eq!(first.forgetful, None);
        let again = brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/b.rs",
        );
        assert_eq!(again, Briefing::default());
        let other_scope = brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/billing/a.rs",
        );
        assert_eq!(delivered(&other_scope), ["D-0002"]);
        let other_session = brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s2")),
            "/work/repo/src/a.rs",
        );
        assert_eq!(delivered(&other_session), ["D-0001"]);
    }

    #[test]
    fn forgetting_a_session_makes_the_next_edit_bring_the_decisions_again() {
        let workspace = workspace(Ok(reading()));
        let memory = Memory::default();
        brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        forget_deliveries(&memory, &session("s1")).unwrap();
        let after = brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        assert_eq!(delivered(&after), ["D-0001"]);
    }

    #[test]
    fn a_file_outside_every_repository_brings_nothing_and_touches_no_memory() {
        let memory = Memory::default();
        let briefing = brief_on_edit(
            &workspace(Ok(reading())),
            &memory,
            Some(&session("s1")),
            "/elsewhere/a.rs",
        );
        assert_eq!(briefing, Briefing::default());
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
                Some(&session("s1")),
                "/work/repo/src/a.rs",
            );
            assert_eq!(delivered(&briefing), ["D-0001"]);
            assert_eq!(
                briefing.forgetful,
                Some(MemoryUnavailable("the memory is gone".to_string()))
            );
        }
        let anonymous = brief_on_edit(&workspace, &memory, None, "/work/repo/src/a.rs");
        assert_eq!(delivered(&anonymous), ["D-0001"]);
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
        let first = brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        assert_eq!(
            first.news,
            Some(News::KnowledgeHasProblems {
                path: RepositoryPath::parse("src/a.rs").unwrap(),
                findings: vec![finding]
            })
        );
        let again = brief_on_edit(
            &workspace,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        assert_eq!(again, Briefing::default());
    }

    #[test]
    fn unreadable_knowledge_is_reported_once_and_decisions_follow_once_it_reads_again() {
        let memory = Memory::default();
        let unreadable = workspace(Err(SourceUnavailable("the disk is gone".to_string())));
        let first = brief_on_edit(
            &unreadable,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        assert!(matches!(
            first.news,
            Some(News::KnowledgeUnavailable { .. })
        ));
        let again = brief_on_edit(
            &unreadable,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        assert_eq!(again.news, None);
        let readable = workspace(Ok(reading()));
        let after = brief_on_edit(
            &readable,
            &memory,
            Some(&session("s1")),
            "/work/repo/src/a.rs",
        );
        assert_eq!(delivered(&after), ["D-0001"]);
    }
}
