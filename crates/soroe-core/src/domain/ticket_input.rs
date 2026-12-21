use std::fmt;

use super::{DecisionId, ScopeId, TextLine, TicketId, TicketStatus};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputRefusal {
    NotOneLine(String),
    NotScopeId(String),
    NotDecisionId(String),
    NotTicketId(String),
    UnknownStatus(String),
}

impl fmt::Display for InputRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOneLine(field) => write!(f, "`{field}` needs one line of text"),
            Self::NotScopeId(text) => write!(
                f,
                "`{text}` is not a scope id: use lowercase letters, digits and hyphens"
            ),
            Self::NotDecisionId(text) => {
                write!(f, "`{text}` is not a decision id: write `D-0000`")
            }
            Self::NotTicketId(text) => write!(f, "`{text}` is not a ticket id: write `T-0000`"),
            Self::UnknownStatus(text) => {
                write!(f, "unknown status `{text}`: use {}", TicketStatus::CHOICES)
            }
        }
    }
}

pub fn one_line(field: &str, text: &str) -> Result<TextLine, InputRefusal> {
    TextLine::parse(text).ok_or_else(|| InputRefusal::NotOneLine(field.to_string()))
}

pub fn scope_id(text: &str) -> Result<ScopeId, InputRefusal> {
    ScopeId::parse(text).ok_or_else(|| InputRefusal::NotScopeId(text.to_string()))
}

pub fn decision_id(text: &str) -> Result<DecisionId, InputRefusal> {
    DecisionId::parse(text).ok_or_else(|| InputRefusal::NotDecisionId(text.to_string()))
}

pub fn ticket_id(text: &str) -> Result<TicketId, InputRefusal> {
    TicketId::parse(text).ok_or_else(|| InputRefusal::NotTicketId(text.to_string()))
}

pub fn status(text: &str) -> Result<TicketStatus, InputRefusal> {
    TicketStatus::parse(text).ok_or_else(|| InputRefusal::UnknownStatus(text.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_that_is_not_a_value_is_refused_with_what_is_accepted() {
        assert_eq!(
            one_line("title", " \n").unwrap_err().to_string(),
            "`title` needs one line of text"
        );
        assert_eq!(
            scope_id("Billing").unwrap_err().to_string(),
            "`Billing` is not a scope id: use lowercase letters, digits and hyphens"
        );
        assert_eq!(
            decision_id("D-1").unwrap_err().to_string(),
            "`D-1` is not a decision id: write `D-0000`"
        );
        assert_eq!(
            ticket_id("T1").unwrap_err().to_string(),
            "`T1` is not a ticket id: write `T-0000`"
        );
        assert_eq!(
            status("doing").unwrap_err().to_string(),
            "unknown status `doing`: use todo, in-progress, needs-human, done or abandoned"
        );
    }

    #[test]
    fn a_word_that_is_a_value_is_kept() {
        assert_eq!(one_line("title", " Write ").unwrap().as_str(), "Write");
        assert_eq!(scope_id("billing").unwrap().as_str(), "billing");
        assert_eq!(decision_id("D-0009").unwrap().as_str(), "D-0009");
        assert_eq!(ticket_id("T-0012").unwrap().as_str(), "T-0012");
        assert_eq!(status("done").unwrap(), TicketStatus::Done);
    }
}
