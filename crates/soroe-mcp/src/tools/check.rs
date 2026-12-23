use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::Report;
use soroe_core::application::check;

use super::answers::{counted, findings_as_json, listed, unavailable};
use super::{Arguments, Effect, Tool, ToolDefinition, ToolResult};

pub struct CheckKnowledge<'a, S> {
    source: &'a S,
}

impl<'a, S: KnowledgeSource> CheckKnowledge<'a, S> {
    pub fn reading(source: &'a S) -> Self {
        Self { source }
    }
}

impl<S: KnowledgeSource> Tool for CheckKnowledge<'_, S> {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "check_knowledge",
            title: "Check the knowledge",
            description: "Checks that the decisions, scopes, gates and tickets of the repository hold together, as the gate `knowledge-check` does in CI. Call it after you change a file under `docs/decisions`, `docs/scopes`, `docs/gates` or `docs/tickets`. Each problem comes as `path:line: message`. The result is an error while a problem remains.",
            input_schema: json!({
                "type": "object",
                "additionalProperties": false
            }),
            effect: Effect::Reads,
        }
    }

    fn call(&self, arguments: &Map<String, Value>) -> ToolResult {
        if let Err(refusal) = Arguments::accepting(arguments, &[]) {
            return refusal;
        }
        match check(self.source) {
            Ok(report) if report.is_clean() => clean(&report),
            Ok(report) => ToolResult::problem(
                format!(
                    "The knowledge has problems. Fix each one at the line it names.\n\n{}",
                    listed(&report.findings)
                ),
                json!({ "clean": false, "findings": findings_as_json(&report.findings) }),
            ),
            Err(error) => unavailable(&error),
        }
    }
}

fn clean(report: &Report) -> ToolResult {
    let knowledge = &report.knowledge;
    let without_gate: Vec<&str> = knowledge
        .decisions_without_gate()
        .iter()
        .map(|decision| decision.id.as_str())
        .collect();
    let never_proven: Vec<&str> = knowledge
        .gates_never_seen_failing()
        .iter()
        .map(|gate| gate.id.as_str())
        .collect();
    let counts = [
        counted(knowledge.decisions().count(), "decision"),
        counted(knowledge.scopes().count(), "scope"),
        counted(knowledge.gates().count(), "gate"),
        counted(knowledge.tickets().count(), "ticket"),
    ];
    ToolResult::answer(
        format!(
            "No problem: {}.\nDecisions in force with no gate: {}.\nGates never seen failing: {}.",
            counts.join(", "),
            listed_or_none(&without_gate),
            listed_or_none(&never_proven)
        ),
        json!({
            "clean": true,
            "decisions": knowledge.decisions().count(),
            "scopes": knowledge.scopes().count(),
            "gates": knowledge.gates().count(),
            "tickets": knowledge.tickets().count(),
            "decisionsWithoutGate": without_gate,
            "gatesNeverSeenFailing": never_proven,
            "findings": [],
        }),
    )
}

fn listed_or_none(ids: &[&str]) -> String {
    match ids {
        [] => "none".to_string(),
        _ => ids.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::in_memory::{InMemory, arguments};

    fn call(source: &InMemory, given: Value) -> ToolResult {
        CheckKnowledge::reading(source).call(&arguments(given))
    }

    #[test]
    fn clean_knowledge_is_summed_up() {
        let result = call(&InMemory::sound(), json!({}));
        assert!(!result.is_error, "{}", result.text);
        assert_eq!(
            result.text,
            "No problem: 3 decisions, 2 scopes, 0 gates, 2 tickets.\nDecisions in force with no gate: D-0001, D-0003.\nGates never seen failing: none."
        );
        assert_eq!(result.structured.unwrap()["clean"], json!(true));
    }

    #[test]
    fn each_problem_is_listed_and_the_result_is_an_error() {
        let result = call(&InMemory::broken(), json!({}));
        assert!(result.is_error);
        assert_eq!(
            result.text,
            "The knowledge has problems. Fix each one at the line it names.\n\ndocs/decisions/notes.txt:1: only Markdown knowledge files belong in this directory\n\n1 problem in 1 file."
        );
        let structured = result.structured.unwrap();
        assert_eq!(structured["clean"], json!(false));
        assert_eq!(structured["findings"][0]["line"], json!(1));
    }

    #[test]
    fn an_argument_is_refused() {
        assert!(call(&InMemory::sound(), json!({"root": "."})).is_error);
    }

    #[test]
    fn an_unreadable_repository_is_an_error() {
        assert!(call(&InMemory::Unplugged, json!({})).is_error);
    }
}
