use std::fmt::Display;
use std::str::FromStr;

use serde_json::{Value, json};
use soroe_core::application::SourceUnavailable;
use soroe_core::application::TicketNotWritten;
use soroe_core::domain::TextLine;

use super::ToolResult;
use super::answers::{findings_as_json, listed, unavailable};

macro_rules! spaces {
    () => {
        r"\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000"
    };
}

pub const ONE_LINE: &str = concat!(
    "^[",
    spaces!(),
    "]*[^",
    spaces!(),
    "]([^\\r\\n]*[^",
    spaces!(),
    "])?[",
    spaces!(),
    "]*$"
);

pub const ONE_LINE_NOT_A_HEADING: &str = concat!(
    "^[",
    spaces!(),
    "]*[^",
    spaces!(),
    "#]([^\\r\\n]*[^",
    spaces!(),
    "])?[",
    spaces!(),
    "]*$"
);

pub const A_CODE_FENCE_AT_THE_START: &str = concat!("^[", spaces!(), "]*(`{3,}[^`]*$|~{3})");

pub const A_COMMENT_OPENING: &str = "<!--";

pub const AN_ASCII_LETTER_OR_DIGIT: &str = "[A-Za-z0-9]";

pub const WRITTEN_IN_DOUBLE_QUOTES: &str = concat!(
    "^[",
    spaces!(),
    "]*([\\[\\]{}\"'&*!|>%@`#]|[-?] )|: | #|,|:[",
    spaces!(),
    "]*$"
);

pub const A_DOUBLE_QUOTE_OR_A_BACKSLASH: &str = "[\"\\\\]";

pub const DECISION_ID: &str = "^D-[0-9]{4}$";

pub const TICKET_ID: &str = "^T-[0-9]{4}$";

pub const SCOPE_ID: &str = "^[a-z]([a-z0-9-]*[a-z0-9])?$";

pub fn a_line_of_ticket_text() -> Value {
    json!([
        { "pattern": ONE_LINE_NOT_A_HEADING },
        { "not": { "pattern": A_CODE_FENCE_AT_THE_START } },
        { "not": { "pattern": A_COMMENT_OPENING } }
    ])
}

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

pub fn malformed(refusal: impl Display) -> ToolResult {
    ToolResult::refusal(format!("{refusal}."))
}

pub fn line(field: &str, text: &str) -> Result<TextLine, ToolResult> {
    TextLine::from_str(text).map_err(|refusal| malformed(format!("`{field}` {refusal}")))
}
