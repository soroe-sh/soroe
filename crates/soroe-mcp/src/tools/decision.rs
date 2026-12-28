use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::decision_of;
use soroe_core::domain::Decision;
use soroe_core::domain::DecisionId;

use super::answers::no_answer;
use super::{Arguments, Effect, Tool, ToolDefinition, ToolResult};

const ID: &str = "id";

pub struct ReadDecision<'a, S> {
    source: &'a S,
}

impl<'a, S: KnowledgeSource> ReadDecision<'a, S> {
    pub fn reading(source: &'a S) -> Self {
        Self { source }
    }
}

impl<S: KnowledgeSource> Tool for ReadDecision<'_, S> {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "read_decision",
            title: "Read a decision",
            description: "Gives one decision of the repository in full: its status, scope, origin, date, the decisions it replaces, and its text in three parts: what is decided, why, and how it is checked. Use it on an id that `context_of_paths` listed, before you act on that decision. A decision that is replaced or rejected binds nobody.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    ID: {
                        "type": "string",
                        "pattern": "^D-[0-9]{4}$",
                        "description": "The id of the decision, such as `D-0009`."
                    }
                },
                "required": [ID],
                "additionalProperties": false
            }),
            effect: Effect::Reads,
        }
    }

    fn call(&self, arguments: &Map<String, Value>) -> ToolResult {
        let id = match id_in(arguments) {
            Ok(id) => id,
            Err(refusal) => return refusal,
        };
        match decision_of(self.source, &id) {
            Ok(Some(decision)) => {
                ToolResult::answer(decision_as_text(&decision), decision_as_json(&decision))
            }
            Ok(None) => ToolResult::refusal(format!(
                "There is no decision {id} in this repository. Call `context_of_paths` to find the decisions in force for a file."
            )),
            Err(reason) => no_answer(reason),
        }
    }
}

fn id_in(arguments: &Map<String, Value>) -> Result<DecisionId, ToolResult> {
    let text = Arguments::accepting(arguments, &[ID])?.text(ID)?;
    DecisionId::parse(text).ok_or_else(|| {
        ToolResult::refusal(format!(
            "`{text}` is not a decision id: write `D-` and four digits, such as `D-0009`."
        ))
    })
}

fn decision_as_text(decision: &Decision) -> String {
    let force = if decision.is_in_force() {
        "in force"
    } else {
        "not in force: it binds nobody"
    };
    let amended = decision
        .amended
        .as_ref()
        .map(|day| format!(" Amended: {day}."))
        .unwrap_or_default();
    let mut text = format!(
        "{}: {}\nStatus: {} ({force}). Scope: {}. Origin: {}. Date: {}.{amended}\n",
        decision.id,
        decision.title,
        decision.status,
        decision.scope,
        decision.origin,
        decision.date
    );
    if !decision.replaces.is_empty() {
        let replaced: Vec<&str> = decision.replaces.iter().map(|id| id.as_str()).collect();
        text.push_str(&format!("Replaces: {}.\n", replaced.join(", ")));
    }
    for (heading, part) in [
        ("Decision", &decision.text.decision),
        ("Why", &decision.text.why),
        ("Check", &decision.text.check),
    ] {
        text.push_str(&format!("\n## {heading}\n\n{part}\n"));
    }
    text
}

fn decision_as_json(decision: &Decision) -> Value {
    json!({
        "id": decision.id.as_str(),
        "title": decision.title,
        "status": decision.status.to_string(),
        "inForce": decision.is_in_force(),
        "scope": decision.scope.as_str(),
        "origin": decision.origin.to_string(),
        "date": decision.date.to_string(),
        "amended": decision.amended.as_ref().map(ToString::to_string),
        "replaces": decision.replaces.iter().map(|id| id.as_str()).collect::<Vec<&str>>(),
        "decision": decision.text.decision,
        "why": decision.text.why,
        "check": decision.text.check,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::in_memory::{InMemory, arguments};

    fn call(source: &InMemory, given: Value) -> ToolResult {
        ReadDecision::reading(source).call(&arguments(given))
    }

    #[test]
    fn gives_a_decision_with_its_text() {
        let result = call(&InMemory::sound(), json!({"id": "D-0003"}));
        assert!(!result.is_error);
        assert_eq!(
            result.text,
            "\
D-0003: Amounts in cents
Status: accepted (in force). Scope: billing. Origin: stated. Date: 2026-12-21.
Replaces: D-0002.

## Decision

Amounts in cents.

## Why

It keeps the rules in one place.

## Check

None yet.
"
        );
        let structured = result.structured.unwrap();
        assert_eq!(structured["replaces"], json!(["D-0002"]));
        assert_eq!(structured["inForce"], json!(true));
        assert_eq!(structured["why"], "It keeps the rules in one place.");
        assert_eq!(structured["amended"], Value::Null);
    }

    #[test]
    fn gives_the_day_of_an_amendment_beside_the_date() {
        let InMemory::Holding(reading) = InMemory::sound() else {
            unreachable!()
        };
        let mut decision = reading
            .knowledge
            .decision(&DecisionId::parse("D-0003").unwrap())
            .cloned()
            .unwrap();
        decision.amended = soroe_core::domain::Day::parse("2026-12-22");
        assert!(
            decision_as_text(&decision)
                .contains("Origin: stated. Date: 2026-12-21. Amended: 2026-12-22.\n")
        );
        assert_eq!(decision_as_json(&decision)["amended"], "2026-12-22");
    }

    #[test]
    fn says_when_a_decision_binds_nobody() {
        let result = call(&InMemory::sound(), json!({"id": "D-0002"}));
        assert!(
            result
                .text
                .contains("Status: replaced (not in force: it binds nobody).")
        );
    }

    #[test]
    fn an_unknown_decision_is_an_error_that_says_where_to_look() {
        let result = call(&InMemory::sound(), json!({"id": "D-0042"}));
        assert!(result.is_error);
        assert_eq!(
            result.text,
            "There is no decision D-0042 in this repository. Call `context_of_paths` to find the decisions in force for a file."
        );
    }

    #[test]
    fn an_id_that_is_not_a_decision_id_is_refused() {
        let result = call(&InMemory::sound(), json!({"id": "T-0001"}));
        assert!(result.is_error);
        assert!(result.text.starts_with("`T-0001` is not a decision id"));
    }

    #[test]
    fn knowledge_with_problems_is_an_error() {
        assert!(call(&InMemory::broken(), json!({"id": "D-0001"})).is_error);
    }
}
