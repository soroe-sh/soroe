use std::collections::BTreeSet;

use super::{Decision, DecisionId, Knowledge, Proof, Reference, ScopeId, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Attribute {
    Scope,
    Status,
    Amended,
    Replaces,
    Inherits,
    Enforces,
    Proven,
    Decisions,
    After,
}

impl Attribute {
    pub fn name(self) -> &'static str {
        match self {
            Self::Scope => "scope",
            Self::Status => "status",
            Self::Amended => "amended",
            Self::Replaces => "replaces",
            Self::Inherits => "inherits",
            Self::Enforces => "enforces",
            Self::Proven => "proven",
            Self::Decisions => "decisions",
            Self::After => "after",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub subject: Reference,
    pub attribute: Attribute,
    pub message: String,
}

type Rule = fn(&Knowledge) -> Vec<Violation>;

const RULES: [Rule; 12] = [
    a_scope_inherits_from_a_scope,
    scope_inheritance_does_not_loop,
    a_decision_applies_to_a_scope,
    a_decision_is_amended_after_it_was_written,
    a_decision_replaces_another_decision,
    an_accepted_decision_marks_what_it_replaces_as_replaced,
    a_replaced_decision_has_an_accepted_successor,
    a_gate_enforces_decisions_in_force,
    a_gate_is_proven_again_after_an_amendment,
    a_ticket_applies_to_a_scope,
    a_ticket_names_decisions_that_exist,
    a_ticket_comes_after_other_tickets,
];

pub fn violations(knowledge: &Knowledge) -> Vec<Violation> {
    RULES.iter().flat_map(|rule| rule(knowledge)).collect()
}

fn violation(
    subject: impl Into<Reference>,
    attribute: Attribute,
    message: impl Into<String>,
) -> Violation {
    Violation {
        subject: subject.into(),
        attribute,
        message: message.into(),
    }
}

fn a_scope_inherits_from_a_scope(knowledge: &Knowledge) -> Vec<Violation> {
    let mut violations = Vec::new();
    for scope in knowledge.scopes() {
        let Some(parent) = &scope.inherits else {
            continue;
        };
        if knowledge.is_absent(&parent.clone().into()) {
            violations.push(violation(
                scope.id.clone(),
                Attribute::Inherits,
                format!("it inherits from `{parent}`, which is not a scope"),
            ));
        }
    }
    violations
}

fn scope_inheritance_does_not_loop(knowledge: &Knowledge) -> Vec<Violation> {
    knowledge
        .scopes()
        .filter(|scope| {
            scope
                .inherits
                .as_ref()
                .is_some_and(|parent| inheritance_loops(knowledge, parent))
        })
        .map(|scope| {
            violation(
                scope.id.clone(),
                Attribute::Inherits,
                "its chain of `inherits` loops back on itself",
            )
        })
        .collect()
}

fn inheritance_loops(knowledge: &Knowledge, first_parent: &ScopeId) -> bool {
    let mut ancestors_seen = BTreeSet::new();
    let mut ancestor = Some(first_parent);
    while let Some(id) = ancestor {
        if !ancestors_seen.insert(id) {
            return true;
        }
        ancestor = knowledge
            .scope(id)
            .and_then(|scope| scope.inherits.as_ref());
    }
    false
}

fn a_decision_applies_to_a_scope(knowledge: &Knowledge) -> Vec<Violation> {
    knowledge
        .decisions()
        .filter(|decision| knowledge.is_absent(&decision.scope.clone().into()))
        .map(|decision| {
            violation(
                decision.id.clone(),
                Attribute::Scope,
                format!("`{}` is not a scope", decision.scope),
            )
        })
        .collect()
}

fn a_decision_is_amended_after_it_was_written(knowledge: &Knowledge) -> Vec<Violation> {
    knowledge
        .decisions()
        .filter_map(|decision| {
            let amended = decision.amended.as_ref()?;
            (*amended < decision.date).then(|| {
                violation(
                    decision.id.clone(),
                    Attribute::Amended,
                    format!(
                        "it is amended on {amended}, earlier than {}, the `date` on which it was written",
                        decision.date
                    ),
                )
            })
        })
        .collect()
}

fn a_decision_replaces_another_decision(knowledge: &Knowledge) -> Vec<Violation> {
    let mut violations = Vec::new();
    for decision in knowledge.decisions() {
        for target in &decision.replaces {
            if *target == decision.id {
                violations.push(violation(
                    decision.id.clone(),
                    Attribute::Replaces,
                    "a decision cannot replace itself",
                ));
            } else if knowledge.is_absent(&target.clone().into()) {
                violations.push(violation(
                    decision.id.clone(),
                    Attribute::Replaces,
                    format!("it replaces `{target}`, which does not exist"),
                ));
            }
        }
    }
    violations
}

fn predecessors<'a>(
    knowledge: &'a Knowledge,
    successor: &'a Decision,
) -> impl Iterator<Item = &'a Decision> {
    successor
        .replaces
        .iter()
        .filter(|target| **target != successor.id)
        .filter_map(|target| knowledge.decision(target))
}

fn an_accepted_decision_marks_what_it_replaces_as_replaced(
    knowledge: &Knowledge,
) -> Vec<Violation> {
    let mut violations = Vec::new();
    for successor in knowledge.decisions().filter(|d| d.is_accepted()) {
        for predecessor in predecessors(knowledge, successor) {
            if predecessor.status != Status::Replaced {
                violations.push(violation(
                    predecessor.id.clone(),
                    Attribute::Status,
                    format!(
                        "{} is accepted and replaces this decision: set its status to `replaced`",
                        successor.id
                    ),
                ));
            }
        }
    }
    violations
}

fn a_replaced_decision_has_an_accepted_successor(knowledge: &Knowledge) -> Vec<Violation> {
    let mut led_to_an_accepted_decision: BTreeSet<&DecisionId> = BTreeSet::new();
    let mut successors: Vec<&Decision> = knowledge
        .decisions()
        .filter(|decision| decision.is_accepted())
        .collect();
    while let Some(successor) = successors.pop() {
        for predecessor in predecessors(knowledge, successor) {
            if led_to_an_accepted_decision.insert(&predecessor.id)
                && predecessor.status == Status::Replaced
            {
                successors.push(predecessor);
            }
        }
    }
    knowledge
        .decisions()
        .filter(|decision| {
            decision.status == Status::Replaced
                && !led_to_an_accepted_decision.contains(&decision.id)
        })
        .map(|decision| {
            violation(
                decision.id.clone(),
                Attribute::Status,
                "the status is `replaced`, but no accepted decision replaces it",
            )
        })
        .collect()
}

fn a_gate_enforces_decisions_in_force(knowledge: &Knowledge) -> Vec<Violation> {
    let mut violations = Vec::new();
    for gate in knowledge.gates() {
        for target in gate.enforces.as_slice() {
            match knowledge.decision(target) {
                None if knowledge.is_absent(&target.clone().into()) => violations.push(violation(
                    gate.id.clone(),
                    Attribute::Enforces,
                    format!("it enforces `{target}`, which does not exist"),
                )),
                None => {}
                Some(decision) if !decision.is_in_force() => violations.push(violation(
                    gate.id.clone(),
                    Attribute::Enforces,
                    format!(
                        "it enforces {target}, which is {}: an orphan gate checks a rule nobody follows",
                        decision.status
                    ),
                )),
                Some(_) => {}
            }
        }
    }
    violations
}

fn a_gate_is_proven_again_after_an_amendment(knowledge: &Knowledge) -> Vec<Violation> {
    let mut violations = Vec::new();
    for gate in knowledge.gates() {
        for target in gate.enforces.as_slice() {
            let Some(amended) = knowledge
                .decision(target)
                .and_then(|decision| decision.amended.as_ref())
            else {
                continue;
            };
            if gate.was_seen_failing_since(amended) {
                continue;
            }
            let last_seen = match &gate.proven {
                Proof::Never => "it was never seen failing".to_string(),
                Proof::On(day) => format!("it was last seen failing on {day}"),
            };
            violations.push(violation(
                gate.id.clone(),
                Attribute::Proven,
                format!(
                    "it enforces {target}, amended on {amended}, but {last_seen}: inject a violation of the amended rule, watch the gate fail and record that day in `proven` (D-0005, D-0042)"
                ),
            ));
        }
    }
    violations
}

fn a_ticket_applies_to_a_scope(knowledge: &Knowledge) -> Vec<Violation> {
    knowledge
        .tickets()
        .filter(|ticket| knowledge.is_absent(&ticket.scope.clone().into()))
        .map(|ticket| {
            violation(
                ticket.id.clone(),
                Attribute::Scope,
                format!("`{}` is not a scope", ticket.scope),
            )
        })
        .collect()
}

fn a_ticket_names_decisions_that_exist(knowledge: &Knowledge) -> Vec<Violation> {
    let mut violations = Vec::new();
    for ticket in knowledge.tickets() {
        for decision in &ticket.decisions {
            if knowledge.is_absent(&decision.clone().into()) {
                violations.push(violation(
                    ticket.id.clone(),
                    Attribute::Decisions,
                    format!("it names `{decision}`, which does not exist"),
                ));
            }
        }
    }
    violations
}

fn a_ticket_comes_after_other_tickets(knowledge: &Knowledge) -> Vec<Violation> {
    let mut violations = Vec::new();
    for ticket in knowledge.tickets() {
        for earlier in &ticket.after {
            if *earlier == ticket.id {
                violations.push(violation(
                    ticket.id.clone(),
                    Attribute::After,
                    "a ticket cannot come after itself",
                ));
            } else if knowledge.is_absent(&earlier.clone().into()) {
                violations.push(violation(
                    ticket.id.clone(),
                    Attribute::After,
                    format!("it comes after `{earlier}`, which does not exist"),
                ));
            }
        }
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::DecisionId;
    use crate::domain::TicketText;
    use crate::domain::{
        AtLeastOne, Day, DecisionText, Gate, GateId, Origin, Proof, Scope, Ticket, TicketId,
        TicketStatus,
    };

    fn scope(id: &str, inherits: Option<&str>) -> Scope {
        Scope {
            id: ScopeId::parse(id).unwrap(),
            title: id.to_string(),
            owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                .unwrap(),
            paths: AtLeastOne::from_vec(vec![crate::domain::PathPattern::parse("**").unwrap()])
                .unwrap(),
            inherits: inherits.map(|parent| ScopeId::parse(parent).unwrap()),
        }
    }

    fn decision(id: &str, status: Status, scope: &str, replaces: &[&str]) -> Decision {
        Decision {
            id: DecisionId::parse(id).unwrap(),
            title: id.to_string(),
            status,
            scope: ScopeId::parse(scope).unwrap(),
            origin: Origin::Stated,
            date: Day::parse("2026-12-20").unwrap(),
            amended: None,
            replaces: replaces
                .iter()
                .map(|target| DecisionId::parse(target).unwrap())
                .collect(),
            text: DecisionText::default(),
        }
    }

    fn gate(id: &str, enforces: &[&str]) -> Gate {
        let enforces = enforces
            .iter()
            .map(|target| DecisionId::parse(target).unwrap())
            .collect();
        Gate {
            id: GateId::parse(id).unwrap(),
            title: id.to_string(),
            enforces: AtLeastOne::from_vec(enforces).unwrap(),
            command: "cargo test".to_string(),
            proven: Proof::Never,
            written_proof: String::new(),
        }
    }

    fn ticket(id: &str, scope: &str, decisions: &[&str], after: &[&str]) -> Ticket {
        Ticket {
            id: TicketId::parse(id).unwrap(),
            title: id.to_string(),
            status: TicketStatus::Todo,
            scope: ScopeId::parse(scope).unwrap(),
            date: Day::parse("2026-12-21").unwrap(),
            decisions: decisions
                .iter()
                .map(|decision| DecisionId::parse(decision).unwrap())
                .collect(),
            after: after
                .iter()
                .map(|earlier| TicketId::parse(earlier).unwrap())
                .collect(),
            abandoned_for: Vec::new(),
            text: TicketText::default(),
        }
    }

    fn sound_knowledge() -> Knowledge {
        let mut knowledge = Knowledge::default();
        knowledge.add_scope(scope("cross-cutting", None)).unwrap();
        knowledge
            .add_scope(scope("billing", Some("cross-cutting")))
            .unwrap();
        knowledge
            .add_decision(decision("D-0001", Status::Replaced, "billing", &[]))
            .unwrap();
        knowledge
            .add_decision(decision("D-0002", Status::Accepted, "billing", &["D-0001"]))
            .unwrap();
        knowledge.add_gate(gate("cents-only", &["D-0002"])).unwrap();
        knowledge
            .add_ticket(ticket("T-0001", "billing", &["D-0002"], &[]))
            .unwrap();
        knowledge
            .add_ticket(ticket("T-0002", "billing", &[], &["T-0001"]))
            .unwrap();
        knowledge
    }

    fn messages(knowledge: &Knowledge) -> Vec<String> {
        violations(knowledge)
            .into_iter()
            .map(|violation| format!("{}: {}", violation.subject, violation.message))
            .collect()
    }

    #[test]
    fn sound_knowledge_breaks_no_rule() {
        assert_eq!(messages(&sound_knowledge()), Vec::<String>::new());
    }

    #[test]
    fn a_decision_cannot_apply_to_a_scope_nobody_defined() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_decision(decision("D-0003", Status::Proposed, "invoicing", &[]))
            .unwrap();
        assert_eq!(messages(&knowledge), ["D-0003: `invoicing` is not a scope"]);
    }

    #[test]
    fn a_reference_to_an_unreadable_item_is_not_reported_as_missing() {
        let mut knowledge = sound_knowledge();
        knowledge.note_unreadable(ScopeId::parse("invoicing").unwrap().into());
        knowledge
            .add_decision(decision("D-0003", Status::Proposed, "invoicing", &[]))
            .unwrap();
        assert_eq!(messages(&knowledge), Vec::<String>::new());
    }

    #[test]
    fn scopes_cannot_inherit_in_a_circle() {
        let mut knowledge = Knowledge::default();
        knowledge.add_scope(scope("a", Some("b"))).unwrap();
        knowledge.add_scope(scope("b", Some("a"))).unwrap();
        assert_eq!(
            messages(&knowledge),
            [
                "a: its chain of `inherits` loops back on itself",
                "b: its chain of `inherits` loops back on itself"
            ]
        );
    }

    #[test]
    fn an_accepted_successor_requires_its_predecessor_to_be_replaced() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_decision(decision("D-0003", Status::Accepted, "billing", &[]))
            .unwrap();
        knowledge
            .add_decision(decision("D-0004", Status::Accepted, "billing", &["D-0003"]))
            .unwrap();
        assert_eq!(
            messages(&knowledge),
            ["D-0003: D-0004 is accepted and replaces this decision: set its status to `replaced`"]
        );
    }

    #[test]
    fn a_proposed_successor_does_not_replace_anything_yet() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_decision(decision("D-0003", Status::Replaced, "billing", &[]))
            .unwrap();
        knowledge
            .add_decision(decision("D-0004", Status::Proposed, "billing", &["D-0003"]))
            .unwrap();
        assert_eq!(
            messages(&knowledge),
            ["D-0003: the status is `replaced`, but no accepted decision replaces it"]
        );
    }

    #[test]
    fn a_decision_whose_successor_was_replaced_later_stays_replaced() {
        let mut knowledge = sound_knowledge();
        for (id, status, replaces) in [
            ("D-0003", Status::Replaced, &[][..]),
            ("D-0004", Status::Replaced, &["D-0003"]),
            ("D-0005", Status::Accepted, &["D-0004"]),
        ] {
            knowledge
                .add_decision(decision(id, status, "billing", replaces))
                .unwrap();
        }
        assert!(
            messages(&knowledge).is_empty(),
            "{:?}",
            messages(&knowledge)
        );
    }

    #[test]
    fn decisions_that_only_replace_each_other_have_no_accepted_successor() {
        let mut knowledge = sound_knowledge();
        for (id, replaces) in [("D-0003", "D-0004"), ("D-0004", "D-0003")] {
            knowledge
                .add_decision(decision(id, Status::Replaced, "billing", &[replaces]))
                .unwrap();
        }
        assert_eq!(
            messages(&knowledge),
            [
                "D-0003: the status is `replaced`, but no accepted decision replaces it",
                "D-0004: the status is `replaced`, but no accepted decision replaces it"
            ]
        );
    }

    #[test]
    fn a_decision_cannot_replace_itself() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_decision(decision("D-0003", Status::Accepted, "billing", &["D-0003"]))
            .unwrap();
        assert_eq!(
            messages(&knowledge),
            ["D-0003: a decision cannot replace itself"]
        );
    }

    #[test]
    fn a_gate_cannot_enforce_a_decision_that_is_no_longer_in_force() {
        let mut knowledge = sound_knowledge();
        knowledge.add_gate(gate("old-rule", &["D-0001"])).unwrap();
        assert_eq!(
            messages(&knowledge),
            [
                "old-rule: it enforces D-0001, which is replaced: an orphan gate checks a rule nobody follows"
            ]
        );
    }

    #[test]
    fn a_ticket_points_at_things_that_exist() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_ticket(ticket("T-0003", "invoicing", &["D-0042"], &["T-0042"]))
            .unwrap();
        assert_eq!(
            messages(&knowledge),
            [
                "T-0003: `invoicing` is not a scope",
                "T-0003: it names `D-0042`, which does not exist",
                "T-0003: it comes after `T-0042`, which does not exist"
            ]
        );
    }

    #[test]
    fn a_ticket_cannot_come_after_itself() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_ticket(ticket("T-0003", "billing", &[], &["T-0003"]))
            .unwrap();
        assert_eq!(
            messages(&knowledge),
            ["T-0003: a ticket cannot come after itself"]
        );
    }

    fn amended(id: &str, status: Status, on: &str) -> Decision {
        Decision {
            amended: Some(Day::parse(on).unwrap()),
            ..decision(id, status, "billing", &[])
        }
    }

    fn proven(id: &str, enforces: &[&str], proof: &str) -> Gate {
        Gate {
            proven: Proof::parse(proof).unwrap(),
            written_proof: String::new(),
            ..gate(id, enforces)
        }
    }

    #[test]
    fn a_decision_cannot_be_amended_before_it_was_written() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_decision(amended("D-0003", Status::Proposed, "2026-12-19"))
            .unwrap();
        knowledge
            .add_decision(amended("D-0004", Status::Proposed, "2026-12-20"))
            .unwrap();
        assert_eq!(
            messages(&knowledge),
            [
                "D-0003: it is amended on 2026-12-19, earlier than 2026-12-20, the `date` on which it was written"
            ]
        );
    }

    #[test]
    fn a_gate_is_proven_again_once_a_decision_it_enforces_is_amended() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_decision(amended("D-0003", Status::Accepted, "2026-12-21"))
            .unwrap();
        knowledge
            .add_gate(proven("stale", &["D-0003"], "2026-12-20"))
            .unwrap();
        knowledge
            .add_gate(proven("unproven", &["D-0002", "D-0003"], "never"))
            .unwrap();
        knowledge
            .add_gate(proven("same-day", &["D-0003"], "2026-12-21"))
            .unwrap();
        knowledge
            .add_gate(proven("later", &["D-0003"], "2026-12-22"))
            .unwrap();
        assert_eq!(
            messages(&knowledge),
            [
                "stale: it enforces D-0003, amended on 2026-12-21, but it was last seen failing on 2026-12-20: inject a violation of the amended rule, watch the gate fail and record that day in `proven` (D-0005, D-0042)",
                "unproven: it enforces D-0003, amended on 2026-12-21, but it was never seen failing: inject a violation of the amended rule, watch the gate fail and record that day in `proven` (D-0005, D-0042)"
            ]
        );
    }

    #[test]
    fn a_gate_enforcing_a_decision_never_amended_may_stay_unproven() {
        let mut knowledge = sound_knowledge();
        knowledge
            .add_gate(proven("unproven", &["D-0002"], "never"))
            .unwrap();
        assert_eq!(messages(&knowledge), Vec::<String>::new());
    }

    #[test]
    fn the_same_identity_cannot_be_added_twice() {
        let mut knowledge = sound_knowledge();
        let again = knowledge.add_scope(scope("billing", None));
        assert_eq!(
            again,
            Err(crate::domain::AlreadyKnown(
                ScopeId::parse("billing").unwrap().into()
            ))
        );
    }
}
