use std::fmt::Write as _;

use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::TicketsWithStatus;
use soroe_core::application::tickets_by_status;
use soroe_core::domain::Ticket;
use soroe_core::domain::TicketStatus;

use super::answers::no_answer;
use super::{Arguments, Effect, Tool, ToolDefinition, ToolResult};

const STATUS: &str = "status";

pub struct ListTickets<'a, S> {
    source: &'a S,
}

impl<'a, S: KnowledgeSource> ListTickets<'a, S> {
    pub fn reading(source: &'a S) -> Self {
        Self { source }
    }
}

impl<S: KnowledgeSource> Tool for ListTickets<'_, S> {
    fn definition(&self) -> ToolDefinition {
        let statuses: Vec<String> = TicketStatus::IN_BOARD_ORDER
            .iter()
            .map(ToString::to_string)
            .collect();
        ToolDefinition {
            name: "list_tickets",
            title: "List the tickets",
            description: "Lists the tickets of the repository, the work to do, grouped by status in the order of the board: todo, in-progress, needs-human, done, abandoned. Give a `status` to list only the tickets that have it. Work from a ticket, and do not edit the front matter of a ticket file yourself.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    STATUS: {
                        "type": "string",
                        "enum": statuses,
                        "description": "Only the tickets with this status. Leave it out for every ticket."
                    }
                },
                "additionalProperties": false
            }),
            effect: Effect::Reads,
        }
    }

    fn call(&self, arguments: &Map<String, Value>) -> ToolResult {
        let statuses = match statuses_in(arguments) {
            Ok(statuses) => statuses,
            Err(refusal) => return refusal,
        };
        match tickets_by_status(self.source, &statuses) {
            Ok(groups) => ToolResult::answer(
                groups
                    .iter()
                    .map(group_as_text)
                    .collect::<Vec<String>>()
                    .join("\n"),
                json!({ "statuses": groups.iter().map(group_as_json).collect::<Vec<Value>>() }),
            ),
            Err(reason) => no_answer(reason),
        }
    }
}

fn statuses_in(arguments: &Map<String, Value>) -> Result<Vec<TicketStatus>, ToolResult> {
    match Arguments::accepting(arguments, &[STATUS])?.optional_text(STATUS)? {
        None => Ok(TicketStatus::IN_BOARD_ORDER.to_vec()),
        Some(text) => TicketStatus::parse(text)
            .map(|status| vec![status])
            .ok_or_else(|| {
                ToolResult::refusal(format!(
                    "Unknown status `{text}`: use {}.",
                    TicketStatus::choices()
                ))
            }),
    }
}

fn group_as_text(group: &TicketsWithStatus) -> String {
    let mut text = format!(
        "{} ({}, {})\n",
        group.status.heading(),
        group.status,
        group.tickets.len()
    );
    for ticket in &group.tickets {
        let _ = writeln!(text, "  {}  {}", ticket.id, ticket.title);
    }
    text
}

fn group_as_json(group: &TicketsWithStatus) -> Value {
    json!({
        "status": group.status.to_string(),
        "tickets": group.tickets.iter().map(ticket_as_json).collect::<Vec<Value>>(),
    })
}

fn ticket_as_json(ticket: &Ticket) -> Value {
    json!({
        "id": ticket.id.as_str(),
        "title": ticket.title,
        "scope": ticket.scope.as_str(),
        "date": ticket.date.to_string(),
        "decisions": ticket.decisions.iter().map(|id| id.as_str()).collect::<Vec<&str>>(),
        "after": ticket.after.iter().map(|id| id.as_str()).collect::<Vec<&str>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::in_memory::{InMemory, arguments};

    fn call(source: &InMemory, given: Value) -> ToolResult {
        ListTickets::reading(source).call(&arguments(given))
    }

    #[test]
    fn lists_every_ticket_in_the_order_of_the_board() {
        let result = call(&InMemory::sound(), json!({}));
        assert!(!result.is_error);
        assert_eq!(
            result.text,
            "\
To do (todo, 1)
  T-0002  Export the ledger

In progress (in-progress, 0)

Needs a human (needs-human, 0)

Done (done, 1)
  T-0001  Refund in cents

Abandoned (abandoned, 0)
"
        );
        let structured = result.structured.unwrap();
        assert_eq!(structured["statuses"].as_array().unwrap().len(), 5);
        assert_eq!(
            structured["statuses"][0]["tickets"][0],
            json!({"id": "T-0002", "title": "Export the ledger", "scope": "billing", "date": "2026-12-21", "decisions": ["D-0003"], "after": []})
        );
    }

    #[test]
    fn lists_only_the_tickets_with_the_status_asked() {
        let result = call(&InMemory::sound(), json!({"status": "done"}));
        assert_eq!(result.text, "Done (done, 1)\n  T-0001  Refund in cents\n");
    }

    #[test]
    fn an_unknown_status_is_refused_with_the_choices() {
        let result = call(&InMemory::sound(), json!({"status": "doing"}));
        assert!(result.is_error);
        assert_eq!(
            result.text,
            "Unknown status `doing`: use todo, in-progress, needs-human, done or abandoned."
        );
    }

    #[test]
    fn knowledge_with_problems_is_an_error() {
        assert!(call(&InMemory::broken(), json!({})).is_error);
    }
}
