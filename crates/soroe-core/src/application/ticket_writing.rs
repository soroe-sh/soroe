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

pub trait TicketWriter {
    fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure>;

    fn change_status(&self, ticket: &TicketId, edit: &StatusEdit) -> Result<PathBuf, WriteFailure>;
}

const ATTEMPTS_TO_TAKE_A_NUMBER: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteFailure {
    NumberTaken(TicketId),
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
            WriteFailure::NumberTaken(id) => Self::Unavailable(format!(
                "another writer took {id} while soroe was writing it"
            )),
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
    source: &impl KnowledgeSource,
    clock: &impl Clock,
    writer: &impl TicketWriter,
    draft: TicketDraft,
) -> Result<Created, TicketNotWritten> {
    let today = clock.today()?;
    for _ in 0..ATTEMPTS_TO_TAKE_A_NUMBER {
        let knowledge = sound_knowledge(source)?;
        let new_ticket = knowledge.open_ticket(draft.clone(), today.clone())?;
        match writer.create(&new_ticket) {
            Ok(path) => {
                return Ok(Created {
                    id: new_ticket.ticket.id,
                    path,
                });
            }
            Err(WriteFailure::NumberTaken(_)) => {}
            Err(failure) => return Err(failure.into()),
        }
    }
    Err(TicketNotWritten::Unavailable(format!(
        "another writer took the number soroe chose each of the {ATTEMPTS_TO_TAKE_A_NUMBER} times it tried, so nothing was written: try again"
    )))
}

pub fn change_ticket_status(
    source: &impl KnowledgeSource,
    writer: &impl TicketWriter,
    id: &TicketId,
    status: TicketStatus,
    reason: Option<TextLine>,
) -> Result<StatusRecorded, TicketNotWritten> {
    let change = StatusChange::new(status, reason)?;
    let knowledge = sound_knowledge(source)?;
    match knowledge.update_ticket_status(id, change)? {
        StatusUpdate::AlreadySet => Ok(StatusRecorded::AlreadySet {
            id: id.clone(),
            status,
        }),
        StatusUpdate::ToRecord(edit) => {
            let path = writer.change_status(id, &edit)?;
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
    use std::cell::{Cell, RefCell};

    use super::*;
    use crate::application::Reading;
    use crate::domain::{AtLeastOne, Scope, ScopeId, Ticket};

    struct InMemory(Reading);

    impl KnowledgeSource for InMemory {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    struct FixedDay;

    impl Clock for FixedDay {
        fn today(&self) -> Result<Day, SourceUnavailable> {
            Ok(Day::parse("2026-12-21").unwrap())
        }
    }

    #[derive(Default)]
    struct Recorder {
        created: RefCell<Vec<NewTicket>>,
        changed: RefCell<Vec<(TicketId, StatusEdit)>>,
    }

    impl Recorder {
        fn wrote_nothing(&self) -> bool {
            self.created.borrow().is_empty() && self.changed.borrow().is_empty()
        }
    }

    impl TicketWriter for Recorder {
        fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
            self.created.borrow_mut().push(ticket.clone());
            Ok(PathBuf::from(format!("tickets/{}.md", ticket.ticket.id)))
        }

        fn change_status(
            &self,
            ticket: &TicketId,
            edit: &StatusEdit,
        ) -> Result<PathBuf, WriteFailure> {
            self.changed
                .borrow_mut()
                .push((ticket.clone(), edit.clone()));
            Ok(PathBuf::from(format!("tickets/{ticket}.md")))
        }
    }

    struct Contended {
        reading: RefCell<Reading>,
        rivals: Cell<usize>,
        tried: RefCell<Vec<TicketId>>,
        created: RefCell<Vec<NewTicket>>,
    }

    impl Contended {
        fn with_rivals(rivals: usize) -> Self {
            Self {
                reading: RefCell::new(sound_reading()),
                rivals: Cell::new(rivals),
                tried: RefCell::default(),
                created: RefCell::default(),
            }
        }

        fn tried(&self) -> Vec<String> {
            self.tried
                .borrow()
                .iter()
                .map(|id| id.as_str().to_string())
                .collect()
        }
    }

    impl KnowledgeSource for Contended {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Ok(self.reading.borrow().clone())
        }
    }

    impl TicketWriter for Contended {
        fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
            let id = ticket.ticket.id.clone();
            self.tried.borrow_mut().push(id.clone());
            if self.rivals.get() == 0 {
                self.created.borrow_mut().push(ticket.clone());
                return Ok(PathBuf::from(format!("tickets/{id}.md")));
            }
            self.rivals.set(self.rivals.get() - 1);
            let rival = Ticket {
                title: "A rival's work".to_string(),
                ..ticket.ticket.clone()
            };
            self.reading
                .borrow_mut()
                .knowledge
                .add_ticket(rival)
                .unwrap();
            Err(WriteFailure::NumberTaken(id))
        }

        fn change_status(
            &self,
            ticket: &TicketId,
            _edit: &StatusEdit,
        ) -> Result<PathBuf, WriteFailure> {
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
                owners: AtLeastOne::from_vec(vec!["ana".to_string()]).unwrap(),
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

    #[test]
    fn a_new_ticket_is_written_with_the_next_number_and_today() {
        let writer = Recorder::default();

        let created = open_ticket(
            &InMemory(sound_reading()),
            &FixedDay,
            &writer,
            draft("cross-cutting"),
        );

        assert_eq!(
            created,
            Ok(Created {
                id: TicketId::parse("T-0004").unwrap(),
                path: PathBuf::from("tickets/T-0004.md"),
            })
        );
        let written = writer.created.borrow();
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].ticket.date.to_string(), "2026-12-21");
    }

    #[test]
    fn a_number_taken_by_another_writer_is_decided_again_from_what_is_read_again() {
        let contended = Contended::with_rivals(2);

        let created = open_ticket(&contended, &FixedDay, &contended, draft("cross-cutting"));

        assert_eq!(
            created,
            Ok(Created {
                id: TicketId::parse("T-0006").unwrap(),
                path: PathBuf::from("tickets/T-0006.md"),
            })
        );
        assert_eq!(contended.tried(), ["T-0004", "T-0005", "T-0006"]);
        let written = contended.created.borrow();
        assert_eq!(written.len(), 1);
        assert_eq!(written[0].ticket.title, "Write tickets");
    }

    #[test]
    fn a_writer_that_never_wins_a_number_gives_up_and_writes_nothing() {
        let contended = Contended::with_rivals(usize::MAX);

        let created = open_ticket(&contended, &FixedDay, &contended, draft("cross-cutting"));

        assert_eq!(
            created,
            Err(TicketNotWritten::Unavailable(
                "another writer took the number soroe chose each of the 16 times it tried, so nothing was written: try again".to_string()
            ))
        );
        assert_eq!(contended.tried().len(), ATTEMPTS_TO_TAKE_A_NUMBER);
        assert_eq!(
            contended.tried().first().map(String::as_str),
            Some("T-0004")
        );
        assert_eq!(contended.tried().last().map(String::as_str), Some("T-0019"));
        assert!(contended.created.borrow().is_empty());
    }

    #[test]
    fn a_refused_ticket_is_not_written() {
        let writer = Recorder::default();

        let created = open_ticket(
            &InMemory(sound_reading()),
            &FixedDay,
            &writer,
            draft("invoicing"),
        );

        assert!(matches!(
            created,
            Err(TicketNotWritten::Refused(TicketRefusal::BreaksRules(_)))
        ));
        assert!(writer.wrote_nothing());
    }

    #[test]
    fn nothing_is_written_into_knowledge_that_has_problems() {
        let writer = Recorder::default();

        let created = open_ticket(
            &InMemory(broken_reading()),
            &FixedDay,
            &writer,
            draft("cross-cutting"),
        );
        let changed = change_ticket_status(
            &InMemory(broken_reading()),
            &writer,
            &earlier(),
            TicketStatus::Done,
            None,
        );

        assert!(matches!(
            created,
            Err(TicketNotWritten::KnowledgeHasProblems(_))
        ));
        assert!(matches!(
            changed,
            Err(TicketNotWritten::KnowledgeHasProblems(_))
        ));
        assert!(writer.wrote_nothing());
    }

    #[test]
    fn a_status_change_is_written() {
        let writer = Recorder::default();

        let changed = change_ticket_status(
            &InMemory(sound_reading()),
            &writer,
            &earlier(),
            TicketStatus::Abandoned,
            Some(line("Superseded.")),
        );

        assert!(matches!(changed, Ok(StatusRecorded::Written { .. })));
        let written = writer.changed.borrow();
        assert_eq!(written[0].1.status, TicketStatus::Abandoned);
        assert_eq!(
            written[0].1.reason_to_add.as_ref().map(TextLine::as_str),
            Some("Superseded.")
        );
    }

    #[test]
    fn abandoning_without_a_reason_writes_nothing() {
        let writer = Recorder::default();

        let changed = change_ticket_status(
            &InMemory(sound_reading()),
            &writer,
            &earlier(),
            TicketStatus::Abandoned,
            None,
        );

        assert_eq!(
            changed,
            Err(TicketNotWritten::Refused(
                TicketRefusal::AbandonedWithoutReason
            ))
        );
        assert!(writer.wrote_nothing());
    }

    #[test]
    fn a_reason_already_kept_writes_nothing() {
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
            })
            .unwrap();
        let writer = Recorder::default();

        let changed = change_ticket_status(
            &InMemory(reading),
            &writer,
            &TicketId::parse("T-0004").unwrap(),
            TicketStatus::Abandoned,
            Some(line("Superseded.")),
        );

        assert!(matches!(changed, Ok(StatusRecorded::AlreadySet { .. })));
        assert!(writer.wrote_nothing());
    }

    #[test]
    fn the_status_a_ticket_already_has_writes_nothing() {
        let writer = Recorder::default();

        let changed = change_ticket_status(
            &InMemory(sound_reading()),
            &writer,
            &earlier(),
            TicketStatus::Todo,
            None,
        );

        assert!(matches!(changed, Ok(StatusRecorded::AlreadySet { .. })));
        assert!(writer.wrote_nothing());
    }
}
