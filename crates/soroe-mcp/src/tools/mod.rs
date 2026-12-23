mod answers;
mod arguments;
mod change_ticket_status;
mod check;
mod context;
mod decision;
mod open_ticket;
mod tickets;
mod writing;

#[cfg(test)]
pub(crate) mod in_memory;

use serde_json::Map;
use serde_json::Value;
use soroe_core::application::Clock;
use soroe_core::application::KnowledgeSource;
use soroe_core::application::TicketStore;

use arguments::Arguments;
pub use change_ticket_status::ChangeTicketStatus;
pub use check::CheckKnowledge;
pub use context::ContextOfPaths;
pub use decision::ReadDecision;
pub use open_ticket::OpenTicket;
pub use tickets::ListTickets;

pub const OPEN_TICKET: &str = "open_ticket";
pub const CHANGE_TICKET_STATUS: &str = "change_ticket_status";

#[derive(Debug, Clone, PartialEq)]
pub struct ToolDefinition {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
    pub effect: Effect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Reads,
    Writes { destructive: bool, idempotent: bool },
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

    pub fn working(
        source: &'a impl KnowledgeSource,
        clock: &'a impl Clock,
        store: &'a impl TicketStore,
    ) -> Self {
        Self::reading(source)
            .with(OpenTicket::writing(clock, store))
            .with(ChangeTicketStatus::writing(store))
    }

    pub fn writes_tickets(&self) -> bool {
        self.find(OPEN_TICKET).is_some() && self.find(CHANGE_TICKET_STATUS).is_some()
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
    use in_memory::{FixedDay, InMemory, Recorder};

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
        assert!(definitions.iter().all(|tool| tool.effect == Effect::Reads));
        assert!(
            definitions
                .iter()
                .all(|tool| tool.input_schema["type"] == "object")
        );
    }

    #[test]
    fn the_working_toolbox_adds_the_two_tools_that_write_after_the_four_that_read() {
        let source = InMemory::sound();
        let writer = Recorder::default();
        let store = writer.over(&source);
        let toolbox = Toolbox::working(&source, &FixedDay, &store);
        let definitions = toolbox.definitions();
        let names: Vec<&str> = definitions.iter().map(|tool| tool.name).collect();
        assert_eq!(
            names,
            [
                "context_of_paths",
                "read_decision",
                "list_tickets",
                "check_knowledge",
                "open_ticket",
                "change_ticket_status"
            ]
        );
        let writing: Vec<&str> = definitions
            .iter()
            .filter(|tool| tool.effect != Effect::Reads)
            .map(|tool| tool.name)
            .collect();
        assert_eq!(writing, ["open_ticket", "change_ticket_status"]);
        assert!(toolbox.writes_tickets());
        assert!(!Toolbox::reading(&source).writes_tickets());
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
