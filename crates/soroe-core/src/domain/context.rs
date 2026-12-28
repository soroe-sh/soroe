use std::cmp::Reverse;
use std::collections::BTreeSet;

use super::{Decision, Knowledge, RepositoryPath, Scope, ScopeId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub path: RepositoryPath,
    pub scopes: Vec<ContextScope>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextScope {
    pub scope: Scope,
    pub decisions: Vec<Decision>,
}

impl Context {
    pub fn belongs_to_no_scope(&self) -> bool {
        self.scopes.is_empty()
    }
}

impl Knowledge {
    pub fn context_of(&self, path: &RepositoryPath) -> Context {
        let mut reached: BTreeSet<&ScopeId> = BTreeSet::new();
        for scope in self.scopes().filter(|scope| scope.covers(path)) {
            reached.extend(self.lineage(scope).into_iter().map(|scope| &scope.id));
        }
        let mut scopes: Vec<&Scope> = reached
            .into_iter()
            .filter_map(|id| self.scope(id))
            .collect();
        scopes.sort_by_cached_key(|scope| (Reverse(self.lineage(scope).len()), &scope.id));
        Context {
            path: path.clone(),
            scopes: scopes
                .into_iter()
                .map(|scope| ContextScope {
                    scope: scope.clone(),
                    decisions: self
                        .decisions_in_force_in(&scope.id)
                        .into_iter()
                        .cloned()
                        .collect(),
                })
                .collect(),
        }
    }

    fn lineage<'a>(&'a self, scope: &'a Scope) -> Vec<&'a Scope> {
        let mut lineage = vec![scope];
        let mut seen = BTreeSet::from([&scope.id]);
        let mut next = scope.inherits.as_ref();
        while let Some(parent) = next.filter(|parent| seen.insert(*parent)) {
            let Some(parent) = self.scope(parent) else {
                break;
            };
            lineage.push(parent);
            next = parent.inherits.as_ref();
        }
        lineage
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AtLeastOne, Day, DecisionId, DecisionText, Origin, PathPattern, Status};

    fn scope(id: &str, paths: &[&str], inherits: Option<&str>) -> Scope {
        let paths = paths
            .iter()
            .map(|text| PathPattern::parse(text).unwrap())
            .collect();
        Scope {
            id: ScopeId::parse(id).unwrap(),
            title: id.to_string(),
            owners: AtLeastOne::from_vec(vec![crate::domain::Owner::parse("ana").unwrap()])
                .unwrap(),
            paths: AtLeastOne::from_vec(paths).unwrap(),
            inherits: inherits.map(|parent| ScopeId::parse(parent).unwrap()),
        }
    }

    fn decision(id: &str, status: Status, scope: &str) -> Decision {
        Decision {
            id: DecisionId::parse(id).unwrap(),
            title: id.to_string(),
            status,
            scope: ScopeId::parse(scope).unwrap(),
            origin: Origin::Stated,
            date: Day::parse("2026-12-21").unwrap(),
            amended: None,
            replaces: Vec::new(),
            text: DecisionText::default(),
        }
    }

    fn knowledge() -> Knowledge {
        let mut knowledge = Knowledge::default();
        knowledge
            .add_scope(scope("cross-cutting", &["src/**", "docs/**"], None))
            .unwrap();
        knowledge
            .add_scope(scope("billing", &["src/billing/**"], Some("cross-cutting")))
            .unwrap();
        knowledge
            .add_scope(scope(
                "invoices",
                &["src/billing/invoices/**"],
                Some("billing"),
            ))
            .unwrap();
        for (id, status, scope) in [
            ("D-0001", Status::Accepted, "cross-cutting"),
            ("D-0002", Status::Replaced, "cross-cutting"),
            ("D-0003", Status::Proposed, "billing"),
            ("D-0004", Status::Rejected, "billing"),
            ("D-0005", Status::Accepted, "invoices"),
        ] {
            knowledge.add_decision(decision(id, status, scope)).unwrap();
        }
        knowledge
    }

    fn summary(knowledge: &Knowledge, path: &str) -> Vec<(String, Vec<String>)> {
        knowledge
            .context_of(&RepositoryPath::parse(path).unwrap())
            .scopes
            .into_iter()
            .map(|in_context| {
                (
                    in_context.scope.id.to_string(),
                    in_context
                        .decisions
                        .iter()
                        .map(|decision| decision.id.to_string())
                        .collect(),
                )
            })
            .collect()
    }

    fn entry(scope: &str, decisions: &[&str]) -> (String, Vec<String>) {
        (
            scope.to_string(),
            decisions.iter().map(|id| id.to_string()).collect(),
        )
    }

    #[test]
    fn a_decision_of_the_parent_scope_reaches_a_file_of_the_child() {
        assert_eq!(
            summary(&knowledge(), "src/billing/refund.rs"),
            [
                entry("billing", &["D-0003"]),
                entry("cross-cutting", &["D-0001"])
            ]
        );
    }

    #[test]
    fn a_scope_comes_before_the_scope_it_inherits_from() {
        assert_eq!(
            summary(&knowledge(), "src/billing/invoices/pdf.rs"),
            [
                entry("invoices", &["D-0005"]),
                entry("billing", &["D-0003"]),
                entry("cross-cutting", &["D-0001"])
            ]
        );
    }

    #[test]
    fn two_unrelated_scopes_that_match_one_file_come_in_the_order_of_their_ids() {
        let mut knowledge = Knowledge::default();
        knowledge
            .add_scope(scope("broad", &["src/**"], None))
            .unwrap();
        knowledge
            .add_scope(scope("narrow", &["src/billing/**"], None))
            .unwrap();
        assert_eq!(
            summary(&knowledge, "src/billing/a.rs"),
            [entry("broad", &[]), entry("narrow", &[])]
        );
    }

    #[test]
    fn an_inherited_scope_is_listed_even_when_none_of_its_patterns_match() {
        let mut knowledge = Knowledge::default();
        knowledge
            .add_scope(scope("cross-cutting", &["README.md"], None))
            .unwrap();
        knowledge
            .add_scope(scope("billing", &["billing/**"], Some("cross-cutting")))
            .unwrap();
        assert_eq!(
            summary(&knowledge, "billing/a.rs"),
            [entry("billing", &[]), entry("cross-cutting", &[])]
        );
    }

    #[test]
    fn a_replaced_or_rejected_decision_does_not_apply() {
        let context = summary(&knowledge(), "src/billing/refund.rs");
        let applied: Vec<&String> = context.iter().flat_map(|(_, ids)| ids).collect();
        assert!(!applied.iter().any(|id| *id == "D-0002" || *id == "D-0004"));
    }

    #[test]
    fn a_path_outside_every_scope_gets_no_scope_and_no_decision() {
        let context = knowledge().context_of(&RepositoryPath::parse("Cargo.toml").unwrap());
        assert!(context.belongs_to_no_scope());
        assert_eq!(context.path.as_str(), "Cargo.toml");
    }

    #[test]
    fn a_loop_in_the_inheritance_does_not_stop_the_answer() {
        let mut knowledge = Knowledge::default();
        knowledge.add_scope(scope("a", &["**"], Some("b"))).unwrap();
        knowledge
            .add_scope(scope("b", &["b/**"], Some("a")))
            .unwrap();
        assert_eq!(summary(&knowledge, "x"), [entry("a", &[]), entry("b", &[])]);
    }
}
