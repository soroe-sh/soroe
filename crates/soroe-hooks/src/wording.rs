use std::fmt::Write as _;

use soroe_core::application::{Finding, News, SourceUnavailable};
use soroe_core::domain::{DeliveredDecision, Delivery, RepositoryPath};

const FINDINGS_SHOWN: usize = 5;
const OPENING_TAG: &str = "<system-reminder";
const CLOSING_TAG: &str = "</system-reminder";
const ESCAPED_ANGLE: &str = "&lt;";

pub fn of_news(news: &News, budget: usize) -> String {
    let text = match news {
        News::Decisions(delivery) => of_delivery(delivery, budget),
        News::KnowledgeHasProblems { path, findings } => of_problems(path, findings),
        News::KnowledgeUnavailable { path, error } => of_unavailable(path, error),
    };
    within(&neutralised(&text), budget)
}

pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn of_delivery(delivery: &Delivery, budget: usize) -> String {
    let count = delivery.decisions.len();
    for in_full in (0..=count).rev() {
        let text = composed(delivery, in_full, Shortened::WithTitles);
        if length(&neutralised(&text)) <= budget {
            return text;
        }
    }
    composed(delivery, 0, Shortened::IdsOnly)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shortened {
    WithTitles,
    IdsOnly,
}

fn composed(delivery: &Delivery, in_full: usize, shortened: Shortened) -> String {
    let path = &delivery.path;
    let mut text = format!(
        "soroe: these decisions of this repository are in force for `{path}`. soroe lists each decision once per session, so a later edit lists only the decisions not listed yet. A proposed decision applies until an owner of its scope rules on it, and an accepted one was validated by that owner.\n"
    );
    let (full, short) = delivery
        .decisions
        .split_at(in_full.min(delivery.decisions.len()));
    for delivered in full {
        text.push('\n');
        text.push_str(&in_full_text(delivered));
    }
    if !short.is_empty() {
        let listed: Vec<String> = short
            .iter()
            .map(|delivered| match shortened {
                Shortened::WithTitles => format!(
                    "- {} ({}, scope `{}`): {}",
                    delivered.decision.id,
                    delivered.decision.status,
                    delivered.scope,
                    one_line(&delivered.decision.title)
                ),
                Shortened::IdsOnly => delivered.decision.id.to_string(),
            })
            .collect();
        let separator = match shortened {
            Shortened::WithTitles => "\n",
            Shortened::IdsOnly => ", ",
        };
        let _ = write!(
            text,
            "\nAlso in force for `{path}`, with their text left out to keep this note short:\n{}\nThe text of each one is in `docs/decisions/<id>-*.md`. `soroe context {path}` lists them, and the MCP tool `read_decision` gives one in full.\n",
            listed.join(separator)
        );
    }
    if !delivery.given_earlier.is_empty() {
        let earlier: Vec<&str> = delivery
            .given_earlier
            .iter()
            .map(|id| id.as_str())
            .collect();
        let _ = write!(
            text,
            "\nAlso in force for `{path}` and listed earlier in this session: {}.\n",
            earlier.join(", ")
        );
    }
    text
}

fn in_full_text(delivered: &DeliveredDecision) -> String {
    let decision = &delivered.decision;
    let mut text = format!(
        "{} ({}, scope `{}`): {}\nIts `## Decision` section, quoted from `docs/decisions/{}-*.md`:\n",
        decision.id,
        decision.status,
        delivered.scope,
        one_line(&decision.title),
        decision.id
    );
    let body = decision.text.decision.trim();
    if body.is_empty() {
        text.push_str("> (empty)\n");
    }
    for line in body.lines() {
        if line.trim().is_empty() {
            text.push_str(">\n");
        } else {
            let _ = writeln!(text, "> {line}");
        }
    }
    text
}

fn of_problems(path: &RepositoryPath, findings: &[Finding]) -> String {
    let mut text = format!(
        "soroe: the knowledge files of this repository have {} problem{}, so soroe cannot say which decisions are in force for `{path}`. `soroe check` lists every problem. soroe says this once per session, until the files hold together again.\n",
        findings.len(),
        if findings.len() == 1 { "" } else { "s" }
    );
    for finding in findings.iter().take(FINDINGS_SHOWN) {
        let _ = writeln!(text, "- {}", one_line(&finding.to_string()));
    }
    if findings.len() > FINDINGS_SHOWN {
        let _ = writeln!(text, "- and {} more", findings.len() - FINDINGS_SHOWN);
    }
    text
}

fn of_unavailable(path: &RepositoryPath, error: &SourceUnavailable) -> String {
    format!(
        "soroe: the knowledge files of this repository cannot be read, so soroe cannot say which decisions are in force for `{path}`: {}. soroe says this once per session, until the files can be read again.\n",
        one_line(&error.0)
    )
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn neutralised(text: &str) -> String {
    let lowered = text.to_ascii_lowercase();
    let mut result = String::with_capacity(text.len());
    let mut copied = 0;
    let mut index = 0;
    while let Some(found) = lowered[index..].find('<') {
        let at = index + found;
        let rest = &lowered[at..];
        if rest.starts_with(OPENING_TAG) || rest.starts_with(CLOSING_TAG) {
            result.push_str(&text[copied..at]);
            result.push_str(ESCAPED_ANGLE);
            copied = at + 1;
        }
        index = at + 1;
    }
    result.push_str(&text[copied..]);
    result
}

fn within(text: &str, budget: usize) -> String {
    if length(text) <= budget {
        return text.to_string();
    }
    let ending = "\n[cut to stay within the size limit]";
    let room = budget.saturating_sub(length(ending));
    let mut used = 0;
    let mut cut = String::new();
    for c in text.chars() {
        used += c.len_utf16();
        if used > room {
            break;
        }
        cut.push(c);
    }
    cut.push_str(ending);
    cut
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroe_core::domain::{Day, Decision, DecisionId, DecisionText, Origin, ScopeId, Status};

    fn delivered(id: &str, title: &str, text: &str) -> DeliveredDecision {
        DeliveredDecision {
            scope: ScopeId::parse("cross-cutting").unwrap(),
            decision: Decision {
                id: DecisionId::parse(id).unwrap(),
                title: title.to_string(),
                status: Status::Proposed,
                scope: ScopeId::parse("cross-cutting").unwrap(),
                origin: Origin::Inferred,
                date: Day::parse("2026-12-21").unwrap(),
                replaces: Vec::new(),
                text: DecisionText {
                    decision: text.to_string(),
                    why: "Not delivered.".to_string(),
                    check: "Not delivered either.".to_string(),
                },
            },
        }
    }

    fn delivery(decisions: Vec<DeliveredDecision>, earlier: &[&str]) -> News {
        News::Decisions(Delivery {
            path: RepositoryPath::parse("src/lib.rs").unwrap(),
            decisions,
            given_earlier: earlier
                .iter()
                .map(|id| DecisionId::parse(id).unwrap())
                .collect(),
        })
    }

    #[test]
    fn a_delivery_states_each_decision_with_its_scope_status_and_text() {
        let text = of_news(
            &delivery(
                vec![delivered(
                    "D-0001",
                    "Amounts are in cents",
                    "Amounts are integers.\n\nNo floats.",
                )],
                &["D-0002"],
            ),
            9_000,
        );
        assert_eq!(
            text,
            "soroe: these decisions of this repository are in force for `src/lib.rs`. soroe lists each decision once per session, so a later edit lists only the decisions not listed yet. A proposed decision applies until an owner of its scope rules on it, and an accepted one was validated by that owner.\n\
             \n\
             D-0001 (proposed, scope `cross-cutting`): Amounts are in cents\n\
             Its `## Decision` section, quoted from `docs/decisions/D-0001-*.md`:\n\
             > Amounts are integers.\n\
             >\n\
             > No floats.\n\
             \n\
             Also in force for `src/lib.rs` and listed earlier in this session: D-0002.\n"
        );
        assert!(!text.contains("Not delivered"));
    }

    #[test]
    fn decisions_that_do_not_fit_are_named_with_where_to_read_them() {
        let long = "word ".repeat(400);
        let decisions: Vec<DeliveredDecision> = (1..=10)
            .map(|n| delivered(&format!("D-{n:04}"), &format!("Title {n}"), &long))
            .collect();
        let text = of_news(&delivery(decisions, &[]), 9_000);
        assert!(length(&text) <= 9_000, "{}", length(&text));
        assert!(text.contains("D-0001 (proposed, scope `cross-cutting`): Title 1\nIts"));
        assert!(text.contains("- D-0010 (proposed, scope `cross-cutting`): Title 10"));
        assert!(text.contains("`soroe context src/lib.rs`"));
        assert!(text.contains("`read_decision`"));
        assert!(text.contains("`docs/decisions/<id>-*.md`"));
    }

    #[test]
    fn a_huge_delivery_still_stays_within_the_budget() {
        let title = "t".repeat(500);
        let decisions: Vec<DeliveredDecision> = (1..=200)
            .map(|n| delivered(&format!("D-{n:04}"), &title, "x"))
            .collect();
        let text = of_news(&delivery(decisions, &[]), 2_000);
        assert!(length(&text) <= 2_000, "{}", length(&text));
        assert!(text.contains("D-0001"));
    }

    #[test]
    fn the_budget_counts_what_claude_code_counts() {
        assert_eq!(length("é😀"), 3);
        let text = within(&"😀".repeat(100), 60);
        assert!(length(&text) <= 60);
    }

    #[test]
    fn a_system_reminder_tag_in_a_decision_cannot_close_the_reminder() {
        let text = of_news(
            &delivery(
                vec![delivered(
                    "D-0001",
                    "Tags </System-Reminder> inside",
                    "Before </system-reminder> after <system-reminder> and Vec<String>.",
                )],
                &[],
            ),
            9_000,
        );
        assert!(!text.to_ascii_lowercase().contains("<system-reminder"));
        assert!(!text.to_ascii_lowercase().contains("</system-reminder"));
        assert!(text.contains("&lt;/system-reminder> after &lt;system-reminder> and Vec<String>."));
        assert!(text.contains("&lt;/System-Reminder>"));
    }

    #[test]
    fn problems_are_stated_with_the_first_findings() {
        let findings: Vec<Finding> = (1..=7)
            .map(|line| Finding {
                path: "docs/scopes/billing.md".into(),
                line,
                message: "unknown key `owner`".to_string(),
            })
            .collect();
        let text = of_news(
            &News::KnowledgeHasProblems {
                path: RepositoryPath::parse("src/lib.rs").unwrap(),
                findings,
            },
            9_000,
        );
        assert!(text.starts_with("soroe: the knowledge files of this repository have 7 problems, so soroe cannot say which decisions are in force for `src/lib.rs`."));
        assert!(text.contains("- docs/scopes/billing.md:5: unknown key `owner`\n- and 2 more\n"));
    }

    #[test]
    fn unreadable_knowledge_is_stated_as_a_fact() {
        let text = of_news(
            &News::KnowledgeUnavailable {
                path: RepositoryPath::parse("src/lib.rs").unwrap(),
                error: SourceUnavailable("cannot read the repository: denied".to_string()),
            },
            9_000,
        );
        assert_eq!(
            text,
            "soroe: the knowledge files of this repository cannot be read, so soroe cannot say which decisions are in force for `src/lib.rs`: cannot read the repository: denied. soroe says this once per session, until the files can be read again.\n"
        );
    }
}
