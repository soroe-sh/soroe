use soroe_core::application::Report;

use super::html::Html;
use super::parts::{decision_link, joined, paragraph, proof, table};
use super::{Page, Section, View};
use crate::addresses;

pub const SECTION: Section = Section {
    label: "Gates",
    initial: "G",
    address: addresses::GATES,
};

pub struct Gates;

impl Page for Gates {
    fn section(&self) -> Section {
        SECTION
    }

    fn answer(&self, path: &str, report: &Report) -> Option<View> {
        (path == addresses::GATES).then(|| View {
            title: "Gates".to_string(),
            content: listed(report),
        })
    }
}

fn listed(report: &Report) -> Html {
    let knowledge = &report.knowledge;
    let rows: Vec<Vec<Html>> = knowledge
        .gates()
        .map(|gate| {
            let enforces = gate.enforces.as_slice().iter().map(decision_link).collect();
            vec![
                Html::element(
                    "span",
                    &[("id", &addresses::gate_anchor(&gate.id)), ("class", "id")],
                    Html::text(gate.id.as_str()),
                ),
                Html::text(&gate.title),
                Html::element("code", &[("class", "command")], Html::text(&gate.command)),
                joined(enforces, ", "),
                proof(&gate.proven),
            ]
        })
        .collect();
    if rows.is_empty() {
        return paragraph("No gate is registered yet.");
    }
    let never = knowledge.gates_never_seen_failing().len();
    let summary = match never {
        0 => "Every gate has been seen failing on a known violation.".to_string(),
        1 => "1 gate has never been seen failing, so it proves nothing yet.".to_string(),
        count => format!("{count} gates have never been seen failing, so they prove nothing yet."),
    };
    paragraph(&summary).and(table(
        "Gates",
        &["Id", "Title", "Command", "Enforces", "Last seen failing"],
        rows,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{empty, sound};

    fn listed_in(report: &Report) -> String {
        Gates
            .answer("/gates", report)
            .unwrap()
            .content
            .into_string()
    }

    #[test]
    fn each_gate_shows_its_command_decisions_and_proof() {
        let html = listed_in(&sound());
        for expected in [
            "<span id=\"gate-no-float-money\" class=\"id\">no-float-money</span>",
            "<code class=\"command\">cargo test --test no-float-money</code>",
            "<a href=\"/decisions/D-0001\" class=\"id\">D-0001</a>",
            "<time>2026-11-12</time>",
        ] {
            assert!(html.contains(expected), "{expected} is not in {html}");
        }
    }

    #[test]
    fn a_gate_never_proven_is_marked_and_counted() {
        let html = listed_in(&sound());
        assert_eq!(html.matches("Never proven").count(), 1);
        assert!(html.contains("1 gate has never been seen failing"));
    }

    #[test]
    fn an_empty_repository_says_so() {
        assert!(listed_in(&empty()).contains("No gate is registered yet."));
    }
}
