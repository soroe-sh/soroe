use soroe_core::application::Report;
use soroe_core::domain::{Decision, Knowledge};

use super::html::Html;
use super::parts::{
    decision_links_with_titles, decision_status, facts, gates_of, paragraph, scope_link, section,
};
use super::prose::blocks;
use super::{Page, Section, View, decisions};
use crate::addresses;

pub struct DecisionPage;

impl Page for DecisionPage {
    fn section(&self) -> Section {
        decisions::SECTION
    }

    fn answer(&self, path: &str, report: &Report) -> Option<View> {
        let id = addresses::decision_named_by(path)?;
        let decision = report.knowledge.decision(&id)?;
        Some(View {
            title: format!("{}: {}", decision.id, decision.title),
            content: shown(&report.knowledge, decision),
        })
    }
}

fn shown(knowledge: &Knowledge, decision: &Decision) -> Html {
    let replaced_by: Vec<_> = knowledge
        .decisions_replacing(&decision.id)
        .into_iter()
        .map(|later| later.id.clone())
        .collect();
    let mut html = facts(vec![
        ("Status", decision_status(decision.status)),
        ("Scope", scope_link(&decision.scope)),
        ("Origin", Html::text(&decision.origin.to_string())),
        ("Date", Html::text(&decision.date.to_string())),
        ("Gates", gates_of(knowledge, decision)),
        (
            "Replaces",
            decision_links_with_titles(knowledge, &decision.replaces),
        ),
        (
            "Replaced by",
            decision_links_with_titles(knowledge, &replaced_by),
        ),
    ]);
    for (id, heading, text) in [
        ("decision", "Decision", &decision.text.decision),
        ("why", "Why", &decision.text.why),
        ("check", "Check", &decision.text.check),
    ] {
        let content = if text.is_empty() {
            paragraph("Nothing is written here.")
        } else {
            blocks(text)
        };
        html.push(section(id, Html::text(heading), content));
    }
    html
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{HOSTILE, HOSTILE_ESCAPED, sound};

    fn page(path: &str) -> Option<View> {
        DecisionPage.answer(path, &sound())
    }

    #[test]
    fn a_decision_shows_its_text_and_what_it_replaces() {
        let view = page("/decisions/D-0003").unwrap();
        let html = view.content.into_string();
        for expected in [
            "<a href=\"/decisions/D-0002\" class=\"id\">D-0002</a> Offsets for pages",
            "<a href=\"/gates#gate-cursor-only\" class=\"id\">cursor-only</a>",
            "<p>Because.</p>",
            "<p>None yet.</p>",
            "<h2 id=\"why\">Why</h2>",
        ] {
            assert!(html.contains(expected), "{expected} is not in {html}");
        }
    }

    #[test]
    fn a_decision_shows_what_replaces_it() {
        let html = page("/decisions/D-0002").unwrap().content.into_string();
        assert!(html.contains("Replaced by"));
        assert!(html.contains("<a href=\"/decisions/D-0003\" class=\"id\">D-0003</a>"));
        assert!(html.contains("replaced"));
    }

    #[test]
    fn the_text_and_the_title_are_escaped() {
        let view = page("/decisions/D-0003").unwrap();
        assert_eq!(view.title, format!("D-0003: {HOSTILE}"));
        let html = view.content.into_string();
        assert!(!html.contains(HOSTILE));
        assert!(html.contains(HOSTILE_ESCAPED));
    }

    #[test]
    fn a_decision_in_force_without_a_gate_is_marked() {
        let html = page("/decisions/D-0004").unwrap().content.into_string();
        assert!(html.contains("No gate"));
    }

    #[test]
    fn an_unknown_decision_is_no_page() {
        assert!(page("/decisions/D-0099").is_none());
        assert!(page("/decisions/").is_none());
    }
}
