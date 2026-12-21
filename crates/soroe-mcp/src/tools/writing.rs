use serde_json::json;
use soroe_core::application::SourceUnavailable;
use soroe_core::application::TicketNotWritten;
use soroe_core::domain::InputRefusal;

use super::ToolResult;
use super::answers::{findings_as_json, listed, unavailable};

pub fn not_written(reason: TicketNotWritten) -> ToolResult {
    match &reason {
        TicketNotWritten::KnowledgeHasProblems(findings) => ToolResult::problem(
            format!(
                "Refused: {reason}. Fix each problem at the line it names, then try again.\n\n{}",
                listed(findings)
            ),
            json!({ "findings": findings_as_json(findings) }),
        ),
        TicketNotWritten::Unavailable(error) => unavailable(&SourceUnavailable(error.clone())),
        TicketNotWritten::Refused(_) | TicketNotWritten::NotStorable(_) => {
            ToolResult::refusal(format!("Refused, nothing was written: {reason}"))
        }
    }
}

pub fn malformed(refusal: InputRefusal) -> ToolResult {
    ToolResult::refusal(format!("{refusal}."))
}
