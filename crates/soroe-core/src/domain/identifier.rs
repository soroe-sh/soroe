use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DecisionId(String);

impl DecisionId {
    pub fn parse(text: &str) -> Option<Self> {
        is_a_number_after(text, "D-").then(|| Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn all_named_in(text: &str) -> Vec<Self> {
        const LENGTH: usize = 6;
        let is_part_of_a_word = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
        text.match_indices("D-")
            .filter_map(|(start, _)| {
                let before = text[..start].chars().next_back();
                let candidate = text.get(start..start + LENGTH)?;
                let after = text[start + LENGTH..].chars().next();
                let stands_alone =
                    !before.is_some_and(is_part_of_a_word) && !after.is_some_and(is_part_of_a_word);
                stands_alone.then(|| Self::parse(candidate)).flatten()
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TicketId(String);

impl TicketId {
    const PREFIX: &str = "T-";
    const HIGHEST_NUMBER: u32 = 9999;

    pub fn parse(text: &str) -> Option<Self> {
        is_a_number_after(text, Self::PREFIX).then(|| Self(text.to_string()))
    }

    pub fn numbered(number: u32) -> Option<Self> {
        (number <= Self::HIGHEST_NUMBER).then(|| Self(format!("{}{number:04}", Self::PREFIX)))
    }

    pub fn number(&self) -> u32 {
        self.0
            .strip_prefix(Self::PREFIX)
            .and_then(|digits| digits.parse().ok())
            .unwrap_or_default()
    }

    pub fn next(&self) -> Option<Self> {
        Self::numbered(self.number() + 1)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdRefusal {
    NotADecisionId(String),
    NotATicketId(String),
    NotAScopeId(String),
}

impl fmt::Display for IdRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotADecisionId(text) => {
                write!(f, "`{text}` is not a decision id: write `D-0000`")
            }
            Self::NotATicketId(text) => write!(f, "`{text}` is not a ticket id: write `T-0000`"),
            Self::NotAScopeId(text) => write!(
                f,
                "`{text}` is not a scope id: use lowercase letters, digits and hyphens"
            ),
        }
    }
}

impl TryFrom<&str> for DecisionId {
    type Error = IdRefusal;

    fn try_from(text: &str) -> Result<Self, IdRefusal> {
        Self::parse(text).ok_or_else(|| IdRefusal::NotADecisionId(text.to_string()))
    }
}

impl TryFrom<&str> for TicketId {
    type Error = IdRefusal;

    fn try_from(text: &str) -> Result<Self, IdRefusal> {
        Self::parse(text).ok_or_else(|| IdRefusal::NotATicketId(text.to_string()))
    }
}

impl TryFrom<&str> for ScopeId {
    type Error = IdRefusal;

    fn try_from(text: &str) -> Result<Self, IdRefusal> {
        Self::parse(text).ok_or_else(|| IdRefusal::NotAScopeId(text.to_string()))
    }
}

fn is_a_number_after(text: &str, prefix: &str) -> bool {
    text.strip_prefix(prefix)
        .is_some_and(|digits| digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit()))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScopeId(String);

impl ScopeId {
    pub fn parse(text: &str) -> Option<Self> {
        is_a_name(text).then(|| Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GateId(String);

impl GateId {
    pub fn parse(text: &str) -> Option<Self> {
        is_a_name(text).then(|| Self(text.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn is_a_name(text: &str) -> bool {
    let mut characters = text.chars();
    characters.next().is_some_and(|c| c.is_ascii_lowercase())
        && characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !text.ends_with('-')
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reference {
    Decision(DecisionId),
    Scope(ScopeId),
    Gate(GateId),
    Ticket(TicketId),
}

impl From<DecisionId> for Reference {
    fn from(id: DecisionId) -> Self {
        Self::Decision(id)
    }
}

impl From<ScopeId> for Reference {
    fn from(id: ScopeId) -> Self {
        Self::Scope(id)
    }
}

impl From<GateId> for Reference {
    fn from(id: GateId) -> Self {
        Self::Gate(id)
    }
}

impl From<TicketId> for Reference {
    fn from(id: TicketId) -> Self {
        Self::Ticket(id)
    }
}

impl fmt::Display for TicketId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for DecisionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for ScopeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for GateId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for Reference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decision(id) => id.fmt(f),
            Self::Scope(id) => id.fmt(f),
            Self::Gate(id) => id.fmt(f),
            Self::Ticket(id) => id.fmt(f),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decision_id_is_d_and_four_digits() {
        assert!(DecisionId::parse("D-0007").is_some());
        for text in ["D-7", "D-00071", "d-0007", "D-000x", "0007", ""] {
            assert_eq!(DecisionId::parse(text), None, "{text}");
        }
    }

    #[test]
    fn the_decision_ids_named_in_a_text_are_the_whole_words_that_are_ids() {
        let named: Vec<String> = DecisionId::all_named_in(
            "D-0042, and (D-0007). D-00071 xD-0001 D-0002x D-0003-a D-12 é D-0004\nD-0005",
        )
        .iter()
        .map(ToString::to_string)
        .collect();
        assert_eq!(named, ["D-0042", "D-0007", "D-0004", "D-0005"]);
        assert!(DecisionId::all_named_in("None.").is_empty());
        assert!(DecisionId::all_named_in("D-").is_empty());
        assert!(DecisionId::all_named_in("D-00é").is_empty());
    }

    #[test]
    fn a_ticket_id_is_t_and_four_digits() {
        assert!(TicketId::parse("T-0012").is_some());
        for text in ["T-12", "D-0012", "t-0012", ""] {
            assert_eq!(TicketId::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_ticket_id_counts_up_to_four_digits() {
        assert_eq!(TicketId::numbered(7), TicketId::parse("T-0007"));
        assert_eq!(TicketId::parse("T-0012").map(|id| id.number()), Some(12));
        assert_eq!(
            TicketId::parse("T-0009").and_then(|id| id.next()),
            TicketId::parse("T-0010")
        );
        assert_eq!(TicketId::parse("T-9999").and_then(|id| id.next()), None);
    }

    #[test]
    fn a_scope_or_a_gate_is_named_in_lowercase_with_hyphens() {
        assert!(ScopeId::parse("cross-cutting").is_some());
        assert!(GateId::parse("rust-fmt2").is_some());
        for text in ["Billing", "billing-", "-billing", "2fast", "a b", ""] {
            assert_eq!(ScopeId::parse(text), None, "{text}");
            assert_eq!(GateId::parse(text), None, "{text}");
        }
    }

    #[test]
    fn an_id_that_is_not_one_says_what_to_write() {
        assert_eq!(
            DecisionId::try_from("D-1").unwrap_err().to_string(),
            "`D-1` is not a decision id: write `D-0000`"
        );
        assert_eq!(
            TicketId::try_from("T1").unwrap_err().to_string(),
            "`T1` is not a ticket id: write `T-0000`"
        );
        assert_eq!(
            ScopeId::try_from("Billing").unwrap_err().to_string(),
            "`Billing` is not a scope id: use lowercase letters, digits and hyphens"
        );
        assert_eq!(
            DecisionId::try_from(" D-0009"),
            Err(IdRefusal::NotADecisionId(" D-0009".to_string()))
        );
        assert_eq!(DecisionId::try_from("D-0009").unwrap().as_str(), "D-0009");
        assert_eq!(TicketId::try_from("T-0012").unwrap().as_str(), "T-0012");
        assert_eq!(ScopeId::try_from("billing").unwrap().as_str(), "billing");
    }
}
