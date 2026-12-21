mod arguments;
mod check;
mod context;
mod decision;
mod no_answer;
mod tickets;

#[cfg(test)]
pub(crate) mod in_memory;

use serde_json::Map;
use serde_json::Value;
use soroe_core::application::KnowledgeSource;

pub use arguments::Arguments;
pub use check::CheckKnowledge;
pub use context::ContextOfPaths;
pub use decision::ReadDecision;
pub use tickets::ListTickets;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolDefinition {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub read_only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    pub text: String,
    pub structured: Option<Value>,
    pub is_error: bool,
}

impl ToolResult {
    pub fn answer(text: String, structured: Value) -> Self {
        Self {
            text,
            structured: Some(structured),
            is_error: false,
        }
    }

    pub fn problem(text: String, structured: Value) -> Self {
        Self {
            text,
            structured: Some(structured),
            is_error: true,
        }
    }

    pub fn refusal(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            structured: None,
            is_error: true,
        }
    }
}

pub trait Tool {
    fn definition(&self) -> ToolDefinition;

    fn call(&self, arguments: &Map<String, Value>) -> ToolResult;
}

pub struct Toolbox<'a> {
    tools: Vec<Box<dyn Tool + 'a>>,
}

impl<'a> Toolbox<'a> {
    pub fn empty() -> Self {
        Self { tools: Vec::new() }
    }

    pub fn with(mut self, tool: impl Tool + 'a) -> Self {
        self.tools.push(Box::new(tool));
        self
    }

    pub fn reading(source: &'a impl KnowledgeSource) -> Self {
        Self::empty()
            .with(ContextOfPaths::reading(source))
            .with(ReadDecision::reading(source))
            .with(ListTickets::reading(source))
            .with(CheckKnowledge::reading(source))
    }

    pub fn definitions(&self) -> Vec<ToolDefinition> {
        self.tools.iter().map(|tool| tool.definition()).collect()
    }

    pub fn find(&self, name: &str) -> Option<&(dyn Tool + 'a)> {
        self.tools
            .iter()
            .find(|tool| tool.definition().name == name)
            .map(|tool| tool.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use in_memory::InMemory;

    #[test]
    fn the_reading_toolbox_offers_four_read_only_tools_in_a_fixed_order() {
        let source = InMemory::sound();
        let toolbox = Toolbox::reading(&source);
        let definitions = toolbox.definitions();
        let names: Vec<&str> = definitions.iter().map(|tool| tool.name).collect();
        assert_eq!(
            names,
            [
                "context_of_paths",
                "read_decision",
                "list_tickets",
                "check_knowledge"
            ]
        );
        assert!(definitions.iter().all(|tool| tool.read_only));
        assert!(
            definitions
                .iter()
                .all(|tool| tool.input_schema["type"] == "object")
        );
    }

    #[test]
    fn a_tool_is_found_by_its_name_only() {
        let source = InMemory::sound();
        let toolbox = Toolbox::reading(&source);
        assert!(toolbox.find("read_decision").is_some());
        assert!(toolbox.find("Read_Decision").is_none());
        assert!(toolbox.find("write_ticket").is_none());
    }
}
