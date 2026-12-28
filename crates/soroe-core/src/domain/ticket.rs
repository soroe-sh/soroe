use std::fmt;
use std::str::FromStr;

use super::{Day, DecisionId, ScopeId, TextLine, TicketId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TicketStatus {
    Todo,
    InProgress,
    NeedsHuman,
    Done,
    Abandoned,
}

impl TicketStatus {
    pub const IN_BOARD_ORDER: [Self; 5] = [
        Self::Todo,
        Self::InProgress,
        Self::NeedsHuman,
        Self::Done,
        Self::Abandoned,
    ];

    pub fn choices() -> String {
        let names: Vec<String> = Self::IN_BOARD_ORDER
            .iter()
            .map(ToString::to_string)
            .collect();
        match names.split_last() {
            Some((last, first)) => format!("{} or {last}", first.join(", ")),
            None => String::new(),
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::IN_BOARD_ORDER
            .into_iter()
            .find(|status| status.to_string() == text)
    }

    pub fn heading(self) -> &'static str {
        match self {
            Self::Todo => "To do",
            Self::InProgress => "In progress",
            Self::NeedsHuman => "Needs a human",
            Self::Done => "Done",
            Self::Abandoned => "Abandoned",
        }
    }
}

impl fmt::Display for TicketStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Todo => "todo",
            Self::InProgress => "in-progress",
            Self::NeedsHuman => "needs-human",
            Self::Done => "done",
            Self::Abandoned => "abandoned",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownStatus(pub String);

impl fmt::Display for UnknownStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown status `{}`: use {}",
            self.0,
            TicketStatus::choices()
        )
    }
}

impl FromStr for TicketStatus {
    type Err = UnknownStatus;

    fn from_str(text: &str) -> Result<Self, UnknownStatus> {
        Self::parse(text).ok_or_else(|| UnknownStatus(text.to_string()))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TicketText {
    pub goal: String,
    pub done_when: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    pub id: TicketId,
    pub title: String,
    pub status: TicketStatus,
    pub scope: ScopeId,
    pub date: Day,
    pub decisions: Vec<DecisionId>,
    pub after: Vec<TicketId>,
    pub abandoned_for: Vec<TextLine>,
    pub text: TicketText,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_reads_back_as_it_is_written() {
        for status in TicketStatus::IN_BOARD_ORDER {
            assert_eq!(TicketStatus::parse(&status.to_string()), Some(status));
        }
        assert_eq!(TicketStatus::parse("doing"), None);
        assert_eq!(TicketStatus::from_str("done"), Ok(TicketStatus::Done));
        assert_eq!(
            TicketStatus::from_str("doing").unwrap_err().to_string(),
            "unknown status `doing`: use todo, in-progress, needs-human, done or abandoned"
        );
    }

    #[test]
    fn the_choices_name_every_status_in_board_order() {
        assert_eq!(
            TicketStatus::choices(),
            "todo, in-progress, needs-human, done or abandoned"
        );
    }
}
