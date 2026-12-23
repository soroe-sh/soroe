use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use super::{
    Decision, DecisionId, Gate, GateId, Reference, Scope, ScopeId, Ticket, TicketId, TicketStatus,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlreadyKnown(pub Reference);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Knowledge {
    decisions: BTreeMap<DecisionId, Decision>,
    scopes: BTreeMap<ScopeId, Scope>,
    gates: BTreeMap<GateId, Gate>,
    tickets: BTreeMap<TicketId, Ticket>,
    unreadable: BTreeSet<Reference>,
}

impl Knowledge {
    pub fn add_decision(&mut self, decision: Decision) -> Result<(), AlreadyKnown> {
        add(&mut self.decisions, decision.id.clone(), decision)
    }

    pub fn add_scope(&mut self, scope: Scope) -> Result<(), AlreadyKnown> {
        add(&mut self.scopes, scope.id.clone(), scope)
    }

    pub fn add_gate(&mut self, gate: Gate) -> Result<(), AlreadyKnown> {
        add(&mut self.gates, gate.id.clone(), gate)
    }

    pub fn add_ticket(&mut self, ticket: Ticket) -> Result<(), AlreadyKnown> {
        add(&mut self.tickets, ticket.id.clone(), ticket)
    }

    pub fn note_unreadable(&mut self, reference: Reference) {
        self.unreadable.insert(reference);
    }

    pub fn is_absent(&self, reference: &Reference) -> bool {
        let is_known = match reference {
            Reference::Decision(id) => self.decisions.contains_key(id),
            Reference::Scope(id) => self.scopes.contains_key(id),
            Reference::Gate(id) => self.gates.contains_key(id),
            Reference::Ticket(id) => self.tickets.contains_key(id),
        };
        !is_known && !self.unreadable.contains(reference)
    }

    pub fn decisions(&self) -> impl Iterator<Item = &Decision> {
        self.decisions.values()
    }

    pub fn scopes(&self) -> impl Iterator<Item = &Scope> {
        self.scopes.values()
    }

    pub fn gates(&self) -> impl Iterator<Item = &Gate> {
        self.gates.values()
    }

    pub fn tickets(&self) -> impl Iterator<Item = &Ticket> {
        self.tickets.values()
    }

    pub fn tickets_that_are(&self, status: TicketStatus) -> Vec<&Ticket> {
        self.tickets()
            .filter(|ticket| ticket.status == status)
            .collect()
    }

    pub fn decision(&self, id: &DecisionId) -> Option<&Decision> {
        self.decisions.get(id)
    }

    pub fn scope(&self, id: &ScopeId) -> Option<&Scope> {
        self.scopes.get(id)
    }

    pub fn ticket(&self, id: &TicketId) -> Option<&Ticket> {
        self.tickets.get(id)
    }

    pub fn next_ticket_id(&self) -> Option<TicketId> {
        let unreadable_tickets = self
            .unreadable
            .iter()
            .filter_map(|reference| match reference {
                Reference::Ticket(id) => Some(id),
                _ => None,
            });
        let highest = self.tickets.keys().chain(unreadable_tickets).max();
        match highest {
            Some(highest) => highest.next(),
            None => TicketId::numbered(1),
        }
    }

    pub(super) fn with_next_ticket(
        &self,
        ticket_numbered: impl FnOnce(TicketId) -> Ticket,
    ) -> Option<(Self, Ticket)> {
        let id = self.next_ticket_id()?;
        let ticket = ticket_numbered(id.clone());
        let mut joined = self.clone();
        joined.tickets.insert(id, ticket.clone());
        Some((joined, ticket))
    }

    pub fn decisions_without_gate(&self) -> Vec<&Decision> {
        self.decisions()
            .filter(|decision| self.is_in_force_without_gate(decision))
            .collect()
    }

    pub fn is_in_force_without_gate(&self, decision: &Decision) -> bool {
        decision.is_in_force() && self.gates_enforcing(&decision.id).is_empty()
    }

    pub fn gates_enforcing(&self, decision: &DecisionId) -> Vec<&Gate> {
        self.gates()
            .filter(|gate| gate.enforces.as_slice().contains(decision))
            .collect()
    }

    pub fn decisions_replacing(&self, decision: &DecisionId) -> Vec<&Decision> {
        self.decisions()
            .filter(|later| later.is_replacing(decision))
            .collect()
    }

    pub fn decisions_proposing_to_replace(&self, decision: &DecisionId) -> Vec<&Decision> {
        self.decisions()
            .filter(|later| later.is_proposing_to_replace(decision))
            .collect()
    }

    pub fn decisions_in_force_in(&self, scope: &ScopeId) -> Vec<&Decision> {
        self.decisions()
            .filter(|decision| &decision.scope == scope && decision.is_in_force())
            .collect()
    }

    pub fn gates_never_seen_failing(&self) -> Vec<&Gate> {
        self.gates()
            .filter(|gate| !gate.was_seen_failing())
            .collect()
    }
}

fn add<Id, Item>(items: &mut BTreeMap<Id, Item>, id: Id, item: Item) -> Result<(), AlreadyKnown>
where
    Id: Ord + Clone + Into<Reference>,
{
    match items.entry(id) {
        Entry::Occupied(known) => Err(AlreadyKnown(known.key().clone().into())),
        Entry::Vacant(free) => {
            free.insert(item);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AtLeastOne, Day, DecisionText, Origin, Proof, Status};

    fn decision(id: &str, status: Status, scope: &str, replaces: &[&str]) -> Decision {
        Decision {
            id: DecisionId::parse(id).unwrap(),
            title: id.to_string(),
            status,
            scope: ScopeId::parse(scope).unwrap(),
            origin: Origin::Stated,
            date: Day::parse("2026-12-21").unwrap(),
            amended: None,
            replaces: replaces
                .iter()
                .map(|id| DecisionId::parse(id).unwrap())
                .collect(),
            text: DecisionText::default(),
        }
    }

    fn gate(id: &str, enforces: &[&str]) -> Gate {
        Gate {
            id: GateId::parse(id).unwrap(),
            title: id.to_string(),
            enforces: AtLeastOne::from_vec(
                enforces
                    .iter()
                    .map(|id| DecisionId::parse(id).unwrap())
                    .collect(),
            )
            .unwrap(),
            command: "cargo test".to_string(),
            proven: Proof::Never,
            written_proof: String::new(),
        }
    }

    fn knowledge() -> Knowledge {
        let mut knowledge = Knowledge::default();
        for decision in [
            decision("D-0001", Status::Replaced, "billing", &[]),
            decision("D-0002", Status::Accepted, "billing", &["D-0001"]),
            decision("D-0003", Status::Proposed, "cross-cutting", &["D-0001"]),
            decision("D-0004", Status::Rejected, "billing", &[]),
        ] {
            knowledge.add_decision(decision).unwrap();
        }
        knowledge.add_gate(gate("tests", &["D-0002"])).unwrap();
        knowledge
            .add_gate(gate("lint", &["D-0002", "D-0004"]))
            .unwrap();
        knowledge
    }

    fn ids<'a>(items: impl IntoIterator<Item = &'a Decision>) -> Vec<&'a str> {
        items
            .into_iter()
            .map(|decision| decision.id.as_str())
            .collect()
    }

    fn id(text: &str) -> DecisionId {
        DecisionId::parse(text).unwrap()
    }

    #[test]
    fn the_gates_enforcing_a_decision_come_in_id_order() {
        let knowledge = knowledge();
        let gates: Vec<&str> = knowledge
            .gates_enforcing(&id("D-0002"))
            .into_iter()
            .map(|gate| gate.id.as_str())
            .collect();
        assert_eq!(gates, ["lint", "tests"]);
        assert!(knowledge.gates_enforcing(&id("D-0003")).is_empty());
    }

    #[test]
    fn a_decision_in_force_that_no_gate_enforces_is_marked() {
        let knowledge = knowledge();
        let marked: Vec<&str> = ids(knowledge
            .decisions()
            .filter(|decision| knowledge.is_in_force_without_gate(decision)));
        assert_eq!(marked, ["D-0003"]);
        assert_eq!(marked, ids(knowledge.decisions_without_gate()));
    }

    #[test]
    fn only_an_accepted_decision_that_lists_another_replaces_it() {
        let knowledge = knowledge();
        assert_eq!(
            ids(knowledge.decisions_replacing(&id("D-0001"))),
            ["D-0002"]
        );
        assert!(knowledge.decisions_replacing(&id("D-0002")).is_empty());
    }

    #[test]
    fn a_proposed_decision_that_lists_another_only_proposes_to_replace_it() {
        let knowledge = knowledge();
        assert_eq!(
            ids(knowledge.decisions_proposing_to_replace(&id("D-0001"))),
            ["D-0003"]
        );
        assert!(
            knowledge
                .decisions_proposing_to_replace(&id("D-0002"))
                .is_empty()
        );
    }

    #[test]
    fn a_rejected_decision_neither_replaces_nor_proposes_to_replace() {
        let mut knowledge = knowledge();
        knowledge
            .add_decision(decision("D-0005", Status::Rejected, "billing", &["D-0002"]))
            .unwrap();
        assert!(knowledge.decisions_replacing(&id("D-0002")).is_empty());
        assert!(
            knowledge
                .decisions_proposing_to_replace(&id("D-0002"))
                .is_empty()
        );
    }

    #[test]
    fn a_decision_that_lists_itself_replaces_nothing() {
        let mut knowledge = Knowledge::default();
        knowledge
            .add_decision(decision("D-0001", Status::Accepted, "billing", &["D-0001"]))
            .unwrap();
        assert!(knowledge.decisions_replacing(&id("D-0001")).is_empty());
    }

    #[test]
    fn the_decisions_in_force_in_a_scope_leave_out_the_replaced_and_the_rejected() {
        let knowledge = knowledge();
        assert_eq!(
            ids(knowledge.decisions_in_force_in(&ScopeId::parse("billing").unwrap())),
            ["D-0002"]
        );
    }
}
