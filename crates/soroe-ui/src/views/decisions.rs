use soroe_core::application::Report;

use super::html::Html;
use super::parts::{decision_link, decision_status, gates_of, paragraph, scope_link, table};
use super::{Page, Section, View};
use crate::addresses;

pub const SECTION: Section = Section {
    label: "Decisions",
    initial: "D",
    address: addresses::DECISIONS,
};

pub struct Decisions;

impl Page for Decisions {
    fn section(&self) -> Section {
        SECTION
    }

    fn answer(&self, path: &str, report: &Report) -> Option<View> {
        (path == addresses::DECISIONS).then(|| View {
            title: "Decisions".to_string(),
            content: listed(report),
        })
    }
}

fn listed(report: &Report) -> Html {
    let knowledge = &report.knowledge;
    let rows: Vec<Vec<Html>> = knowledge
        .decisions()
        .map(|decision| {
            vec![
                decision_link(&decision.id),
                Html::text(&decision.title),
                decision_status(decision.status),
                scope_link(&decision.scope),
                gates_of(knowledge, decision),
            ]
        })
        .collect();
    if rows.is_empty() {
        return paragraph("No decision is written yet.");
    }
    let without_gate = knowledge.decisions_without_gate().len();
    let summary = match without_gate {
        0 => "Every decision in force is enforced by a gate.".to_string(),
        1 => "1 decision in force is enforced by no gate.".to_string(),
        count => format!("{count} decisions in force are enforced by no gate."),
    };
    paragraph(&summary).and(table(
        "Decisions",
        &["Id", "Title", "Status", "Scope", "Gates"],
        rows,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{HOSTILE, HOSTILE_ESCAPED, empty, sound};

    fn listed_in(report: &Report) -> String {
        Decisions
            .answer("/decisions", report)
            .unwrap()
            .content
            .into_string()
    }

    #[test]
    fn each_decision_shows_its_status_scope_and_gates() {
        let html = listed_in(&sound());
        for expected in [
            "<th scope=\"row\" data-label=\"Id\"><a href=\"/decisions/D-0001\" class=\"id\">D-0001</a></th>",
            "<td data-label=\"Title\">Amounts in cents</td>",
            "accepted",
            "<a href=\"/scopes#scope-billing\" class=\"id\">billing</a>",
            "<a href=\"/gates#gate-no-float-money\" class=\"id\">no-float-money</a>",
            "<th scope=\"col\">Gates</th>",
        ] {
            assert!(html.contains(expected), "{expected} is not in {html}");
        }
    }

    #[test]
    fn a_decision_in_force_without_a_gate_is_marked_and_counted() {
        let html = listed_in(&sound());
        assert_eq!(html.matches("No gate").count(), 1, "{html}");
        assert!(html.contains("1 decision in force is enforced by no gate."));
    }

    #[test]
    fn a_title_is_escaped() {
        let html = listed_in(&sound());
        assert!(!html.contains(HOSTILE));
        assert!(html.contains(HOSTILE_ESCAPED));
    }

    #[test]
    fn an_empty_repository_says_so() {
        assert!(listed_in(&empty()).contains("No decision is written yet."));
    }
}
