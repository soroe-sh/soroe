use soroe_core::application::Report;
use soroe_core::domain::{Decision, DecisionId, Knowledge, Status};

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
    let ids = |decisions: Vec<&Decision>| -> Vec<DecisionId> {
        decisions
            .into_iter()
            .map(|later| later.id.clone())
            .collect()
    };
    let replaced_by = ids(knowledge.decisions_replacing(&decision.id));
    let proposed_replacements = ids(knowledge.decisions_proposing_to_replace(&decision.id));
    let mut rows = vec![
        ("Status", decision_status(decision.status)),
        ("Scope", scope_link(&decision.scope)),
        ("Origin", Html::text(&decision.origin.to_string())),
        ("Date", Html::text(&decision.date.to_string())),
        ("Gates", gates_of(knowledge, decision)),
        (
            what_its_list_does(decision.status),
            decision_links_with_titles(knowledge, &decision.replaces),
        ),
        (
            "Replaced by",
            decision_links_with_titles(knowledge, &replaced_by),
        ),
    ];
    if let Some(amended) = &decision.amended {
        rows.insert(4, ("Amended", Html::text(&amended.to_string())));
    }
    if !proposed_replacements.is_empty() {
        rows.push((
            "Proposed replacement",
            decision_links_with_titles(knowledge, &proposed_replacements),
        ));
    }
    let mut html = facts(rows);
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

fn what_its_list_does(status: Status) -> &'static str {
    match status {
        Status::Accepted | Status::Replaced => "Replaces",
        Status::Proposed => "Proposes to replace",
        Status::Rejected => "Proposed to replace",
    }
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

    fn row(html: &str, term: &str) -> String {
        let start = format!("<dt>{term}</dt><dd>");
        let from = html
            .find(&start)
            .unwrap_or_else(|| panic!("no {term} in {html}"));
        let rest = &html[from + start.len()..];
        rest[..rest.find("</dd>").unwrap()].to_string()
    }

    #[test]
    fn an_accepted_decision_that_lists_another_is_shown_as_replacing_it() {
        let html = page("/decisions/D-0002").unwrap().content.into_string();
        let replaced_by = row(&html, "Replaced by");
        assert!(
            replaced_by.contains("<a href=\"/decisions/D-0003\" class=\"id\">D-0003</a>"),
            "{replaced_by}"
        );
        assert!(replaced_by.contains("status accepted"), "{replaced_by}");
        assert!(!html.contains("Proposed replacement"), "{html}");
        let replaces = row(
            &page("/decisions/D-0003").unwrap().content.into_string(),
            "Replaces",
        );
        assert!(
            replaces.contains("D-0002</a> Offsets for pages"),
            "{replaces}"
        );
        assert!(replaces.contains("status replaced"), "{replaces}");
    }

    #[test]
    fn a_proposed_decision_that_lists_another_is_only_a_proposed_replacement() {
        let html = page("/decisions/D-0001").unwrap().content.into_string();
        let replaced_by = row(&html, "Replaced by");
        assert!(!replaced_by.contains("D-0005"), "{replaced_by}");
        assert!(replaced_by.contains("None"), "{replaced_by}");
        let proposed = row(&html, "Proposed replacement");
        assert!(
            proposed
                .contains("<a href=\"/decisions/D-0005\" class=\"id\">D-0005</a> Amounts in mills"),
            "{proposed}"
        );
        assert!(proposed.contains("status proposed"), "{proposed}");
        let own = page("/decisions/D-0005").unwrap().content.into_string();
        let proposes = row(&own, "Proposes to replace");
        assert!(
            proposes.contains("D-0001</a> Amounts in cents"),
            "{proposes}"
        );
        assert!(proposes.contains("status accepted"), "{proposes}");
        assert!(!own.contains("<dt>Replaces</dt>"), "{own}");
    }

    #[test]
    fn an_amended_decision_shows_the_day_of_its_amendment_after_its_date() {
        let report = sound();
        let id = DecisionId::parse("D-0003").unwrap();
        let mut decision = report.knowledge.decision(&id).cloned().unwrap();
        assert!(
            !page("/decisions/D-0003")
                .unwrap()
                .content
                .into_string()
                .contains("<dt>Amended</dt>")
        );
        decision.amended = soroe_core::domain::Day::parse("2026-12-22");
        let html = shown(&report.knowledge, &decision).into_string();
        assert_eq!(row(&html, "Amended"), "2026-12-22");
        assert!(
            html.find("<dt>Date</dt>") < html.find("<dt>Amended</dt>"),
            "{html}"
        );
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
