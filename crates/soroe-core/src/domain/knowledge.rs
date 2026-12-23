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
        let enforced: BTreeSet<&DecisionId> = self
            .gates()
            .flat_map(|gate| gate.enforces.as_slice())
            .collect();
        self.decisions()
            .filter(|decision| decision.is_in_force() && !enforced.contains(&decision.id))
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
