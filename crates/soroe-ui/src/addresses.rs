use soroe_core::domain::{DecisionId, GateId, ScopeId, TicketId};

pub const BOARD: &str = "/";
pub const DECISIONS: &str = "/decisions";
pub const GATES: &str = "/gates";
pub const SCOPES: &str = "/scopes";
pub const PROBLEMS: &str = "/problems";
pub const STYLESHEET: &str = "/style.css";
pub const ICON: &str = "/icon.svg";

const TICKET_PREFIX: &str = "/tickets/";
const DECISION_PREFIX: &str = "/decisions/";
const GATE_ANCHOR_PREFIX: &str = "gate-";
const SCOPE_ANCHOR_PREFIX: &str = "scope-";

pub fn ticket(id: &TicketId) -> String {
    format!("{TICKET_PREFIX}{id}")
}

pub fn decision(id: &DecisionId) -> String {
    format!("{DECISION_PREFIX}{id}")
}

pub fn gate_anchor(id: &GateId) -> String {
    format!("{GATE_ANCHOR_PREFIX}{id}")
}

pub fn gate(id: &GateId) -> String {
    format!("{GATES}#{}", gate_anchor(id))
}

pub fn scope_anchor(id: &ScopeId) -> String {
    format!("{SCOPE_ANCHOR_PREFIX}{id}")
}

pub fn scope(id: &ScopeId) -> String {
    format!("{SCOPES}#{}", scope_anchor(id))
}

pub fn ticket_named_by(path: &str) -> Option<TicketId> {
    path.strip_prefix(TICKET_PREFIX).and_then(TicketId::parse)
}

pub fn decision_named_by(path: &str) -> Option<DecisionId> {
    path.strip_prefix(DECISION_PREFIX)
        .and_then(DecisionId::parse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_names_the_item_it_shows() {
        let ticket_id = TicketId::parse("T-0013").unwrap();
        let decision_id = DecisionId::parse("D-0039").unwrap();
        assert_eq!(ticket(&ticket_id), "/tickets/T-0013");
        assert_eq!(ticket_named_by("/tickets/T-0013"), Some(ticket_id));
        assert_eq!(decision(&decision_id), "/decisions/D-0039");
        assert_eq!(decision_named_by("/decisions/D-0039"), Some(decision_id));
        assert_eq!(
            gate(&GateId::parse("layering").unwrap()),
            "/gates#gate-layering"
        );
        assert_eq!(
            scope(&ScopeId::parse("cross-cutting").unwrap()),
            "/scopes#scope-cross-cutting"
        );
        for path in [
            "/tickets/",
            "/tickets/T-13",
            "/tickets/T-0013/x",
            "/decisions/D-1",
        ] {
            assert_eq!(ticket_named_by(path), None, "{path}");
            assert_eq!(decision_named_by(path), None, "{path}");
        }
    }
}
