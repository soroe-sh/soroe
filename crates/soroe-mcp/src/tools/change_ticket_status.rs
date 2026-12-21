use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::StatusRecorded;
use soroe_core::application::TicketWriter;
use soroe_core::application::change_ticket_status;
use soroe_core::domain::TextLine;
use soroe_core::domain::TicketId;
use soroe_core::domain::TicketStatus;

use super::writing::{ONE_LINE_NOT_A_HEADING, TICKET_ID, line, malformed, not_written};
use super::{Arguments, CHANGE_TICKET_STATUS, Effect, Tool, ToolDefinition, ToolResult};

const TICKET: &str = "ticket";
const STATUS: &str = "status";
const REASON: &str = "reason";

pub struct ChangeTicketStatus<'a, S, W> {
    source: &'a S,
    writer: &'a W,
}

impl<'a, S: KnowledgeSource, W: TicketWriter> ChangeTicketStatus<'a, S, W> {
    pub fn writing(source: &'a S, writer: &'a W) -> Self {
        Self { source, writer }
    }
}

impl<S: KnowledgeSource, W: TicketWriter> Tool for ChangeTicketStatus<'_, S, W> {
    fn definition(&self) -> ToolDefinition {
        let statuses: Vec<String> = TicketStatus::IN_BOARD_ORDER
            .iter()
            .map(ToString::to_string)
            .collect();
        let abandoned = TicketStatus::Abandoned.to_string();
        ToolDefinition {
            name: CHANGE_TICKET_STATUS,
            title: "Change the status of a ticket",
            description: "Changes the status of a ticket: todo, in-progress, needs-human, done or abandoned. Set `needs-human` when you cannot go further without a ruling. `abandoned` needs a `reason`, which is kept so that the discarded option is not lost, and no other status takes one. The reason is one line once the spaces around it are dropped, and it does not start with `#`, which would read as a Markdown heading. An abandoned ticket stays abandoned: open a new ticket to take the work up again. It writes nothing, and says why, while the knowledge has problems or the ticket does not exist. Do not edit the front matter of a ticket file yourself.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    TICKET: {
                        "type": "string",
                        "pattern": TICKET_ID,
                        "description": "The id of the ticket, such as `T-0012`."
                    },
                    STATUS: {
                        "type": "string",
                        "enum": statuses,
                        "description": "The new status."
                    },
                    REASON: {
                        "type": "string",
                        "pattern": ONE_LINE_NOT_A_HEADING,
                        "description": "Why the ticket is abandoned, one line that does not start with `#`. Needed with `abandoned`, refused with any other status."
                    }
                },
                "required": [TICKET, STATUS],
                "if": {
                    "properties": { STATUS: { "const": abandoned } },
                    "required": [STATUS]
                },
                "then": { "required": [REASON] },
                "else": { "not": { "required": [REASON] } },
                "additionalProperties": false
            }),
            effect: Effect::Writes {
                destructive: true,
                idempotent: true,
            },
        }
    }

    fn call(&self, arguments: &Map<String, Value>) -> ToolResult {
        let (ticket, status, reason) = match change_in(arguments) {
            Ok(change) => change,
            Err(refusal) => return refusal,
        };
        match change_ticket_status(self.source, self.writer, &ticket, status, reason) {
            Ok(StatusRecorded::Written { id, status, path }) => ToolResult::answer(
                format!("{id} is now {status} in {}", path.display()),
                json!({
                    "id": id.as_str(),
                    "status": status.to_string(),
                    "changed": true,
                    "path": path.display().to_string(),
                }),
            ),
            Ok(StatusRecorded::AlreadySet { id, status }) => ToolResult::answer(
                format!("{id} is already {status}, nothing was written"),
                json!({
                    "id": id.as_str(),
                    "status": status.to_string(),
                    "changed": false,
                }),
            ),
            Err(reason) => not_written(reason),
        }
    }
}

type Change = (TicketId, TicketStatus, Option<TextLine>);

fn change_in(arguments: &Map<String, Value>) -> Result<Change, ToolResult> {
    let arguments = Arguments::accepting(arguments, &[TICKET, STATUS, REASON])?;
    let ticket = TicketId::try_from(arguments.text(TICKET)?).map_err(malformed)?;
    let status = TicketStatus::try_from(arguments.text(STATUS)?).map_err(malformed)?;
    let reason = arguments
        .optional_text(REASON)?
        .map(|text| line(REASON, text))
        .transpose()?;
    Ok((ticket, status, reason))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::in_memory::{InMemory, Recorder, arguments};

    fn call(source: &InMemory, writer: &Recorder, given: Value) -> ToolResult {
        ChangeTicketStatus::writing(source, writer).call(&arguments(given))
    }

    #[test]
    fn changes_the_status_through_the_use_case() {
        let writer = Recorder::default();
        let result = call(
            &InMemory::sound(),
            &writer,
            json!({"ticket": "T-0002", "status": "in-progress"}),
        );
        assert!(!result.is_error, "{}", result.text);
        assert_eq!(
            result.text,
            "T-0002 is now in-progress in docs/tickets/T-0002.md"
        );
        assert_eq!(
            result.structured.unwrap(),
            json!({"id": "T-0002", "status": "in-progress", "changed": true, "path": "docs/tickets/T-0002.md"})
        );
        assert_eq!(writer.changed.borrow().len(), 1);
    }

    #[test]
    fn the_same_status_again_writes_nothing() {
        let writer = Recorder::default();
        let result = call(
            &InMemory::sound(),
            &writer,
            json!({"ticket": "T-0002", "status": "todo"}),
        );
        assert!(!result.is_error);
        assert_eq!(result.text, "T-0002 is already todo, nothing was written");
        assert_eq!(result.structured.unwrap()["changed"], json!(false));
        assert!(writer.wrote_nothing());
    }

    #[test]
    fn abandons_with_a_reason() {
        let writer = Recorder::default();
        let result = call(
            &InMemory::sound(),
            &writer,
            json!({"ticket": "T-0002", "status": "abandoned", "reason": "The export is not needed."}),
        );
        assert!(!result.is_error, "{}", result.text);
        let changed = writer.changed.borrow();
        assert_eq!(
            changed[0].1.reason_to_add.as_ref().map(ToString::to_string),
            Some("The export is not needed.".to_string())
        );
    }

    #[test]
    fn describes_what_it_accepts_and_that_it_writes() {
        let definition =
            ChangeTicketStatus::writing(&InMemory::sound(), &Recorder::default()).definition();
        assert_eq!(
            definition.effect,
            Effect::Writes {
                destructive: true,
                idempotent: true
            }
        );
        let schema = definition.input_schema;
        assert_eq!(schema["required"], json!(["ticket", "status"]));
        assert_eq!(
            schema["properties"]["status"]["enum"],
            json!(["todo", "in-progress", "needs-human", "done", "abandoned"])
        );
        assert_eq!(schema["additionalProperties"], json!(false));
    }

    #[test]
    fn a_rule_refuses_and_nothing_is_written() {
        let cases = [
            (
                json!({"ticket": "T-0002", "status": "abandoned"}),
                "Refused, nothing was written: a ticket is abandoned with its reason, so that the discarded option is kept",
            ),
            (
                json!({"ticket": "T-0002", "status": "done", "reason": "Because."}),
                "Refused, nothing was written: a reason is kept only when a ticket is abandoned, not when it is done",
            ),
            (
                json!({"ticket": "T-0404", "status": "done"}),
                "Refused, nothing was written: there is no ticket T-0404",
            ),
        ];
        for (given, expected) in cases {
            let writer = Recorder::default();
            let result = call(&InMemory::sound(), &writer, given);
            assert!(result.is_error);
            assert_eq!(result.text, expected);
            assert!(writer.wrote_nothing());
        }
    }

    #[test]
    fn knowledge_with_problems_refuses_with_the_problems() {
        let writer = Recorder::default();
        let result = call(
            &InMemory::broken(),
            &writer,
            json!({"ticket": "T-0002", "status": "done"}),
        );
        assert!(result.is_error);
        assert!(result.text.contains("docs/decisions/notes.txt:1:"));
        assert!(writer.wrote_nothing());
    }

    #[test]
    fn a_malformed_argument_is_refused_with_what_is_accepted() {
        let cases = [
            (
                json!({"ticket": "T-0002", "status": "doing"}),
                "unknown status `doing`: use todo, in-progress, needs-human, done or abandoned.",
            ),
            (
                json!({"ticket": "2", "status": "done"}),
                "`2` is not a ticket id: write `T-0000`.",
            ),
            (
                json!({"ticket": "T-0002"}),
                "The argument `status` is missing.",
            ),
            (
                json!({"ticket": "T-0002", "status": 1}),
                "The argument `status` must be a string.",
            ),
            (
                json!({"ticket": "T-0002", "status": "done", "reason": ["x"]}),
                "The argument `reason` must be a string.",
            ),
            (
                json!({"ticket": "T-0002", "status": "abandoned", "reason": "a\nb"}),
                "`reason` needs one line of text.",
            ),
        ];
        for (given, expected) in cases {
            let writer = Recorder::default();
            let result = call(&InMemory::sound(), &writer, given);
            assert!(result.is_error);
            assert_eq!(result.text, expected);
            assert!(writer.wrote_nothing());
        }
    }
}
