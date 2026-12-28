use std::cell::RefCell;
use std::path::PathBuf;

use serde_json::Map;
use serde_json::Value;
use soroe_core::application::Clock;
use soroe_core::application::ExclusiveSession;
use soroe_core::application::Finding;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::Reading;
use soroe_core::application::SourceUnavailable;
use soroe_core::application::TicketStore;
use soroe_core::application::WriteFailure;
use soroe_core::domain::AtLeastOne;
use soroe_core::domain::Day;
use soroe_core::domain::Decision;
use soroe_core::domain::DecisionId;
use soroe_core::domain::DecisionText;
use soroe_core::domain::NewTicket;
use soroe_core::domain::Origin;
use soroe_core::domain::PathPattern;
use soroe_core::domain::Scope;
use soroe_core::domain::ScopeId;
use soroe_core::domain::Status;
use soroe_core::domain::StatusEdit;
use soroe_core::domain::Ticket;
use soroe_core::domain::TicketId;
use soroe_core::domain::TicketStatus;
use soroe_core::domain::TicketText;

pub enum InMemory {
    Holding(Reading),
    Unplugged,
}

impl KnowledgeSource for InMemory {
    fn read(&self) -> Result<Reading, SourceUnavailable> {
        match self {
            Self::Holding(reading) => Ok(reading.clone()),
            Self::Unplugged => Err(SourceUnavailable(
                "cannot read the repository: the disk is gone".to_string(),
            )),
        }
    }
}

impl InMemory {
    pub fn sound() -> Self {
        let mut reading = Reading::default();
        let knowledge = &mut reading.knowledge;
        knowledge
            .add_scope(scope("cross-cutting", "Cross-cutting", "**", None))
            .unwrap();
        knowledge
            .add_scope(scope(
                "billing",
                "Billing",
                "billing/**",
                Some("cross-cutting"),
            ))
            .unwrap();
        knowledge
            .add_decision(decision(
                "D-0001",
                "One write path",
                Status::Accepted,
                "cross-cutting",
                &[],
            ))
            .unwrap();
        knowledge
            .add_decision(decision(
                "D-0002",
                "Amounts in floats",
                Status::Replaced,
                "billing",
                &[],
            ))
            .unwrap();
        knowledge
            .add_decision(decision(
                "D-0003",
                "Amounts in cents",
                Status::Accepted,
                "billing",
                &["D-0002"],
            ))
            .unwrap();
        knowledge
            .add_ticket(ticket("T-0001", "Refund in cents", TicketStatus::Done))
            .unwrap();
        knowledge
            .add_ticket(ticket("T-0002", "Export the ledger", TicketStatus::Todo))
            .unwrap();
        Self::Holding(reading)
    }

    pub fn broken() -> Self {
        let Self::Holding(mut reading) = Self::sound() else {
            return Self::Unplugged;
        };
        reading.findings.push(Finding {
            path: PathBuf::from("docs/decisions/notes.txt"),
            line: 1,
            message: "only Markdown knowledge files belong in this directory".to_string(),
        });
        Self::Holding(reading)
    }
}

pub struct FixedDay;

impl Clock for FixedDay {
    fn today(&self) -> Result<Day, SourceUnavailable> {
        Ok(Day::parse("2026-12-21").unwrap())
    }
}

#[derive(Default)]
pub struct Recorder {
    pub created: RefCell<Vec<NewTicket>>,
    pub changed: RefCell<Vec<(TicketId, StatusEdit)>>,
}

impl Recorder {
    pub fn wrote_nothing(&self) -> bool {
        self.created.borrow().is_empty() && self.changed.borrow().is_empty()
    }
}

impl Recorder {
    pub fn over<'a>(&'a self, source: &'a InMemory) -> Recording<'a> {
        Recording {
            source,
            recorder: self,
        }
    }
}

pub struct Recording<'a> {
    source: &'a InMemory,
    recorder: &'a Recorder,
}

impl TicketStore for Recording<'_> {
    type Session<'s>
        = &'s Self
    where
        Self: 's;

    fn exclusive_session(&self) -> Result<&Self, WriteFailure> {
        Ok(self)
    }
}

impl KnowledgeSource for &Recording<'_> {
    fn read(&self) -> Result<Reading, SourceUnavailable> {
        self.source.read()
    }
}

impl ExclusiveSession for &Recording<'_> {
    fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
        if ticket.ticket.title.starts_with('~') {
            return Err(WriteFailure::NotStorable(
                "the title cannot be stored".to_string(),
            ));
        }
        self.recorder.created.borrow_mut().push(ticket.clone());
        Ok(PathBuf::from(format!(
            "docs/tickets/{}.md",
            ticket.ticket.id
        )))
    }

    fn change_status(&self, ticket: &TicketId, edit: &StatusEdit) -> Result<PathBuf, WriteFailure> {
        self.recorder
            .changed
            .borrow_mut()
            .push((ticket.clone(), edit.clone()));
        Ok(PathBuf::from(format!("docs/tickets/{ticket}.md")))
    }
}

pub fn arguments(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

fn scope(id: &str, title: &str, pattern: &str, inherits: Option<&str>) -> Scope {
    Scope {
        id: ScopeId::parse(id).unwrap(),
        title: title.to_string(),
        owners: AtLeastOne::from_vec(vec![soroe_core::domain::Owner::parse("ana").unwrap()])
            .unwrap(),
        paths: AtLeastOne::from_vec(vec![PathPattern::parse(pattern).unwrap()]).unwrap(),
        inherits: inherits.map(|parent| ScopeId::parse(parent).unwrap()),
    }
}

fn decision(id: &str, title: &str, status: Status, scope: &str, replaces: &[&str]) -> Decision {
    Decision {
        id: DecisionId::parse(id).unwrap(),
        title: title.to_string(),
        status,
        scope: ScopeId::parse(scope).unwrap(),
        origin: Origin::Stated,
        date: Day::parse("2026-12-21").unwrap(),
        amended: None,
        replaces: replaces
            .iter()
            .map(|target| DecisionId::parse(target).unwrap())
            .collect(),
        text: DecisionText {
            decision: format!("{title}."),
            why: "It keeps the rules in one place.".to_string(),
            check: "None yet.".to_string(),
        },
    }
}

fn ticket(id: &str, title: &str, status: TicketStatus) -> Ticket {
    Ticket {
        id: TicketId::parse(id).unwrap(),
        title: title.to_string(),
        status,
        scope: ScopeId::parse("billing").unwrap(),
        date: Day::parse("2026-12-21").unwrap(),
        decisions: vec![DecisionId::parse("D-0003").unwrap()],
        after: Vec::new(),
        abandoned_for: Vec::new(),
        text: TicketText::default(),
    }
}
