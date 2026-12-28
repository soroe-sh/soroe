use std::fmt::Write as _;

use soroe_core::application::{Finding, News, SourceUnavailable};
use soroe_core::domain::{DecisionId, DeliveredDecision, Delivery, Form, RepositoryPath, Shown};

const FINDINGS_SHOWN: usize = 5;
const LONGEST_TITLE: usize = 300;
const LONGEST_PATH: usize = 500;
const OPENING_TAG: &str = "<system-reminder";
const CLOSING_TAG: &str = "</system-reminder";
const ESCAPED_ANGLE: &str = "&lt;";
const REPLACEMENT_CHARACTER: char = '\u{FFFD}';
const ELLIPSIS: char = '\u{2026}';
const WIDEST_CHARACTER: char = '\u{1F600}';
const CUT_ENDING: &str = "\n[cut to stay within the size limit]";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worded {
    pub text: String,
    pub shown: Shown,
}

pub fn of_news(news: &News, budget: usize) -> Worded {
    match news {
        News::Decisions(delivery) => of_delivery(delivery, budget),
        News::KnowledgeHasProblems { path, findings } => Worded {
            text: within(&clean(&of_problems(path, findings)), budget),
            shown: Shown::nothing(),
        },
        News::KnowledgeUnavailable { path, error } => Worded {
            text: within(&clean(&of_unavailable(path, error)), budget),
            shown: Shown::nothing(),
        },
    }
}

pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

struct Piece {
    text: String,
    length: usize,
}

impl Piece {
    fn of(text: String) -> Self {
        let text = clean(&text);
        let length = length(&text);
        Self { text, length }
    }
}

fn header_text(path: &str) -> String {
    format!(
        "soroe: these decisions of this repository are in force for `{path}`. soroe lists each decision once per session and agent, so a later edit lists only the decisions not listed yet. A proposed decision applies until an owner of its scope rules on it, and an accepted one was validated by that owner.\n"
    )
}

fn worst_case_around_a_decision() -> usize {
    let longest_path = shortened(
        &WIDEST_CHARACTER.to_string().repeat(LONGEST_PATH),
        LONGEST_PATH,
    );
    Piece::of(header_text(&longest_path)).length
        + Piece::of(later_counted(usize::MAX)).length
        + Piece::of(earlier_counted(usize::MAX)).length
}

fn of_delivery(delivery: &Delivery, budget: usize) -> Worded {
    let path = shortened(&delivery.path.to_string(), LONGEST_PATH);
    let header = Piece::of(header_text(&path));
    let room_for_any_text = budget.saturating_sub(worst_case_around_a_decision());
    let pending = delivery.decisions.len();
    let reserved_for_later = Piece::of(later_counted(pending)).length;
    let reserved_for_earlier = if delivery.given_earlier.is_empty() {
        0
    } else {
        Piece::of(earlier_counted(delivery.given_earlier.len())).length
    };
    let reserved = reserved_for_later + reserved_for_earlier;
    let mut text = header.text;
    let mut used = header.length;
    let mut shown = Shown::nothing();
    let mut later: Vec<&DeliveredDecision> = Vec::new();
    for delivered in &delivery.decisions {
        let in_full = Piece::of(in_full_text(delivered));
        let (piece, form) = if in_full.length <= room_for_any_text {
            (in_full, Form::InFull)
        } else {
            (
                Piece::of(by_reference_text(delivered, &path)),
                Form::ReferenceOnlyAsItNeverFits,
            )
        };
        if used + piece.length + reserved <= budget {
            text.push_str(&piece.text);
            used += piece.length;
            shown.note(&delivered.decision.id, form);
        } else {
            later.push(delivered);
        }
    }
    if !later.is_empty() {
        let room = budget.saturating_sub(used + reserved_for_earlier);
        let section = later_section(&later, room);
        used += length(&section);
        text.push_str(&section);
        for delivered in &later {
            shown.note(&delivered.decision.id, Form::AnnouncedForLater);
        }
    }
    if !delivery.given_earlier.is_empty() {
        let room = budget.saturating_sub(used);
        text.push_str(&earlier_section(&delivery.given_earlier, room));
    }
    Worded { text, shown }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("{count} {one}")
    } else {
        format!("{count} {many}")
    }
}

fn later_counted(count: usize) -> String {
    format!(
        "\n{} in force for this file did not fit within the size limit of this note. soroe has not counted {} as listed, so {} in full with the next edit of a file {} govern. Meanwhile each one is in `docs/decisions/<id>-*.md`.\n",
        plural(count, "more decision", "more decisions"),
        if count == 1 { "it" } else { "them" },
        if count == 1 { "it comes" } else { "they come" },
        if count == 1 { "it" } else { "they" },
    )
}

fn later_listed_intro(count: usize) -> String {
    let mut intro = later_counted(count);
    intro.pop();
    intro.push_str(" They are:");
    intro
}

fn later_section(later: &[&DeliveredDecision], room: usize) -> String {
    let intro = Piece::of(later_listed_intro(later.len()));
    let and_more_room = Piece::of(format!("\n- and {} more", later.len())).length + 1;
    let mut text = intro.text;
    let mut used = intro.length;
    let mut listed = 0;
    for delivered in later {
        let line = Piece::of(format!("\n- {}", heading(delivered)));
        let remaining = later.len() - listed - 1;
        let needed = if remaining == 0 { 1 } else { and_more_room };
        if used + line.length + needed > room {
            break;
        }
        text.push_str(&line.text);
        used += line.length;
        listed += 1;
    }
    if listed == 0 {
        return Piece::of(later_counted(later.len())).text;
    }
    if listed < later.len() {
        let _ = write!(text, "\n- and {} more", later.len() - listed);
    }
    text.push('\n');
    text
}

fn earlier_counted(count: usize) -> String {
    format!(
        "\n{} in force for this file {} listed earlier in this session.\n",
        plural(count, "more decision", "more decisions"),
        if count == 1 { "was" } else { "were" }
    )
}

fn earlier_section(earlier: &[DecisionId], room: usize) -> String {
    let intro = "\nAlso in force for this file and listed earlier in this session: ";
    let and_more_room = length(&format!(", and {} more.\n", earlier.len()));
    let mut text = intro.to_string();
    let mut used = length(intro);
    let mut listed = 0;
    for id in earlier {
        let item = if listed == 0 {
            id.to_string()
        } else {
            format!(", {id}")
        };
        let remaining = earlier.len() - listed - 1;
        let needed = if remaining == 0 { 2 } else { and_more_room };
        if used + length(&item) + needed > room {
            break;
        }
        text.push_str(&item);
        used += length(&item);
        listed += 1;
    }
    if listed == 0 {
        return earlier_counted(earlier.len());
    }
    if listed < earlier.len() {
        let _ = write!(text, ", and {} more", earlier.len() - listed);
    }
    text.push_str(".\n");
    text
}

fn heading(delivered: &DeliveredDecision) -> String {
    format!(
        "{} ({}, scope `{}`): {}",
        delivered.decision.id,
        delivered.decision.status,
        delivered.scope,
        shortened(&one_line(&delivered.decision.title), LONGEST_TITLE)
    )
}

fn replacement_note(delivered: &DeliveredDecision) -> String {
    let replacements = &delivered.proposed_replacements;
    match replacements.as_slice() {
        [] => String::new(),
        [only] => format!("{only}, proposed and not yet ruled on, would replace it.\n"),
        many => {
            let listed: Vec<String> = many.iter().map(DecisionId::to_string).collect();
            format!(
                "{}, proposed and not yet ruled on, would each replace it.\n",
                listed.join(", ")
            )
        }
    }
}

fn in_full_text(delivered: &DeliveredDecision) -> String {
    let decision = &delivered.decision;
    let mut text = format!(
        "\n{}\n{}Its `## Decision` section, quoted from `docs/decisions/{}-*.md`:\n",
        heading(delivered),
        replacement_note(delivered),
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

fn by_reference_text(delivered: &DeliveredDecision, path: &str) -> String {
    format!(
        "\n{}\n{}Its text is too long to quote within the size limit of this note. It is in `docs/decisions/{}-*.md`, `soroe context {path}` lists it, and the MCP tool `read_decision` gives it in full.\n",
        heading(delivered),
        replacement_note(delivered),
        delivered.decision.id
    )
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

fn shortened(text: &str, longest: usize) -> String {
    if text.chars().count() <= longest {
        return text.to_string();
    }
    let mut kept: String = text.chars().take(longest.saturating_sub(1)).collect();
    kept.push(ELLIPSIS);
    kept
}

fn clean(text: &str) -> String {
    let printable: String = text
        .chars()
        .map(|c| {
            if c.is_control() && c != '\n' && c != '\t' {
                REPLACEMENT_CHARACTER
            } else {
                c
            }
        })
        .collect();
    neutralised(&printable)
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
    let room = budget.saturating_sub(length(CUT_ENDING));
    let mut used = 0;
    let mut cut = String::new();
    for c in text.chars() {
        used += c.len_utf16();
        if used > room {
            break;
        }
        cut.push(c);
    }
    cut.push_str(CUT_ENDING);
    cut
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroe_core::domain::{Day, Decision, DecisionText, Origin, ScopeId, Status};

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
                amended: None,
                replaces: Vec::new(),
                text: DecisionText {
                    decision: text.to_string(),
                    why: "Not delivered.".to_string(),
                    check: "Not delivered either.".to_string(),
                },
            },
            proposed_replacements: Vec::new(),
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

    fn numbered(count: usize, text: &str) -> Vec<DeliveredDecision> {
        (1..=count)
            .map(|n| delivered(&format!("D-{n:04}"), &format!("Title {n}"), text))
            .collect()
    }

    fn in_form(worded: &Worded, form: Form) -> Vec<String> {
        worded
            .shown
            .forms()
            .filter(|(_, shown)| *shown == form)
            .map(|(decision, _)| decision.to_string())
            .collect()
    }

    #[test]
    fn a_delivery_states_each_decision_with_its_scope_status_and_text() {
        let worded = of_news(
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
            worded.text,
            "soroe: these decisions of this repository are in force for `src/lib.rs`. soroe lists each decision once per session and agent, so a later edit lists only the decisions not listed yet. A proposed decision applies until an owner of its scope rules on it, and an accepted one was validated by that owner.\n\
             \n\
             D-0001 (proposed, scope `cross-cutting`): Amounts are in cents\n\
             Its `## Decision` section, quoted from `docs/decisions/D-0001-*.md`:\n\
             > Amounts are integers.\n\
             >\n\
             > No floats.\n\
             \n\
             Also in force for this file and listed earlier in this session: D-0002.\n"
        );
        assert!(!worded.text.contains("Not delivered"));
        assert_eq!(in_form(&worded, Form::InFull), ["D-0001"]);
    }

    #[test]
    fn decisions_that_do_not_fit_are_announced_for_the_next_edit_and_not_counted() {
        let long = "word ".repeat(400);
        let worded = of_news(&delivery(numbered(10, &long), &[]), 9_000);
        assert!(length(&worded.text) <= 9_000, "{}", length(&worded.text));
        let in_full = in_form(&worded, Form::InFull);
        let later = in_form(&worded, Form::AnnouncedForLater);
        assert_eq!(in_full, ["D-0001", "D-0002", "D-0003"]);
        assert_eq!(later.len(), 7);
        assert!(
            worded
                .text
                .contains("7 more decisions in force for this file did not fit")
        );
        assert!(worded.text.contains("they come in full with the next edit"));
        assert!(
            worded
                .text
                .contains("- D-0010 (proposed, scope `cross-cutting`): Title 10\n")
        );
        assert!(worded.text.contains("`docs/decisions/<id>-*.md`"));
        for id in &in_full {
            assert!(worded.text.contains(&format!("\n{id} (proposed")), "{id}");
        }
    }

    #[test]
    fn announced_decisions_are_listed_while_they_fit_and_then_counted() {
        let long = "word ".repeat(400);
        let worded = of_news(&delivery(numbered(100, &long), &[]), 9_000);
        assert!(length(&worded.text) <= 9_000, "{}", length(&worded.text));
        assert_eq!(in_form(&worded, Form::AnnouncedForLater).len(), 97);
        assert!(worded.text.contains("They are:\n- D-0004 (proposed"));
        let listed = worded.text.matches("\n- D-").count();
        assert!(listed > 5 && listed < 97, "{listed}");
        assert!(
            worded
                .text
                .ends_with(&format!("\n- and {} more\n", 97 - listed))
        );
    }

    #[test]
    fn a_text_that_does_not_fit_is_skipped_for_the_next_ones() {
        let worded = of_news(
            &delivery(
                vec![
                    delivered("D-0001", "First", &"a ".repeat(1_500)),
                    delivered("D-0002", "Second", &"b ".repeat(3_000)),
                    delivered("D-0003", "Third", "Short."),
                ],
                &[],
            ),
            9_000,
        );
        assert_eq!(in_form(&worded, Form::InFull), ["D-0001", "D-0003"]);
        assert_eq!(in_form(&worded, Form::AnnouncedForLater), ["D-0002"]);
        assert!(length(&worded.text) <= 9_000);
    }

    #[test]
    fn a_text_that_can_never_fit_is_named_with_where_to_read_it_and_others_still_come_in_full() {
        let worded = of_news(
            &delivery(
                vec![
                    delivered("D-0001", "Huge", &"word ".repeat(4_000)),
                    delivered("D-0002", "Short", "Short text."),
                ],
                &[],
            ),
            9_000,
        );
        assert_eq!(
            in_form(&worded, Form::ReferenceOnlyAsItNeverFits),
            ["D-0001"]
        );
        assert_eq!(in_form(&worded, Form::InFull), ["D-0002"]);
        assert!(worded.text.contains("> Short text."));
        assert!(worded.text.contains("D-0001 (proposed, scope `cross-cutting`): Huge\nIts text is too long to quote within the size limit of this note. It is in `docs/decisions/D-0001-*.md`, `soroe context src/lib.rs` lists it, and the MCP tool `read_decision` gives it in full.\n"));
        assert!(!worded.text.contains("word word"));
    }

    fn at_path(path: &str, decisions: Vec<DeliveredDecision>, earlier: &[&str]) -> Worded {
        of_news(
            &News::Decisions(Delivery {
                path: RepositoryPath::parse(path).unwrap(),
                decisions,
                given_earlier: earlier
                    .iter()
                    .map(|id| DecisionId::parse(id).unwrap())
                    .collect(),
            }),
            9_000,
        )
    }

    #[test]
    fn whether_a_text_can_ever_fit_depends_on_the_decision_alone() {
        let long_path = format!("{}/a.rs", "d".repeat(475));
        let near_the_limit = delivered("D-0001", "Near the limit", &"w".repeat(8_200));
        for (path, earlier) in [("a.rs", &[][..]), (long_path.as_str(), &["D-0009"][..])] {
            let worded = at_path(path, vec![near_the_limit.clone()], earlier);
            assert_eq!(
                in_form(&worded, Form::ReferenceOnlyAsItNeverFits),
                ["D-0001"],
                "{path}"
            );
            assert!(length(&worded.text) <= 9_000);
        }
        let fits_alone = delivered("D-0002", "Fits alone", &"w".repeat(7_000));
        for (path, earlier) in [("a.rs", &[][..]), (long_path.as_str(), &["D-0009"][..])] {
            let worded = at_path(path, vec![fits_alone.clone()], earlier);
            assert_eq!(in_form(&worded, Form::InFull), ["D-0002"], "{path}");
            assert!(length(&worded.text) <= 9_000);
            let behind = at_path(
                path,
                vec![
                    delivered("D-0001", "First", &"v".repeat(2_000)),
                    fits_alone.clone(),
                ],
                earlier,
            );
            assert_eq!(in_form(&behind, Form::InFull), ["D-0001"], "{path}");
            assert_eq!(
                in_form(&behind, Form::AnnouncedForLater),
                ["D-0002"],
                "{path}"
            );
        }
    }

    #[test]
    fn many_short_decisions_fill_the_note_in_full() {
        let worded = of_news(
            &delivery(numbered(300, "A short decision of a few words."), &[]),
            9_000,
        );
        let in_full = in_form(&worded, Form::InFull).len();
        let later = in_form(&worded, Form::AnnouncedForLater).len();
        assert!(in_full >= 40, "{in_full}");
        assert_eq!(in_full + later, 300);
        assert!(length(&worded.text) <= 9_000, "{}", length(&worded.text));
        assert!(worded.text.contains(&format!("\n{later} more decisions")));
        assert!(worded.text.ends_with(
            "soroe has not counted them as listed, so they come in full with the next edit of a file they govern. Meanwhile each one is in `docs/decisions/<id>-*.md`.\n"
        ));
    }

    #[test]
    fn a_huge_delivery_stays_within_the_budget_and_says_only_what_it_shows() {
        let earlier: Vec<String> = (2_001..=3_500).map(|n| format!("D-{n:04}")).collect();
        let earlier: Vec<&str> = earlier.iter().map(String::as_str).collect();
        let worded = of_news(
            &delivery(numbered(1_500, "A short decision."), &earlier),
            9_000,
        );
        assert!(length(&worded.text) <= 9_000, "{}", length(&worded.text));
        let in_full = in_form(&worded, Form::InFull);
        assert!(!in_full.is_empty());
        for id in &in_full {
            assert!(worded.text.contains(&format!("\n{id} (proposed")), "{id}");
        }
        assert_eq!(
            in_full.len() + in_form(&worded, Form::AnnouncedForLater).len(),
            1_500
        );
        assert!(!worded.text.contains("[cut to stay"));
        assert!(worded.text.contains("listed earlier in this session"));
    }

    #[test]
    fn long_titles_and_paths_cannot_push_a_delivery_past_its_budget() {
        let title = "t".repeat(5_000);
        let decisions: Vec<DeliveredDecision> = (1..=200)
            .map(|n| delivered(&format!("D-{n:04}"), &title, "x"))
            .collect();
        let worded = of_news(
            &News::Decisions(Delivery {
                path: RepositoryPath::parse(&"segment/".repeat(400)).unwrap(),
                decisions,
                given_earlier: Vec::new(),
            }),
            3_000,
        );
        assert!(length(&worded.text) <= 3_000, "{}", length(&worded.text));
        assert!(!in_form(&worded, Form::InFull).is_empty());
    }

    #[test]
    fn a_decision_that_a_proposed_one_would_replace_says_so() {
        let mut replaced = delivered("D-0001", "Old rule", "Old text.");
        replaced.proposed_replacements = vec![DecisionId::parse("D-0029").unwrap()];
        let mut twice = delivered("D-0002", "Older rule", "Older text.");
        twice.proposed_replacements = vec![
            DecisionId::parse("D-0030").unwrap(),
            DecisionId::parse("D-0031").unwrap(),
        ];
        let worded = of_news(&delivery(vec![replaced, twice], &[]), 9_000);
        assert!(worded.text.contains("D-0001 (proposed, scope `cross-cutting`): Old rule\nD-0029, proposed and not yet ruled on, would replace it.\nIts `## Decision`"));
        assert!(
            worded.text.contains(
                "D-0030, D-0031, proposed and not yet ruled on, would each replace it.\n"
            )
        );
    }

    #[test]
    fn control_characters_never_reach_the_agent() {
        let worded = of_news(
            &delivery(
                vec![delivered(
                    "D-0001",
                    "Bell\u{7} title",
                    "Red \u{1b}[31mtext\u{1b}[0m and a bell \u{7}.\tTabbed\nNext \u{9b} line.",
                )],
                &[],
            ),
            9_000,
        );
        assert!(
            !worded
                .text
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\t')
        );
        assert!(
            worded
                .text
                .contains("> Red \u{FFFD}[31mtext\u{FFFD}[0m and a bell \u{FFFD}.\tTabbed\n")
        );
        let problems = of_news(
            &News::KnowledgeUnavailable {
                path: RepositoryPath::parse("src/lib.rs").unwrap(),
                error: SourceUnavailable("bad \u{1b}]0;title\u{7}".to_string()),
            },
            9_000,
        );
        assert!(!problems.text.contains('\u{1b}'));
    }

    #[test]
    fn the_budget_counts_what_claude_code_counts() {
        assert_eq!(length("é😀"), 3);
        let text = within(&"😀".repeat(100), 60);
        assert!(length(&text) <= 60);
    }

    #[test]
    fn a_system_reminder_tag_in_a_decision_cannot_close_the_reminder() {
        let worded = of_news(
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
        let text = worded.text;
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
        let worded = of_news(
            &News::KnowledgeHasProblems {
                path: RepositoryPath::parse("src/lib.rs").unwrap(),
                findings,
            },
            9_000,
        );
        assert!(worded.text.starts_with("soroe: the knowledge files of this repository have 7 problems, so soroe cannot say which decisions are in force for `src/lib.rs`."));
        assert!(
            worded
                .text
                .contains("- docs/scopes/billing.md:5: unknown key `owner`\n- and 2 more\n")
        );
        assert_eq!(worded.shown, Shown::nothing());
    }

    #[test]
    fn unreadable_knowledge_is_stated_as_a_fact() {
        let worded = of_news(
            &News::KnowledgeUnavailable {
                path: RepositoryPath::parse("src/lib.rs").unwrap(),
                error: SourceUnavailable("cannot read the repository: denied".to_string()),
            },
            9_000,
        );
        assert_eq!(
            worded.text,
            "soroe: the knowledge files of this repository cannot be read, so soroe cannot say which decisions are in force for `src/lib.rs`: cannot read the repository: denied. soroe says this once per session, until the files can be read again.\n"
        );
    }
}
