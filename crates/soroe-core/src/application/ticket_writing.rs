use std::fmt;
use std::path::PathBuf;

use super::{Finding, KnowledgeSource, SourceUnavailable, check};
use crate::domain::{
    Day, Knowledge, NewTicket, StatusChange, StatusEdit, StatusUpdate, TextLine, TicketDraft,
    TicketId, TicketRefusal, TicketStatus,
};

pub trait Clock {
    fn today(&self) -> Result<Day, SourceUnavailable>;
}

pub trait TicketStore {
    type Session<'a>: ExclusiveSession
    where
        Self: 'a;

    fn exclusive_session(&self) -> Result<Self::Session<'_>, WriteFailure>;
}

pub trait ExclusiveSession: KnowledgeSource {
    fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure>;

    fn change_status(&self, ticket: &TicketId, edit: &StatusEdit) -> Result<PathBuf, WriteFailure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteFailure {
    NotStorable(String),
    Unavailable(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketNotWritten {
    KnowledgeHasProblems(Vec<Finding>),
    Refused(TicketRefusal),
    NotStorable(String),
    Unavailable(String),
}

impl fmt::Display for TicketNotWritten {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KnowledgeHasProblems(_) => f.write_str(
                "nothing was written, because soroe writes only into knowledge that holds together",
            ),
            Self::Refused(refusal) => refusal.fmt(f),
            Self::NotStorable(reason) | Self::Unavailable(reason) => f.write_str(reason),
        }
    }
}

impl From<SourceUnavailable> for TicketNotWritten {
    fn from(error: SourceUnavailable) -> Self {
        Self::Unavailable(error.0)
    }
}

impl From<TicketRefusal> for TicketNotWritten {
    fn from(refusal: TicketRefusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<WriteFailure> for TicketNotWritten {
    fn from(failure: WriteFailure) -> Self {
        match failure {
            WriteFailure::NotStorable(reason) => Self::NotStorable(reason),
            WriteFailure::Unavailable(reason) => Self::Unavailable(reason),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    pub id: TicketId,
    pub path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusRecorded {
    AlreadySet {
        id: TicketId,
        status: TicketStatus,
    },
    Written {
        id: TicketId,
        status: TicketStatus,
        path: PathBuf,
    },
}

pub fn open_ticket(
    clock: &impl Clock,
    store: &impl TicketStore,
    draft: TicketDraft,
) -> Result<Created, TicketNotWritten> {
    let today = clock.today()?;
    let session = store.exclusive_session()?;
    let knowledge = sound_knowledge(&session)?;
    let new_ticket = knowledge.open_ticket(draft, today)?;
    let path = session.create(&new_ticket)?;
    Ok(Created {
        id: new_ticket.ticket.id,
        path,
    })
}

pub fn change_ticket_status(
    store: &impl TicketStore,
    id: &TicketId,
    status: TicketStatus,
    reason: Option<TextLine>,
) -> Result<StatusRecorded, TicketNotWritten> {
    let change = StatusChange::new(status, reason)?;
    let session = store.exclusive_session()?;
    let knowledge = sound_knowledge(&session)?;
    match knowledge.update_ticket_status(id, change)? {
        StatusUpdate::AlreadySet => Ok(StatusRecorded::AlreadySet {
            id: id.clone(),
            status,
        }),
        StatusUpdate::ToRecord(edit) => {
            let path = session.change_status(id, &edit)?;
            Ok(StatusRecorded::Written {
                id: id.clone(),
                status,
                path,
            })
        }
    }
}

fn sound_knowledge(source: &impl KnowledgeSource) -> Result<Knowledge, TicketNotWritten> {
    let report = check(source)?;
    if !report.is_clean() {
        return Err(TicketNotWritten::KnowledgeHasProblems(report.findings));
    }
    Ok(report.knowledge)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::application::Reading;
    use crate::domain::TicketText;
    use crate::domain::{AtLeastOne, Scope, ScopeId, Ticket};

    struct FixedDay;

    impl Clock for FixedDay {
        fn today(&self) -> Result<Day, SourceUnavailable> {
            Ok(Day::parse("2026-12-21").unwrap())
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Began,
        Read,
        Created(Box<NewTicket>),
        Changed(TicketId, StatusEdit),
        Ended,
    }

    struct Journal {
        reading: Reading,
        busy: bool,
        steps: RefCell<Vec<Step>>,
    }

    impl Journal {
        fn over(reading: Reading) -> Self {
            Self {
                reading,
                busy: false,
                steps: RefCell::default(),
            }
        }

        fn busy() -> Self {
            Self {
                busy: true,
                ..Self::over(sound_reading())
            }
        }

        fn steps(&self) -> Vec<Step> {
            self.steps.borrow().clone()
        }

        fn note(&self, step: Step) {
            self.steps.borrow_mut().push(step);
        }

        fn wrote_nothing(&self) -> bool {
            self.steps
                .borrow()
                .iter()
                .all(|step| !matches!(step, Step::Created(_) | Step::Changed(..)))
        }
    }

    struct Held<'a>(&'a Journal);

    impl Drop for Held<'_> {
        fn drop(&mut self) {
            self.0.note(Step::Ended);
        }
    }

    impl TicketStore for Journal {
        type Session<'a> = Held<'a>;

        fn exclusive_session(&self) -> Result<Held<'_>, WriteFailure> {
            if self.busy {
                return Err(WriteFailure::Unavailable(
                    "another soroe process is writing".to_string(),
                ));
            }
            self.note(Step::Began);
            Ok(Held(self))
        }
    }

    impl KnowledgeSource for Held<'_> {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            self.0.note(Step::Read);
            Ok(self.0.reading.clone())
        }
    }

    impl ExclusiveSession for Held<'_> {
        fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
            self.0.note(Step::Created(Box::new(ticket.clone())));
            Ok(PathBuf::from(format!("tickets/{}.md", ticket.ticket.id)))
        }

        fn change_status(
            &self,
            ticket: &TicketId,
            edit: &StatusEdit,
        ) -> Result<PathBuf, WriteFailure> {
            self.0.note(Step::Changed(ticket.clone(), edit.clone()));
            Ok(PathBuf::from(format!("tickets/{ticket}.md")))
        }
    }

    fn line(text: &str) -> TextLine {
        TextLine::parse(text).unwrap()
    }

    fn sound_reading() -> Reading {
        let mut reading = Reading::default();
        reading
            .knowledge
            .add_scope(Scope {
                id: ScopeId::parse("cross-cutting").unwrap(),
                title: "Cross-cutting".to_string(),
                owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                    .unwrap(),
                paths: AtLeastOne::from_vec(vec![crate::domain::PathPattern::parse("**").unwrap()])
                    .unwrap(),
                inherits: None,
            })
            .unwrap();
        reading
            .knowledge
            .add_ticket(Ticket {
                id: TicketId::parse("T-0003").unwrap(),
                title: "Earlier work".to_string(),
                status: TicketStatus::Todo,
                scope: ScopeId::parse("cross-cutting").unwrap(),
                date: Day::parse("2026-12-20").unwrap(),
                decisions: Vec::new(),
                after: Vec::new(),
                abandoned_for: Vec::new(),
                text: TicketText::default(),
            })
            .unwrap();
        reading
    }

    fn broken_reading() -> Reading {
        let mut reading = sound_reading();
        reading.findings.push(Finding {
            path: PathBuf::from("docs/decisions/notes.txt"),
            line: 1,
            message: "only Markdown knowledge files belong in this directory".to_string(),
        });
        reading
    }

    fn with_an_abandoned_ticket() -> Reading {
        let mut reading = sound_reading();
        reading
            .knowledge
            .add_ticket(Ticket {
                id: TicketId::parse("T-0004").unwrap(),
                title: "Abandoned work".to_string(),
                status: TicketStatus::Abandoned,
                scope: ScopeId::parse("cross-cutting").unwrap(),
                date: Day::parse("2026-12-20").unwrap(),
                decisions: Vec::new(),
                after: Vec::new(),
                abandoned_for: vec![line("Superseded.")],
                text: TicketText::default(),
            })
            .unwrap();
        reading
    }

    fn draft(scope: &str) -> TicketDraft {
        TicketDraft {
            title: line("Write tickets"),
            scope: ScopeId::parse(scope).unwrap(),
            goal: line("Let soroe write them."),
            done_when: AtLeastOne::from_vec(vec![line("It writes them.")]).unwrap(),
            decisions: Vec::new(),
            after: Vec::new(),
        }
    }

    fn earlier() -> TicketId {
        TicketId::parse("T-0003").unwrap()
    }

    fn abandoned() -> TicketId {
        TicketId::parse("T-0004").unwrap()
    }

    #[test]
    fn a_new_ticket_is_read_decided_and_written_in_one_session() {
        let store = Journal::over(sound_reading());

        let created = open_ticket(&FixedDay, &store, draft("cross-cutting"));

        assert_eq!(
            created,
            Ok(Created {
                id: TicketId::parse("T-0004").unwrap(),
                path: PathBuf::from("tickets/T-0004.md"),
            })
        );
        let steps = store.steps();
        assert_eq!(steps.len(), 4, "{steps:?}");
        assert_eq!(steps[..2], [Step::Began, Step::Read]);
        let Step::Created(written) = &steps[2] else {
            panic!("not a creation: {steps:?}");
        };
        assert_eq!(written.ticket.id.as_str(), "T-0004");
        assert_eq!(written.ticket.date.to_string(), "2026-12-21");
        assert_eq!(steps[3], Step::Ended);
    }

    #[test]
    fn a_status_change_is_read_decided_and_written_in_one_session() {
        let store = Journal::over(sound_reading());

        let changed = change_ticket_status(
            &store,
            &earlier(),
            TicketStatus::Abandoned,
            Some(line("Superseded.")),
        );

        assert!(matches!(changed, Ok(StatusRecorded::Written { .. })));
        assert_eq!(
            store.steps(),
            [
                Step::Began,
                Step::Read,
                Step::Changed(
                    earlier(),
                    StatusEdit {
                        status: TicketStatus::Abandoned,
                        reason_to_add: Some(line("Superseded.")),
                    }
                ),
                Step::Ended,
            ]
        );
    }

    #[test]
    fn a_store_that_cannot_open_a_session_is_not_read_and_nothing_is_written() {
        let store = Journal::busy();

        let created = open_ticket(&FixedDay, &store, draft("cross-cutting"));
        let changed = change_ticket_status(&store, &earlier(), TicketStatus::Done, None);

        let busy = TicketNotWritten::Unavailable("another soroe process is writing".to_string());
        assert_eq!(created, Err(busy.clone()));
        assert_eq!(changed, Err(busy));
        assert!(store.steps().is_empty());
    }

    #[test]
    fn a_refused_ticket_is_not_written() {
        let store = Journal::over(sound_reading());

        let created = open_ticket(&FixedDay, &store, draft("invoicing"));

        assert!(matches!(
            created,
            Err(TicketNotWritten::Refused(TicketRefusal::BreaksRules(_)))
        ));
        assert_eq!(store.steps(), [Step::Began, Step::Read, Step::Ended]);
    }

    #[test]
    fn nothing_is_written_into_knowledge_that_has_problems() {
        let store = Journal::over(broken_reading());

        let created = open_ticket(&FixedDay, &store, draft("cross-cutting"));
        let changed = change_ticket_status(&store, &earlier(), TicketStatus::Done, None);

        assert!(matches!(
            created,
            Err(TicketNotWritten::KnowledgeHasProblems(_))
        ));
        assert!(matches!(
            changed,
            Err(TicketNotWritten::KnowledgeHasProblems(_))
        ));
        assert_eq!(
            store.steps(),
            [
                Step::Began,
                Step::Read,
                Step::Ended,
                Step::Began,
                Step::Read,
                Step::Ended
            ]
        );
    }

    #[test]
    fn abandoning_without_a_reason_is_refused_before_anything_is_read() {
        let store = Journal::over(sound_reading());

        let changed = change_ticket_status(&store, &earlier(), TicketStatus::Abandoned, None);

        assert_eq!(
            changed,
            Err(TicketNotWritten::Refused(
                TicketRefusal::AbandonedWithoutReason
            ))
        );
        assert!(store.steps().is_empty());
    }

    #[test]
    fn an_abandoned_ticket_read_in_the_session_is_not_moved() {
        let store = Journal::over(with_an_abandoned_ticket());

        let changed = change_ticket_status(&store, &abandoned(), TicketStatus::Done, None);

        assert_eq!(
            changed,
            Err(TicketNotWritten::Refused(
                TicketRefusal::AbandonedStaysAbandoned(abandoned())
            ))
        );
        assert_eq!(store.steps(), [Step::Began, Step::Read, Step::Ended]);
    }

    #[test]
    fn a_reason_already_kept_writes_nothing() {
        let store = Journal::over(with_an_abandoned_ticket());

        let changed = change_ticket_status(
            &store,
            &abandoned(),
            TicketStatus::Abandoned,
            Some(line("Superseded.")),
        );

        assert!(matches!(changed, Ok(StatusRecorded::AlreadySet { .. })));
        assert!(store.wrote_nothing());
        assert_eq!(store.steps(), [Step::Began, Step::Read, Step::Ended]);
    }

    #[test]
    fn the_status_a_ticket_already_has_writes_nothing() {
        let store = Journal::over(sound_reading());

        let changed = change_ticket_status(&store, &earlier(), TicketStatus::Todo, None);

        assert!(matches!(changed, Ok(StatusRecorded::AlreadySet { .. })));
        assert!(store.wrote_nothing());
    }
}
