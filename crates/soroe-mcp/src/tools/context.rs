use std::fmt::Write as _;

use serde_json::Map;
use serde_json::Value;
use serde_json::json;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::contexts_of;
use soroe_core::domain::Context;
use soroe_core::domain::RepositoryPath;

use super::answers::no_answer;
use super::{Arguments, Effect, Tool, ToolDefinition, ToolResult};

const PATHS: &str = "paths";

pub struct ContextOfPaths<'a, S> {
    source: &'a S,
}

impl<'a, S: KnowledgeSource> ContextOfPaths<'a, S> {
    pub fn reading(source: &'a S) -> Self {
        Self { source }
    }
}

impl<S: KnowledgeSource> Tool for ContextOfPaths<'_, S> {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: "context_of_paths",
            title: "Decisions in force for paths",
            description: "Says which scopes each path of the repository belongs to and which decisions are in force there. Call it before you create or change files, with every path you will touch: a decision in force binds you, an accepted one for good and a proposed one until an owner rules. Paths are relative to the repository root, such as `crates/soroe-core/src/lib.rs`, and do not have to exist yet. Read a decision in full with `read_decision`.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    PATHS: {
                        "type": "array",
                        "items": { "type": "string" },
                        "minItems": 1,
                        "description": "Paths relative to the repository root, separated with `/`."
                    }
                },
                "required": [PATHS],
                "additionalProperties": false
            }),
            effect: Effect::Reads,
        }
    }

    fn call(&self, arguments: &Map<String, Value>) -> ToolResult {
        let paths = match paths_in(arguments) {
            Ok(paths) => paths,
            Err(refusal) => return refusal,
        };
        match contexts_of(self.source, &paths) {
            Ok(contexts) => ToolResult::answer(
                format!(
                    "{}\nA decision listed here is in force: follow it. Read one in full with `read_decision`.",
                    contexts
                        .iter()
                        .map(context_as_text)
                        .collect::<Vec<String>>()
                        .join("\n")
                ),
                json!({ "contexts": contexts.iter().map(context_as_json).collect::<Vec<Value>>() }),
            ),
            Err(reason) => no_answer(reason),
        }
    }
}

fn paths_in(arguments: &Map<String, Value>) -> Result<Vec<RepositoryPath>, ToolResult> {
    let arguments = Arguments::accepting(arguments, &[PATHS])?;
    arguments
        .texts(PATHS)?
        .as_slice()
        .iter()
        .map(|&text| {
            RepositoryPath::parse(text).map_err(|refusal| {
                ToolResult::refusal(format!(
                    "`{text}` is not a path in the repository: {refusal}. Give a path inside the repository, such as `crates/soroe-core/src/lib.rs`."
                ))
            })
        })
        .collect()
}

fn context_as_text(context: &Context) -> String {
    let mut text = format!("{}\n", context.path);
    if context.belongs_to_no_scope() {
        let _ = writeln!(text, "  belongs to no scope: no decision applies to it");
        return text;
    }
    for in_context in &context.scopes {
        let scope = &in_context.scope;
        let _ = writeln!(text, "  scope {}  {}", scope.id, scope.title);
        if in_context.decisions.is_empty() {
            let _ = writeln!(text, "    no decision in force");
        }
        for decision in &in_context.decisions {
            let _ = writeln!(
                text,
                "    {}  {:<8}  {}",
                decision.id, decision.status, decision.title
            );
        }
    }
    text
}

fn context_as_json(context: &Context) -> Value {
    json!({
        "path": context.path.as_str(),
        "scopes": context.scopes.iter().map(|in_context| json!({
            "id": in_context.scope.id.as_str(),
            "title": in_context.scope.title,
            "decisions": in_context.decisions.iter().map(|decision| json!({
                "id": decision.id.as_str(),
                "status": decision.status.to_string(),
                "title": decision.title,
            })).collect::<Vec<Value>>(),
        })).collect::<Vec<Value>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::in_memory::{InMemory, arguments};

    fn call(source: &InMemory, given: Value) -> ToolResult {
        ContextOfPaths::reading(source).call(&arguments(given))
    }

    #[test]
    fn lists_the_scopes_and_decisions_in_force_for_each_path() {
        let result = call(
            &InMemory::sound(),
            json!({"paths": ["billing/refund.rs", "./README.md"]}),
        );
        assert!(!result.is_error);
        assert_eq!(
            result.text,
            "\
billing/refund.rs
  scope billing  Billing
    D-0003  accepted  Amounts in cents
  scope cross-cutting  Cross-cutting
    D-0001  accepted  One write path

README.md
  scope cross-cutting  Cross-cutting
    D-0001  accepted  One write path

A decision listed here is in force: follow it. Read one in full with `read_decision`."
        );
        let structured = result.structured.unwrap();
        assert_eq!(structured["contexts"][0]["path"], "billing/refund.rs");
        assert_eq!(
            structured["contexts"][0]["scopes"][0]["decisions"],
            json!([{"id": "D-0003", "status": "accepted", "title": "Amounts in cents"}])
        );
    }

    #[test]
    fn a_path_that_leaves_the_repository_is_refused_with_what_to_do() {
        let result = call(&InMemory::sound(), json!({"paths": ["../secrets"]}));
        assert!(result.is_error);
        assert_eq!(
            result.text,
            "`../secrets` is not a path in the repository: it leaves the repository through `..`. Give a path inside the repository, such as `crates/soroe-core/src/lib.rs`."
        );
    }

    #[test]
    fn missing_or_empty_paths_are_refused() {
        assert!(call(&InMemory::sound(), json!({})).is_error);
        assert!(call(&InMemory::sound(), json!({"paths": []})).is_error);
        assert!(call(&InMemory::sound(), json!({"paths": ["a"], "root": "/"})).is_error);
    }

    #[test]
    fn knowledge_with_problems_gives_its_findings_as_an_error() {
        let result = call(&InMemory::broken(), json!({"paths": ["README.md"]}));
        assert!(result.is_error);
        assert!(result.text.contains("docs/decisions/notes.txt:1:"));
    }

    #[test]
    fn an_unreadable_repository_is_an_error() {
        let result = call(&InMemory::Unplugged, json!({"paths": ["README.md"]}));
        assert!(result.is_error);
        assert!(result.text.contains("the disk is gone"));
    }
}
