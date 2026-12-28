use std::str::FromStr;

use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use soroe_core::application::Clock;
use soroe_core::application::Created;
use soroe_core::application::TicketStore;
use soroe_core::application::open_ticket;
use soroe_core::domain::DecisionId;
use soroe_core::domain::ScopeId;
use soroe_core::domain::TicketDraft;
use soroe_core::domain::TicketId;

use super::writing::{
    A_DOUBLE_QUOTE_OR_A_BACKSLASH, AN_ASCII_LETTER_OR_DIGIT, DECISION_ID, ONE_LINE, SCOPE_ID,
    TICKET_ID, WRITTEN_IN_DOUBLE_QUOTES, a_line_of_ticket_text, line, malformed, not_written,
};
use super::{Arguments, Effect, OPEN_TICKET, Tool, ToolDefinition, ToolResult};

const TITLE: &str = "title";
const SCOPE: &str = "scope";
const GOAL: &str = "goal";
const DONE_WHEN: &str = "done_when";
const DECISIONS: &str = "decisions";
const AFTER: &str = "after";

pub struct OpenTicket<'a, C, W> {
    clock: &'a C,
    store: &'a W,
}

impl<'a, C: Clock, W: TicketStore> OpenTicket<'a, C, W> {
    pub fn writing(clock: &'a C, store: &'a W) -> Self {
        Self { clock, store }
    }
}

impl<C: Clock, W: TicketStore> Tool for OpenTicket<'_, C, W> {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: OPEN_TICKET,
            title: "Open a ticket",
            description: "Opens a ticket, a piece of work to do, with the next free number and the status `todo`, in `docs/tickets`. Give a `title`, the `scope` it belongs to, a `goal` and at least one condition in `done_when`. Name the decisions it applies in `decisions` and the tickets it comes after in `after`. Each text is one line once the spaces around it are dropped. The title holds at least one ASCII letter or digit, which make the file name. A title is written in double quotes when it starts with a backtick or one of `[ ] { } \" ' & * ! | > % @ #`, starts with `- ` or `? `, holds `: `, ` #` or a comma, or ends with `:`, and such a title cannot also hold `\"` or `\\`. The goal and each condition do not start with `#`, which would read as a Markdown heading, nor with a code fence, three backticks or three tildes, and they hold no `<!--`, which would hide what follows. It writes nothing, and says why, while the knowledge has problems or a scope, decision or ticket named does not exist. Do not write a ticket file yourself.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    TITLE: {
                        "type": "string",
                        "allOf": [
                            { "pattern": ONE_LINE },
                            { "pattern": AN_ASCII_LETTER_OR_DIGIT },
                            { "not": { "allOf": [
                                { "pattern": WRITTEN_IN_DOUBLE_QUOTES },
                                { "pattern": A_DOUBLE_QUOTE_OR_A_BACKSLASH }
                            ] } }
                        ],
                        "description": "The title of the ticket, one line with at least one ASCII letter or digit."
                    },
                    SCOPE: {
                        "type": "string",
                        "pattern": SCOPE_ID,
                        "description": "The id of the scope the work belongs to, such as `cross-cutting`."
                    },
                    GOAL: {
                        "type": "string",
                        "allOf": a_line_of_ticket_text(),
                        "description": "What the work should achieve, one line that does not start with `#` or a code fence and holds no `<!--`."
                    },
                    DONE_WHEN: {
                        "type": "array",
                        "items": { "type": "string", "allOf": a_line_of_ticket_text() },
                        "minItems": 1,
                        "description": "The conditions that tell the work is done, each one line that does not start with `#` or a code fence and holds no `<!--`."
                    },
                    DECISIONS: {
                        "type": "array",
                        "items": { "type": "string", "pattern": DECISION_ID },
                        "description": "Ids of the decisions the work applies, such as `D-0009`."
                    },
                    AFTER: {
                        "type": "array",
                        "items": { "type": "string", "pattern": TICKET_ID },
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
        match open_ticket(self.clock, self.store, draft) {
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
    let scope = ScopeId::from_str(arguments.text(SCOPE)?).map_err(malformed)?;
    let goal = line(GOAL, arguments.text(GOAL)?)?;
    let done_when = arguments
        .texts(DONE_WHEN)?
        .try_map(|condition| line(DONE_WHEN, condition))?;
    let decisions = arguments
        .optional_texts(DECISIONS)?
        .into_iter()
        .map(DecisionId::from_str)
        .collect::<Result<_, _>>()
        .map_err(malformed)?;
    let after = arguments
        .optional_texts(AFTER)?
        .into_iter()
        .map(TicketId::from_str)
        .collect::<Result<_, _>>()
        .map_err(malformed)?;
    Ok(TicketDraft {
        title,
        scope,
        goal,
        done_when,
        decisions,
        after,
    })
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
        OpenTicket::writing(&FixedDay, &writer.over(source)).call(&arguments(given))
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
            OpenTicket::writing(&FixedDay, &Recorder::default().over(&InMemory::sound()))
                .definition();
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
