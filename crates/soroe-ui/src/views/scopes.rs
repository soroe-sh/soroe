use soroe_core::application::Report;
use soroe_core::domain::{Knowledge, Scope};

use super::html::Html;
use super::parts::{decision_link, decision_status, facts, joined, or_none, paragraph, scope_link};
use super::{Page, Section, View};
use crate::addresses;

pub const SECTION: Section = Section {
    label: "Scopes",
    initial: "S",
    address: addresses::SCOPES,
};

pub struct Scopes;

impl Page for Scopes {
    fn section(&self) -> Section {
        SECTION
    }

    fn answer(&self, path: &str, report: &Report) -> Option<View> {
        (path == addresses::SCOPES).then(|| View {
            title: "Scopes".to_string(),
            content: listed(&report.knowledge),
        })
    }
}

fn listed(knowledge: &Knowledge) -> Html {
    let scopes: Html = knowledge
        .scopes()
        .map(|scope| shown(knowledge, scope))
        .collect();
    if scopes.is_empty() {
        return paragraph("No scope is written yet.");
    }
    scopes
}

fn shown(knowledge: &Knowledge, scope: &Scope) -> Html {
    let anchor = addresses::scope_anchor(&scope.id);
    let owners = scope
        .owners
        .as_slice()
        .iter()
        .map(|owner| Html::text(owner.as_str()))
        .collect();
    let paths = scope
        .paths
        .as_slice()
        .iter()
        .map(|pattern| Html::element("code", &[], Html::text(&pattern.to_string())))
        .collect();
    let inherits = or_none(scope.inherits.iter().map(scope_link).collect());
    let in_force: Html = knowledge
        .decisions_in_force_in(&scope.id)
        .into_iter()
        .map(|decision| {
            Html::element(
                "li",
                &[],
                decision_link(&decision.id)
                    .and(Html::text(&format!(" {} ", decision.title)))
                    .and(decision_status(decision.status)),
            )
        })
        .collect();
    let in_force = if in_force.is_empty() {
        paragraph("No decision in force is written in this scope.")
    } else {
        Html::element("ul", &[("class", "plain")], in_force)
    };
    let heading = Html::element("span", &[("class", "id")], Html::text(scope.id.as_str()))
        .and(Html::text(&format!(" {}", scope.title)));
    Html::element(
        "section",
        &[("aria-labelledby", &anchor), ("class", "scope")],
        Html::element("h2", &[("id", &anchor)], heading)
            .and(facts(vec![
                ("Owners", joined(owners, ", ")),
                ("Paths", joined(paths, " ")),
                ("Inherits from", inherits),
            ]))
            .and(Html::element("h3", &[], Html::text("Decisions in force")))
            .and(in_force),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{empty, sound};

    fn listed_in(report: &Report) -> String {
        Scopes
            .answer("/scopes", report)
            .unwrap()
            .content
            .into_string()
    }

    #[test]
    fn each_scope_shows_its_owners_paths_parent_and_decisions() {
        let html = listed_in(&sound());
        for expected in [
            "<h2 id=\"scope-billing\"><span class=\"id\">billing</span> billing</h2>",
            "karim, lea",
            "<code>billing/**</code>",
            "<a href=\"/scopes#scope-cross-cutting\" class=\"id\">cross-cutting</a>",
            "<a href=\"/decisions/D-0001\" class=\"id\">D-0001</a> Amounts in cents",
        ] {
            assert!(html.contains(expected), "{expected} is not in {html}");
        }
    }

    #[test]
    fn only_the_scope_heading_carries_an_id() {
        let html = listed_in(&sound());
        assert!(html.contains("<h3>Decisions in force</h3>"), "{html}");
        assert!(!html.contains("-decisions\""), "{html}");
    }

    #[test]
    fn a_replaced_decision_is_not_in_force_in_its_scope() {
        let html = listed_in(&sound());
        assert!(!html.contains("D-0002"), "{html}");
    }

    #[test]
    fn an_empty_repository_says_so() {
        assert!(listed_in(&empty()).contains("No scope is written yet."));
    }
}
