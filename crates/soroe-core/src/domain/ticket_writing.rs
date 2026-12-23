use std::fmt;

use super::integrity::{self, Violation};
use super::{
    AtLeastOne, Day, DecisionId, Knowledge, Reference, ScopeId, TextLine, Ticket, TicketId,
    TicketStatus, TicketText,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketDraft {
    pub title: TextLine,
    pub scope: ScopeId,
    pub goal: TextLine,
    pub done_when: AtLeastOne<TextLine>,
    pub decisions: Vec<DecisionId>,
    pub after: Vec<TicketId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTicket {
    pub ticket: Ticket,
    pub goal: TextLine,
    pub done_when: AtLeastOne<TextLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusChange {
    status: TicketStatus,
    reason: Option<TextLine>,
}

impl StatusChange {
    pub fn new(status: TicketStatus, reason: Option<TextLine>) -> Result<Self, TicketRefusal> {
        match (status, reason) {
            (TicketStatus::Abandoned, None) => Err(TicketRefusal::AbandonedWithoutReason),
            (TicketStatus::Abandoned, reason) => Ok(Self { status, reason }),
            (status, Some(_)) => Err(TicketRefusal::ReasonWithoutAbandoning(status)),
            (status, None) => Ok(Self {
                status,
                reason: None,
            }),
        }
    }

    pub fn status(&self) -> TicketStatus {
        self.status
    }

    pub fn reason(&self) -> Option<&TextLine> {
        self.reason.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEdit {
    pub status: TicketStatus,
    pub reason_to_add: Option<TextLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusUpdate {
    AlreadySet,
    ToRecord(StatusEdit),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketRefusal {
    NoNumberLeft,
    BreaksRules(Vec<Violation>),
    Unknown(TicketId),
    AbandonedWithoutReason,
    ReasonWithoutAbandoning(TicketStatus),
    AbandonedStaysAbandoned(TicketId),
}

impl fmt::Display for TicketRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoNumberLeft => f.write_str("there is no ticket number after T-9999"),
            Self::BreaksRules(violations) => {
                let broken: Vec<String> = violations
                    .iter()
                    .map(|violation| format!("{}: {}", violation.subject, violation.message))
                    .collect();
                f.write_str(&broken.join("; "))
            }
            Self::Unknown(id) => write!(f, "there is no ticket {id}"),
            Self::AbandonedWithoutReason => f.write_str(
                "a ticket is abandoned with its reason, so that the discarded option is kept",
            ),
            Self::ReasonWithoutAbandoning(status) => write!(
                f,
                "a reason is kept only when a ticket is abandoned, not when it is {status}"
            ),
            Self::AbandonedStaysAbandoned(id) => write!(
                f,
                "{id} is abandoned, and an abandoned ticket stays abandoned: open a new ticket to take the work up again"
            ),
        }
    }
}

impl Knowledge {
    pub fn open_ticket(&self, draft: TicketDraft, today: Day) -> Result<NewTicket, TicketRefusal> {
        let TicketDraft {
            title,
            scope,
            goal,
            done_when,
            decisions,
            after,
        } = draft;
        let (joined, ticket) = self
            .with_next_ticket(|id| Ticket {
                id,
                title: title.to_string(),
                status: TicketStatus::Todo,
                scope,
                date: today,
                decisions: first_of_each(decisions),
                after: first_of_each(after),
                abandoned_for: Vec::new(),
                text: TicketText {
                    goal: goal.to_string(),
                    done_when: done_when
                        .as_slice()
                        .iter()
                        .map(ToString::to_string)
                        .collect(),
                },
            })
            .ok_or(TicketRefusal::NoNumberLeft)?;
        let subject = Reference::from(ticket.id.clone());
        let broken: Vec<Violation> = integrity::violations(&joined)
            .into_iter()
            .filter(|violation| violation.subject == subject)
            .collect();
        if !broken.is_empty() {
            return Err(TicketRefusal::BreaksRules(broken));
        }
        Ok(NewTicket {
            ticket,
            goal,
            done_when,
        })
    }

    pub fn update_ticket_status(
        &self,
        id: &TicketId,
        change: StatusChange,
    ) -> Result<StatusUpdate, TicketRefusal> {
        let ticket = self
            .ticket(id)
            .ok_or_else(|| TicketRefusal::Unknown(id.clone()))?;
        let leaves_abandoned =
            ticket.status == TicketStatus::Abandoned && change.status() != TicketStatus::Abandoned;
        if leaves_abandoned {
            return Err(TicketRefusal::AbandonedStaysAbandoned(id.clone()));
        }
        let StatusChange { status, reason } = change;
        let reason_to_add = reason.filter(|reason| !ticket.abandoned_for.contains(reason));
        if ticket.status == status && reason_to_add.is_none() {
            return Ok(StatusUpdate::AlreadySet);
        }
        Ok(StatusUpdate::ToRecord(StatusEdit {
            status,
            reason_to_add,
        }))
    }
}

fn first_of_each<T: PartialEq>(items: Vec<T>) -> Vec<T> {
    let mut kept: Vec<T> = Vec::with_capacity(items.len());
    for item in items {
        if !kept.contains(&item) {
            kept.push(item);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Decision, DecisionText, Origin, Scope, Status};

    fn line(text: &str) -> TextLine {
        TextLine::parse(text).unwrap()
    }

    fn ticket(id: &str, status: TicketStatus) -> Ticket {
        Ticket {
            id: TicketId::parse(id).unwrap(),
            title: id.to_string(),
            status,
            scope: ScopeId::parse("cross-cutting").unwrap(),
            date: Day::parse("2026-12-20").unwrap(),
            decisions: Vec::new(),
            after: Vec::new(),
            abandoned_for: Vec::new(),
            text: TicketText::default(),
        }
    }

    fn abandoned_for(id: &str, reasons: &[&str]) -> Ticket {
        Ticket {
            abandoned_for: reasons.iter().map(|reason| line(reason)).collect(),
            ..ticket(id, TicketStatus::Abandoned)
        }
    }

    fn knowledge_with(tickets: &[Ticket]) -> Knowledge {
        let mut knowledge = Knowledge::default();
        knowledge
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
        for ticket in tickets {
            knowledge.add_ticket(ticket.clone()).unwrap();
        }
        knowledge
    }

    fn draft(scope: &str, decisions: &[&str], after: &[&str]) -> TicketDraft {
        TicketDraft {
            title: line("Write tickets"),
            scope: ScopeId::parse(scope).unwrap(),
            goal: line("Let soroe write them."),
            done_when: AtLeastOne::from_vec(vec![line("It writes them.")]).unwrap(),
            decisions: decisions
                .iter()
                .map(|id| DecisionId::parse(id).unwrap())
                .collect(),
            after: after
                .iter()
                .map(|id| TicketId::parse(id).unwrap())
                .collect(),
        }
    }

    fn today() -> Day {
        Day::parse("2026-12-21").unwrap()
    }

    fn change(status: TicketStatus, reason: Option<&str>) -> StatusChange {
        StatusChange::new(status, reason.map(line)).unwrap()
    }

    fn edit(status: TicketStatus, reason_to_add: Option<&str>) -> StatusEdit {
        StatusEdit {
            status,
            reason_to_add: reason_to_add.map(line),
        }
    }

    #[test]
    fn a_new_ticket_takes_the_number_after_the_highest_even_across_a_gap() {
        let knowledge = knowledge_with(&[
            ticket("T-0001", TicketStatus::Done),
            ticket("T-0007", TicketStatus::Todo),
        ]);

        let opened = knowledge.open_ticket(draft("cross-cutting", &[], &["T-0001"]), today());

        let opened = opened.unwrap();
        assert_eq!(opened.ticket.id.as_str(), "T-0008");
        assert_eq!(opened.ticket.status, TicketStatus::Todo);
        assert_eq!(opened.ticket.date, today());
        assert_eq!(opened.ticket.title, "Write tickets");
        assert_eq!(opened.ticket.text.goal, "Let soroe write them.");
        assert_eq!(opened.ticket.text.done_when, ["It writes them."]);
    }

    #[test]
    fn a_new_ticket_names_each_decision_and_earlier_ticket_once_in_the_order_given() {
        let mut knowledge = knowledge_with(&[
            ticket("T-0001", TicketStatus::Done),
            ticket("T-0002", TicketStatus::Done),
        ]);
        for id in ["D-0009", "D-0029"] {
            knowledge
                .add_decision(Decision {
                    id: DecisionId::parse(id).unwrap(),
                    title: id.to_string(),
                    status: Status::Accepted,
                    scope: ScopeId::parse("cross-cutting").unwrap(),
                    origin: Origin::Stated,
                    date: Day::parse("2026-12-20").unwrap(),
                    amended: None,
                    replaces: Vec::new(),
                    text: DecisionText::default(),
                })
                .unwrap();
        }
        let mut duplicated = draft("cross-cutting", &[], &["T-0002", "T-0001", "T-0002"]);
        duplicated.decisions = ["D-0009", "D-0029", "D-0009"]
            .iter()
            .map(|id| DecisionId::parse(id).unwrap())
            .collect();

        let opened = knowledge.open_ticket(duplicated, today()).unwrap();

        let decisions: Vec<&str> = opened
            .ticket
            .decisions
            .iter()
            .map(|id| id.as_str())
            .collect();
        let after: Vec<&str> = opened.ticket.after.iter().map(|id| id.as_str()).collect();
        assert_eq!(decisions, ["D-0009", "D-0029"]);
        assert_eq!(after, ["T-0002", "T-0001"]);
    }

    #[test]
    fn the_first_ticket_is_number_one() {
        let opened = knowledge_with(&[]).open_ticket(draft("cross-cutting", &[], &[]), today());
        assert_eq!(opened.unwrap().ticket.id.as_str(), "T-0001");
    }

    #[test]
    fn the_number_of_an_unreadable_ticket_is_not_reused() {
        let mut knowledge = knowledge_with(&[ticket("T-0001", TicketStatus::Done)]);
        knowledge.note_unreadable(TicketId::parse("T-0004").unwrap().into());

        let opened = knowledge.open_ticket(draft("cross-cutting", &[], &[]), today());

        assert_eq!(opened.unwrap().ticket.id.as_str(), "T-0005");
    }

    #[test]
    fn no_number_is_left_after_the_last_one() {
        let knowledge = knowledge_with(&[ticket("T-9999", TicketStatus::Done)]);
        assert_eq!(
            knowledge.open_ticket(draft("cross-cutting", &[], &[]), today()),
            Err(TicketRefusal::NoNumberLeft)
        );
    }

    #[test]
    fn a_new_ticket_must_point_at_things_that_exist() {
        let knowledge = knowledge_with(&[ticket("T-0001", TicketStatus::Done)]);

        let refusal = knowledge
            .open_ticket(draft("invoicing", &["D-0042"], &["T-0042"]), today())
            .unwrap_err();

        assert_eq!(
            refusal.to_string(),
            "T-0002: `invoicing` is not a scope; T-0002: it names `D-0042`, which does not exist; T-0002: it comes after `T-0042`, which does not exist"
        );
    }

    #[test]
    fn abandoning_takes_a_reason_and_only_abandoning_does() {
        assert_eq!(
            StatusChange::new(TicketStatus::Abandoned, None),
            Err(TicketRefusal::AbandonedWithoutReason)
        );
        assert_eq!(
            StatusChange::new(TicketStatus::Done, Some(line("Finished."))),
            Err(TicketRefusal::ReasonWithoutAbandoning(TicketStatus::Done))
        );
        let abandoning = change(TicketStatus::Abandoned, Some("Superseded."));
        assert_eq!(
            abandoning.reason().map(TextLine::as_str),
            Some("Superseded.")
        );
    }

    #[test]
    fn a_known_ticket_moves_to_another_status() {
        let knowledge = knowledge_with(&[ticket("T-0001", TicketStatus::Todo)]);
        let id = TicketId::parse("T-0001").unwrap();

        let update = knowledge.update_ticket_status(&id, change(TicketStatus::Done, None));

        assert_eq!(
            update,
            Ok(StatusUpdate::ToRecord(edit(TicketStatus::Done, None)))
        );
    }

    #[test]
    fn setting_the_status_a_ticket_already_has_records_nothing() {
        let knowledge = knowledge_with(&[ticket("T-0001", TicketStatus::Done)]);
        let id = TicketId::parse("T-0001").unwrap();
        assert_eq!(
            knowledge.update_ticket_status(&id, change(TicketStatus::Done, None)),
            Ok(StatusUpdate::AlreadySet)
        );
    }

    #[test]
    fn an_abandoned_ticket_can_take_one_more_reason() {
        let knowledge = knowledge_with(&[abandoned_for("T-0001", &["Superseded."])]);
        let id = TicketId::parse("T-0001").unwrap();
        let again = change(TicketStatus::Abandoned, Some("Still superseded."));
        assert_eq!(
            knowledge.update_ticket_status(&id, again),
            Ok(StatusUpdate::ToRecord(edit(
                TicketStatus::Abandoned,
                Some("Still superseded.")
            )))
        );
    }

    #[test]
    fn a_reason_already_kept_is_not_recorded_again() {
        let knowledge = knowledge_with(&[abandoned_for("T-0001", &["Superseded."])]);
        let id = TicketId::parse("T-0001").unwrap();
        let again = change(TicketStatus::Abandoned, Some("Superseded."));
        assert_eq!(
            knowledge.update_ticket_status(&id, again),
            Ok(StatusUpdate::AlreadySet)
        );
    }

    #[test]
    fn a_reason_already_kept_by_a_ticket_still_open_is_not_added_again() {
        let kept = Ticket {
            abandoned_for: vec![line("Superseded.")],
            text: TicketText::default(),
            ..ticket("T-0001", TicketStatus::Todo)
        };
        let knowledge = knowledge_with(&[kept]);
        let id = TicketId::parse("T-0001").unwrap();
        let abandoning = change(TicketStatus::Abandoned, Some("Superseded."));
        assert_eq!(
            knowledge.update_ticket_status(&id, abandoning),
            Ok(StatusUpdate::ToRecord(edit(TicketStatus::Abandoned, None)))
        );
    }

    #[test]
    fn an_abandoned_ticket_stays_abandoned() {
        let knowledge = knowledge_with(&[ticket("T-0001", TicketStatus::Abandoned)]);
        let id = TicketId::parse("T-0001").unwrap();
        assert_eq!(
            knowledge.update_ticket_status(&id, change(TicketStatus::Todo, None)),
            Err(TicketRefusal::AbandonedStaysAbandoned(id))
        );
    }

    #[test]
    fn an_unknown_ticket_has_no_status_to_change() {
        let knowledge = knowledge_with(&[]);
        let id = TicketId::parse("T-0042").unwrap();
        assert_eq!(
            knowledge.update_ticket_status(&id, change(TicketStatus::Done, None)),
            Err(TicketRefusal::Unknown(id))
        );
    }
}
