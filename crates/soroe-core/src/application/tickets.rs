use super::check::sound_knowledge;
use super::{KnowledgeSource, NoAnswer};
use crate::domain::{Ticket, TicketStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketsWithStatus {
    pub status: TicketStatus,
    pub tickets: Vec<Ticket>,
}

pub fn tickets_by_status(
    source: &impl KnowledgeSource,
    statuses: &[TicketStatus],
) -> Result<Vec<TicketsWithStatus>, NoAnswer> {
    let knowledge = sound_knowledge(source)?;
    Ok(statuses
        .iter()
        .map(|status| TicketsWithStatus {
            status: *status,
            tickets: knowledge
                .tickets_that_are(*status)
                .into_iter()
                .cloned()
                .collect(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{Reading, SourceUnavailable};
    use crate::domain::TicketText;
    use crate::domain::{AtLeastOne, Day, PathPattern, Scope, ScopeId, TicketId};

    struct InMemory(Reading);

    impl KnowledgeSource for InMemory {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Ok(self.0.clone())
        }
    }

    struct Unplugged;

    impl KnowledgeSource for Unplugged {
        fn read(&self) -> Result<Reading, SourceUnavailable> {
            Err(SourceUnavailable("the disk is gone".to_string()))
        }
    }

    fn reading_with_tickets() -> Reading {
        let mut reading = Reading::default();
        reading
            .knowledge
            .add_scope(Scope {
                id: ScopeId::parse("cross-cutting").unwrap(),
                title: "Cross-cutting".to_string(),
                owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                    .unwrap(),
                paths: AtLeastOne::from_vec(vec![PathPattern::parse("**").unwrap()]).unwrap(),
                inherits: None,
            })
            .unwrap();
        for (id, status) in [
            ("T-0001", TicketStatus::Done),
            ("T-0002", TicketStatus::Todo),
            ("T-0003", TicketStatus::Todo),
        ] {
            reading
                .knowledge
                .add_ticket(Ticket {
                    id: TicketId::parse(id).unwrap(),
                    title: id.to_string(),
                    status,
                    scope: ScopeId::parse("cross-cutting").unwrap(),
                    date: Day::parse("2026-12-21").unwrap(),
                    decisions: Vec::new(),
                    after: Vec::new(),
                    abandoned_for: Vec::new(),
                    text: TicketText::default(),
                })
                .unwrap();
        }
        reading
    }

    fn ids(answer: &[TicketsWithStatus]) -> Vec<(TicketStatus, Vec<String>)> {
        answer
            .iter()
            .map(|group| {
                (
                    group.status,
                    group
                        .tickets
                        .iter()
                        .map(|ticket| ticket.id.to_string())
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn the_tickets_come_grouped_in_the_order_of_the_statuses_asked() {
        let answer = tickets_by_status(
            &InMemory(reading_with_tickets()),
            &[
                TicketStatus::Todo,
                TicketStatus::NeedsHuman,
                TicketStatus::Done,
            ],
        )
        .unwrap();
        assert_eq!(
            ids(&answer),
            [
                (
                    TicketStatus::Todo,
                    vec!["T-0002".to_string(), "T-0003".to_string()]
                ),
                (TicketStatus::NeedsHuman, Vec::new()),
                (TicketStatus::Done, vec!["T-0001".to_string()]),
            ]
        );
    }

    #[test]
    fn a_source_that_cannot_be_read_is_an_error() {
        assert_eq!(
            tickets_by_status(&Unplugged, &[TicketStatus::Todo]),
            Err(NoAnswer::Unavailable(SourceUnavailable(
                "the disk is gone".to_string()
            )))
        );
    }
}
