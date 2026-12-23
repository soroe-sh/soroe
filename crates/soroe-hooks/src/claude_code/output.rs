use serde_json::json;

use super::input::ToolEvent;

pub const CONTEXT_BUDGET: usize = 9_000;

pub fn additional_context(event: ToolEvent, context: &str) -> String {
    let answer = json!({
        "hookSpecificOutput": {
            "hookEventName": event.name(),
            "additionalContext": context,
        }
    });
    format!("{answer}\n")
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn the_context_is_one_json_object_on_one_line_naming_the_event() {
        let printed = additional_context(ToolEvent::PostToolUse, "D-0001 \"quoted\"\n\\ and } {");
        assert_eq!(printed.lines().count(), 1);
        assert!(printed.starts_with('{') && printed.ends_with("}\n"));
        let value: Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(
            value,
            json!({
                "hookSpecificOutput": {
                    "hookEventName": "PostToolUse",
                    "additionalContext": "D-0001 \"quoted\"\n\\ and } {"
                }
            })
        );
    }

    #[test]
    fn the_budget_stays_below_the_limit_of_claude_code() {
        let limit_of_claude_code = 10_000;
        assert!(CONTEXT_BUDGET < limit_of_claude_code);
    }
}
