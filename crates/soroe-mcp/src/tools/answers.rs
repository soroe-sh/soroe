use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use serde_json::Value;
use serde_json::json;
use soroe_core::application::Finding;
use soroe_core::application::NoAnswer;
use soroe_core::application::SourceUnavailable;

use super::ToolResult;

pub fn no_answer(reason: NoAnswer) -> ToolResult {
    match reason {
        NoAnswer::KnowledgeHasProblems(findings) => ToolResult::problem(
            format!(
                "soroe gives no answer while the knowledge of this repository has problems. Fix them, then ask again.\n\n{}",
                listed(&findings)
            ),
            json!({ "findings": findings_as_json(&findings) }),
        ),
        NoAnswer::Unavailable(error) => unavailable(&error),
    }
}

pub fn unavailable(error: &SourceUnavailable) -> ToolResult {
    ToolResult::refusal(format!("soroe could not answer: {error}."))
}

pub fn listed(findings: &[Finding]) -> String {
    let mut text = String::new();
    for finding in findings {
        let _ = writeln!(text, "{finding}");
    }
    let files: BTreeSet<&Path> = findings
        .iter()
        .map(|finding| finding.path.as_path())
        .collect();
    let _ = write!(
        text,
        "\n{} in {}.",
        counted(findings.len(), "problem"),
        counted(files.len(), "file")
    );
    text
}

pub fn findings_as_json(findings: &[Finding]) -> Value {
    findings
        .iter()
        .map(|finding| {
            json!({
                "path": finding.path.display().to_string(),
                "line": finding.line,
                "message": finding.message,
            })
        })
        .collect()
}

pub fn counted(n: usize, noun: &str) -> String {
    match n {
        1 => format!("1 {noun}"),
        _ => format!("{n} {noun}s"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn knowledge_with_problems_is_an_error_that_lists_each_finding() {
        let finding = Finding {
            path: PathBuf::from("docs/scopes/a.md"),
            line: 4,
            message: "unknown key `owner`".to_string(),
        };
        let result = no_answer(NoAnswer::KnowledgeHasProblems(vec![finding]));
        assert!(result.is_error);
        assert!(
            result
                .text
                .ends_with("docs/scopes/a.md:4: unknown key `owner`\n\n1 problem in 1 file."),
            "{}",
            result.text
        );
        assert_eq!(
            result.structured,
            Some(
                json!({"findings": [{"path": "docs/scopes/a.md", "line": 4, "message": "unknown key `owner`"}]})
            )
        );
    }

    #[test]
    fn an_unreadable_repository_is_an_error_that_says_why() {
        let result = no_answer(NoAnswer::Unavailable(SourceUnavailable(
            "cannot read the repository: gone".to_string(),
        )));
        assert!(result.is_error);
        assert_eq!(
            result.text,
            "soroe could not answer: cannot read the repository: gone."
        );
    }
}
