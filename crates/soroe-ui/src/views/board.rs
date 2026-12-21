use soroe_core::application::Report;
use soroe_core::domain::{Ticket, TicketStatus};

use super::html::Html;
use super::parts::{scope_link, section, ticket_link, ticket_status};
use super::{Page, Section, View};
use crate::addresses;

pub const SECTION: Section = Section {
    label: "Board",
    initial: "B",
    address: addresses::BOARD,
};

pub struct Board;

impl Page for Board {
    fn section(&self) -> Section {
        SECTION
    }

    fn answer(&self, path: &str, report: &Report) -> Option<View> {
        (path == addresses::BOARD).then(|| View {
            title: "Board".to_string(),
            content: columns(report),
        })
    }
}

fn columns(report: &Report) -> Html {
    let columns: Html = TicketStatus::IN_BOARD_ORDER
        .into_iter()
        .map(|status| column(status, &report.knowledge.tickets_that_are(status)))
        .collect();
    Html::element("div", &[("class", "board")], columns)
}

fn column(status: TicketStatus, tickets: &[&Ticket]) -> Html {
    let heading_id = format!("column-{status}");
    let heading = ticket_status(status).and(Html::element(
        "span",
        &[("class", "count")],
        Html::text(&tickets.len().to_string()),
    ));
    let cards = if tickets.is_empty() {
        Html::element("p", &[("class", "muted")], Html::text("No ticket"))
    } else {
        Html::element(
            "ul",
            &[("class", "cards")],
            tickets.iter().map(|ticket| card(ticket)).collect(),
        )
    };
    Html::element(
        "div",
        &[("class", "column")],
        section(&heading_id, heading, cards),
    )
}

fn card(ticket: &Ticket) -> Html {
    Html::element(
        "li",
        &[("class", "card")],
        Html::element("p", &[("class", "card-id")], ticket_link(&ticket.id))
            .and(Html::element(
                "p",
                &[("class", "card-title")],
                Html::text(&ticket.title),
            ))
            .and(Html::element(
                "p",
                &[("class", "card-scope")],
                Html::markup("<span class=\"visually-hidden\">Scope </span>")
                    .and(scope_link(&ticket.scope)),
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{HOSTILE, HOSTILE_ESCAPED, empty, sound};

    fn board(report: &Report) -> String {
        Board.answer("/", report).unwrap().content.into_string()
    }

    #[test]
    fn answers_the_root_address_only() {
        assert!(Board.answer("/board", &sound()).is_none());
        assert!(Board.answer("/", &sound()).is_some());
    }

    #[test]
    fn the_columns_come_in_the_order_of_soroe_board() {
        let html = board(&sound());
        let positions: Vec<usize> = ["To do", "In progress", "Needs a human", "Done", "Abandoned"]
            .iter()
            .map(|heading| html.find(heading).unwrap())
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{html}");
    }

    #[test]
    fn each_ticket_shows_its_id_title_and_scope_as_links() {
        let html = board(&sound());
        assert!(html.contains("<a href=\"/tickets/T-0001\" class=\"id\">T-0001</a>"));
        assert!(html.contains("<p class=\"card-title\">Refunds</p>"));
        assert!(html.contains("<a href=\"/scopes#scope-billing\" class=\"id\">billing</a>"));
    }

    #[test]
    fn a_title_is_escaped() {
        let html = board(&sound());
        assert!(!html.contains(HOSTILE));
        assert!(html.contains(HOSTILE_ESCAPED));
    }

    #[test]
    fn an_empty_repository_shows_empty_columns() {
        let html = board(&empty());
        assert_eq!(html.matches("No ticket").count(), 5);
    }
}
