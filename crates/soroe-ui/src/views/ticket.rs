use soroe_core::application::Report;
use soroe_core::domain::{Knowledge, Ticket, TicketId, TicketStatus};

use super::html::Html;
use super::parts::{
    decision_links_with_titles, facts, or_none, paragraph, scope_link, section, ticket_link,
    ticket_status,
};
use super::prose::{blocks, inline};
use super::{Page, Section, View, board};
use crate::addresses;

pub struct TicketPage;

impl Page for TicketPage {
    fn section(&self) -> Section {
        board::SECTION
    }

    fn answer(&self, path: &str, report: &Report) -> Option<View> {
        let id = addresses::ticket_named_by(path)?;
        let ticket = report.knowledge.ticket(&id)?;
        Some(View {
            title: format!("{}: {}", ticket.id, ticket.title),
            content: shown(&report.knowledge, ticket),
        })
    }
}

fn shown(knowledge: &Knowledge, ticket: &Ticket) -> Html {
    let mut html = facts(vec![
        ("Status", ticket_status(ticket.status)),
        ("Scope", scope_link(&ticket.scope)),
        ("Date", Html::text(&ticket.date.to_string())),
        (
            "Relies on",
            decision_links_with_titles(knowledge, &ticket.decisions),
        ),
        ("Comes after", earlier_tickets(knowledge, &ticket.after)),
    ]);
    let goal = if ticket.text.goal.is_empty() {
        paragraph("No goal is written.")
    } else {
        blocks(&ticket.text.goal)
    };
    html.push(section("goal", Html::text("Goal"), goal));
    html.push(section(
        "done-when",
        Html::text("Done when"),
        lines(&ticket.text.done_when, "No condition is written."),
    ));
    if ticket.status == TicketStatus::Abandoned || !ticket.abandoned_for.is_empty() {
        let reasons: Vec<String> = ticket
            .abandoned_for
            .iter()
            .map(ToString::to_string)
            .collect();
        html.push(section(
            "why-abandoned",
            Html::text("Why abandoned"),
            lines(&reasons, "No reason is written."),
        ));
    }
    html
}

fn earlier_tickets(knowledge: &Knowledge, ids: &[TicketId]) -> Html {
    if ids.is_empty() {
        return or_none(Vec::new());
    }
    let items: Html = ids
        .iter()
        .map(|id| {
            let known = knowledge
                .ticket(id)
                .map(|earlier| {
                    Html::text(&format!(" {} ", earlier.title)).and(ticket_status(earlier.status))
                })
                .unwrap_or_default();
            Html::element("li", &[], ticket_link(id).and(known))
        })
        .collect();
    Html::element("ul", &[("class", "plain")], items)
}

fn lines(lines: &[String], when_none: &str) -> Html {
    if lines.is_empty() {
        return paragraph(when_none);
    }
    Html::element(
        "ul",
        &[],
        lines
            .iter()
            .map(|line| Html::element("li", &[], inline(line)))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{HOSTILE, HOSTILE_ESCAPED, sound};

    fn page(path: &str) -> Option<View> {
        TicketPage.answer(path, &sound())
    }

    #[test]
    fn a_ticket_shows_its_goal_conditions_decisions_and_earlier_tickets() {
        let view = page("/tickets/T-0001").unwrap();
        assert_eq!(view.title, "T-0001: Refunds");
        let html = view.content.into_string();
        for expected in [
            "<p>The goal of <a href=\"/tickets/T-0001\" class=\"id\">T-0001</a>.</p>",
            "<li><a href=\"/tickets/T-0001\" class=\"id\">T-0001</a> is done.</li>",
            "<a href=\"/decisions/D-0001\" class=\"id\">D-0001</a> Amounts in cents",
            "<a href=\"/scopes#scope-billing\" class=\"id\">billing</a>",
            "In progress",
        ] {
            assert!(html.contains(expected), "{expected} is not in {html}");
        }
        assert!(!html.contains("Why abandoned"));
    }

    #[test]
    fn a_ticket_names_the_tickets_it_comes_after() {
        let html = page("/tickets/T-0002").unwrap().content.into_string();
        assert!(html.contains("<a href=\"/tickets/T-0001\" class=\"id\">T-0001</a> Refunds"));
    }

    #[test]
    fn an_abandoned_ticket_gives_its_reasons() {
        let html = page("/tickets/T-0003").unwrap().content.into_string();
        assert!(html.contains("Why abandoned"));
        assert!(html.contains(
            "<li>Superseded by <a href=\"/tickets/T-0002\" class=\"id\">T-0002</a>.</li>"
        ));
    }

    #[test]
    fn the_goal_is_escaped_and_the_title_is_left_to_the_layout() {
        let view = page("/tickets/T-0002").unwrap();
        assert_eq!(view.title, format!("T-0002: {HOSTILE}"));
        let html = view.content.into_string();
        assert!(!html.contains(HOSTILE));
        assert!(html.contains(HOSTILE_ESCAPED));
    }

    #[test]
    fn an_unknown_ticket_is_no_page() {
        assert!(page("/tickets/T-0099").is_none());
        assert!(page("/tickets/nope").is_none());
    }
}
