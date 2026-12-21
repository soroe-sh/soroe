use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use soroe_core::application::Clock;
use soroe_core::application::Created;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::TicketWriter;
use soroe_core::application::open_ticket;
use soroe_core::domain::AtLeastOne;
use soroe_core::domain::InputRefusal;
use soroe_core::domain::TextLine;
use soroe_core::domain::TicketDraft;
use soroe_core::domain::ticket_input;

use super::writing::{malformed, not_written};
use super::{Arguments, Effect, Tool, ToolDefinition, ToolResult};

const TITLE: &str = "title";
const SCOPE: &str = "scope";
const GOAL: &str = "goal";
const DONE_WHEN: &str = "done_when";
const DECISIONS: &str = "decisions";
const AFTER: &str = "after";

pub struct OpenTicket<'a, S, C, W> {
    source: &'a S,
    clock: &'a C,
    writer: &'a W,
}

impl<'a, S: KnowledgeSource, C: Clock, W: TicketWriter> OpenTicket<'a, S, C, W> {
    pub fn writing(source: &'a S, clock: &'a C, writer: &'a W) -> Self {
        Self {
            source,
            clock,
            writer,
        }
    }
}

impl<S: KnowledgeSource, C: Clock, W: TicketWriter> Tool for OpenTicket<'_, S, C, W> {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "open_ticket",
            title: "Open a ticket",
            description: "Opens a ticket, a piece of work to do, with the next free number and the status `todo`, in `docs/tickets`. Give a `title`, the `scope` it belongs to, a `goal` and at least one condition in `done_when`. Name the decisions it applies in `decisions` and the tickets it comes after in `after`. Each text is one line that does not start with `#`. It writes nothing, and says why, while the knowledge has problems or a scope, decision or ticket named does not exist. Do not write a ticket file yourself.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    TITLE: {
                        "type": "string",
                        "minLength": 1,
                        "description": "The title of the ticket, one line."
                    },
                    SCOPE: {
                        "type": "string",
                        "pattern": "^[a-z]([a-z0-9-]*[a-z0-9])?$",
                        "description": "The id of the scope the work belongs to, such as `cross-cutting`."
                    },
                    GOAL: {
                        "type": "string",
                        "minLength": 1,
                        "description": "What the work should achieve, one line."
                    },
                    DONE_WHEN: {
                        "type": "array",
                        "items": { "type": "string", "minLength": 1 },
                        "minItems": 1,
                        "description": "The conditions that tell the work is done, one line each."
                    },
                    DECISIONS: {
                        "type": "array",
                        "items": { "type": "string", "pattern": "^D-[0-9]{4}$" },
                        "description": "Ids of the decisions the work applies, such as `D-0009`."
                    },
                    AFTER: {
                        "type": "array",
                        "items": { "type": "string", "pattern": "^T-[0-9]{4}$" },
                        "description": "Ids of the tickets that must be done first, such as `T-0008`."
                    }
                },
                "required": [TITLE, SCOPE, GOAL, DONE_WHEN],
                "additionalProperties": false
            }),
            effect: Effect::Writes {
                destructive: false,
                idempotent: false,
            },
        }
    }

    fn call(&self, arguments: &Map<String, Value>) -> ToolResult {
        let draft = match draft_in(arguments) {
            Ok(draft) => draft,
            Err(refusal) => return refusal,
        };
        match open_ticket(self.source, self.clock, self.writer, draft) {
            Ok(Created { id, path }) => ToolResult::answer(
                format!("{id} created in {}", path.display()),
                json!({
                    "id": id.as_str(),
                    "status": "todo",
                    "path": path.display().to_string(),
                }),
            ),
            Err(reason) => not_written(reason),
        }
    }
}

fn draft_in(arguments: &Map<String, Value>) -> Result<TicketDraft, ToolResult> {
    let arguments = Arguments::accepting(
        arguments,
        &[TITLE, SCOPE, GOAL, DONE_WHEN, DECISIONS, AFTER],
    )?;
    let title = line(TITLE, arguments.text(TITLE)?)?;
    let scope = ticket_input::scope_id(arguments.text(SCOPE)?).map_err(malformed)?;
    let goal = line(GOAL, arguments.text(GOAL)?)?;
    let done_when: Vec<TextLine> = arguments
        .texts(DONE_WHEN)?
        .into_iter()
        .map(|condition| line(DONE_WHEN, condition))
        .collect::<Result<_, _>>()?;
    let decisions = arguments
        .optional_texts(DECISIONS)?
        .into_iter()
        .map(ticket_input::decision_id)
        .collect::<Result<_, InputRefusal>>()
        .map_err(malformed)?;
    let after = arguments
        .optional_texts(AFTER)?
        .into_iter()
        .map(ticket_input::ticket_id)
        .collect::<Result<_, InputRefusal>>()
        .map_err(malformed)?;
    Ok(TicketDraft {
        title,
        scope,
        goal,
        done_when: AtLeastOne::from_vec(done_when)
            .ok_or_else(|| malformed(InputRefusal::NotOneLine(DONE_WHEN.to_string())))?,
        decisions,
        after,
    })
}

fn line(field: &str, text: &str) -> Result<TextLine, ToolResult> {
    ticket_input::one_line(field, text).map_err(malformed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::in_memory::{FixedDay, InMemory, Recorder, arguments};

    fn valid() -> Value {
        json!({
            "title": "Export the ledger again",
            "scope": "billing",
            "goal": "Export it every night.",
            "done_when": ["It runs.", "It is checked."],
            "decisions": ["D-0003", "D-0003"],
            "after": ["T-0002"]
        })
    }

    fn call(source: &InMemory, writer: &Recorder, given: Value) -> ToolResult {
        OpenTicket::writing(source, &FixedDay, writer).call(&arguments(given))
    }

    fn with(field: &str, value: Value) -> Value {
        let mut given = valid();
        given[field] = value;
        given
    }

    #[test]
    fn opens_a_ticket_with_the_next_number_through_the_use_case() {
        let writer = Recorder::default();
        let result = call(&InMemory::sound(), &writer, valid());
        assert!(!result.is_error, "{}", result.text);
        assert_eq!(result.text, "T-0003 created in docs/tickets/T-0003.md");
        assert_eq!(
            result.structured.unwrap(),
            json!({"id": "T-0003", "status": "todo", "path": "docs/tickets/T-0003.md"})
        );
        let created = writer.created.borrow();
        assert_eq!(created.len(), 1);
        let ticket = &created[0].ticket;
        assert_eq!(ticket.title, "Export the ledger again");
        assert_eq!(ticket.date.to_string(), "2026-12-21");
        assert_eq!(ticket.decisions.len(), 1);
        assert_eq!(created[0].done_when.as_slice().len(), 2);
    }

    #[test]
    fn the_optional_lists_may_be_left_out() {
        let writer = Recorder::default();
        let mut given = valid();
        given.as_object_mut().unwrap().remove("decisions");
        given.as_object_mut().unwrap().remove("after");
        assert!(!call(&InMemory::sound(), &writer, given).is_error);
    }

    #[test]
    fn describes_what_it_accepts_and_that_it_writes() {
        let definition =
            OpenTicket::writing(&InMemory::sound(), &FixedDay, &Recorder::default()).definition();
        assert_eq!(
            definition.effect,
            Effect::Writes {
                destructive: false,
                idempotent: false
            }
        );
        let schema = definition.input_schema;
        assert_eq!(
            schema["required"],
            json!(["title", "scope", "goal", "done_when"])
        );
        assert_eq!(schema["additionalProperties"], json!(false));
        assert_eq!(schema["properties"]["done_when"]["minItems"], json!(1));
        assert_eq!(schema["properties"]["done_when"]["type"], json!("array"));
        assert_eq!(schema["properties"]["decisions"]["type"], json!("array"));
        assert_eq!(schema["properties"]["after"]["type"], json!("array"));
    }

    #[test]
    fn a_rule_refuses_and_nothing_is_written() {
        let cases = [
            (
                with("scope", json!("nowhere")),
                "Refused, nothing was written: T-0003: `nowhere` is not a scope",
            ),
            (
                with("decisions", json!(["D-0404"])),
                "Refused, nothing was written: T-0003: ",
            ),
            (
                with("title", json!("~ Export")),
                "Refused, nothing was written: the title cannot be stored",
            ),
        ];
        for (given, expected) in cases {
            let writer = Recorder::default();
            let result = call(&InMemory::sound(), &writer, given);
            assert!(result.is_error);
            assert!(
                result.text.starts_with(expected),
                "{} does not start with {expected}",
                result.text
            );
            assert!(writer.wrote_nothing());
        }
    }

    #[test]
    fn knowledge_with_problems_refuses_with_the_problems() {
        let writer = Recorder::default();
        let result = call(&InMemory::broken(), &writer, valid());
        assert!(result.is_error);
        assert!(result.text.starts_with(
            "Refused: nothing was written, because soroe writes only into knowledge that holds together."
        ));
        assert!(result.text.contains("docs/decisions/notes.txt:1:"));
        assert!(result.structured.unwrap()["findings"].is_array());
        assert!(writer.wrote_nothing());
    }

    #[test]
    fn a_malformed_argument_is_refused_with_what_is_accepted() {
        let cases = [
            (
                with("title", json!(3)),
                "The argument `title` must be a string.",
            ),
            (
                with("title", json!("a\nb")),
                "`title` needs one line of text.",
            ),
            (
                with("scope", json!("Billing")),
                "`Billing` is not a scope id: use lowercase letters, digits and hyphens.",
            ),
            (
                with("decisions", json!(["D-3"])),
                "`D-3` is not a decision id: write `D-0000`.",
            ),
            (
                with("after", json!(["T-3"])),
                "`T-3` is not a ticket id: write `T-0000`.",
            ),
            (
                with("decisions", json!("D-0003")),
                "The argument `decisions` must be a list of strings.",
            ),
            (
                with("done_when", json!([])),
                "The argument `done_when` must be a list of at least one string.",
            ),
            (
                with("done_when", json!([" "])),
                "`done_when` needs one line of text.",
            ),
            (
                with("colour", json!("red")),
                "Unknown argument `colour`. This tool takes `title`, `scope`, `goal`, `done_when`, `decisions`, `after`.",
            ),
        ];
        for (given, expected) in cases {
            let writer = Recorder::default();
            let result = call(&InMemory::sound(), &writer, given);
            assert!(result.is_error);
            assert_eq!(result.text, expected);
            assert!(writer.wrote_nothing());
        }
        let writer = Recorder::default();
        let mut missing = valid();
        missing.as_object_mut().unwrap().remove("goal");
        assert_eq!(
            call(&InMemory::sound(), &writer, missing).text,
            "The argument `goal` is missing."
        );
    }

    #[test]
    fn an_unreadable_repository_is_an_error() {
        let writer = Recorder::default();
        let result = call(&InMemory::Unplugged, &writer, valid());
        assert!(result.is_error);
        assert!(result.text.starts_with("soroe could not answer:"));
        assert!(writer.wrote_nothing());
    }
}
