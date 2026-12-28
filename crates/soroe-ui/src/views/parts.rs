use soroe_core::domain::{
    Decision, DecisionId, GateId, Knowledge, Proof, ScopeId, Status, TicketId, TicketStatus,
};

use super::html::Html;
use crate::addresses;

pub fn id_link(href: &str, id: &str) -> Html {
    Html::element("a", &[("href", href), ("class", "id")], Html::text(id))
}

pub fn ticket_link(id: &TicketId) -> Html {
    id_link(&addresses::ticket(id), id.as_str())
}

pub fn decision_link(id: &DecisionId) -> Html {
    id_link(&addresses::decision(id), id.as_str())
}

pub fn gate_link(id: &GateId) -> Html {
    id_link(&addresses::gate(id), id.as_str())
}

pub fn scope_link(id: &ScopeId) -> Html {
    id_link(&addresses::scope(id), id.as_str())
}

pub fn joined(pieces: Vec<Html>, separator: &'static str) -> Html {
    let mut html = Html::default();
    for (position, piece) in pieces.into_iter().enumerate() {
        if position > 0 {
            html.push(Html::markup(separator));
        }
        html.push(piece);
    }
    html
}

pub fn or_none(pieces: Vec<Html>) -> Html {
    if pieces.is_empty() {
        return Html::element("span", &[("class", "muted")], Html::text("None"));
    }
    joined(pieces, ", ")
}

pub fn decision_links_with_titles(knowledge: &Knowledge, ids: &[DecisionId]) -> Html {
    let items: Vec<Html> = ids
        .iter()
        .map(|id| {
            let title = knowledge
                .decision(id)
                .map(|decision| {
                    Html::text(&format!(" {} ", decision.title))
                        .and(decision_status(decision.status))
                })
                .unwrap_or_default();
            Html::element("li", &[], decision_link(id).and(title))
        })
        .collect();
    if items.is_empty() {
        return or_none(Vec::new());
    }
    Html::element("ul", &[("class", "plain")], items.into_iter().collect())
}

pub fn mark(symbol: &'static str, class: &'static str, label: &str) -> Html {
    Html::element(
        "span",
        &[("class", class)],
        Html::element("span", &[("aria-hidden", "true")], Html::text(symbol))
            .and(Html::text(&format!(" {label}"))),
    )
}

pub fn ticket_status(status: TicketStatus) -> Html {
    let (symbol, class) = match status {
        TicketStatus::Todo => ("○", "status todo"),
        TicketStatus::InProgress => ("▶", "status in-progress"),
        TicketStatus::NeedsHuman => ("▲", "status needs-human"),
        TicketStatus::Done => ("✓", "status done"),
        TicketStatus::Abandoned => ("✕", "status abandoned"),
    };
    mark(symbol, class, status.heading())
}

pub fn decision_status(status: Status) -> Html {
    let (symbol, class) = match status {
        Status::Proposed => ("◇", "status proposed"),
        Status::Accepted => ("✓", "status accepted"),
        Status::Replaced => ("↷", "status replaced"),
        Status::Rejected => ("✕", "status rejected"),
    };
    mark(symbol, class, &status.to_string())
}

pub fn gates_of(knowledge: &Knowledge, decision: &Decision) -> Html {
    if knowledge.is_in_force_without_gate(decision) {
        return mark("▲", "warning", "No gate");
    }
    let gates: Vec<Html> = knowledge
        .gates_enforcing(&decision.id)
        .into_iter()
        .map(|gate| gate_link(&gate.id))
        .collect();
    or_none(gates)
}

pub fn proof(proven: &Proof) -> Html {
    match proven {
        Proof::Never => mark("▲", "warning", "Never proven"),
        Proof::On(day) => Html::element("time", &[], Html::text(&day.to_string())),
    }
}

pub fn facts(rows: Vec<(&'static str, Html)>) -> Html {
    let rows: Html = rows
        .into_iter()
        .map(|(term, description)| {
            Html::element(
                "div",
                &[],
                Html::element("dt", &[], Html::text(term)).and(Html::element(
                    "dd",
                    &[],
                    description,
                )),
            )
        })
        .collect();
    Html::element("dl", &[("class", "facts")], rows)
}

pub fn table(caption: &str, headers: &[&str], rows: Vec<Vec<Html>>) -> Html {
    let head: Html = headers
        .iter()
        .map(|header| Html::element("th", &[("scope", "col")], Html::text(header)))
        .collect();
    let body: Html = rows
        .into_iter()
        .map(|cells| {
            let cells: Html = cells
                .into_iter()
                .enumerate()
                .map(|(column, cell)| {
                    let label = headers.get(column).copied().unwrap_or_default();
                    if column == 0 {
                        Html::element("th", &[("scope", "row"), ("data-label", label)], cell)
                    } else {
                        Html::element("td", &[("data-label", label)], cell)
                    }
                })
                .collect();
            Html::element("tr", &[], cells)
        })
        .collect();
    let table = Html::element(
        "table",
        &[],
        Html::element(
            "caption",
            &[("class", "visually-hidden")],
            Html::text(caption),
        )
        .and(Html::element("thead", &[], Html::element("tr", &[], head)))
        .and(Html::element("tbody", &[], body)),
    );
    Html::element(
        "div",
        &[
            ("class", "table-scroll"),
            ("role", "region"),
            ("aria-label", caption),
            ("tabindex", "0"),
        ],
        table,
    )
}

pub fn paragraph(text: &str) -> Html {
    Html::element("p", &[], Html::text(text))
}

pub fn section(heading_id: &str, heading: Html, content: Html) -> Html {
    Html::element(
        "section",
        &[("aria-labelledby", heading_id)],
        Html::element("h2", &[("id", heading_id)], heading).and(content),
    )
}
