use crate::domain::{NewTicket, StatusEdit, TextLine};
use crate::infrastructure::frontmatter::{written_list, written_value};
use crate::infrastructure::markdown_sections::{holds_a_comment_opening, opens_a_fence};

const FENCE: &str = "---";
const STATUS_KEY_PREFIX: &str = "status: ";
const WHY_ABANDONED: &str = "## Why abandoned";
const LEVEL_TWO_HEADING_PREFIX: &str = "## ";
const HEADING_MARKER: char = '#';
const LONGEST_SHORT_TITLE: usize = 50;
const UNIX_LINE_ENDING: &str = "\n";
const WINDOWS_LINE_ENDING: &str = "\r\n";

pub(super) fn file_stem_of(ticket: &NewTicket) -> Result<String, String> {
    let short_title = short_title_of(&ticket.ticket.title);
    if short_title.is_empty() {
        return Err(format!(
            "the title `{}` gives no file name: use at least one ASCII letter or digit",
            ticket.ticket.title
        ));
    }
    Ok(format!("{}-{short_title}", ticket.ticket.id))
}

fn short_title_of(title: &str) -> String {
    let lowercase = title.to_ascii_lowercase().replace(['\'', '\u{2019}'], "");
    let words: Vec<&str> = lowercase
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mut short_title = String::new();
    for word in words {
        if short_title.is_empty() {
            short_title.push_str(word.get(..LONGEST_SHORT_TITLE).unwrap_or(word));
            continue;
        }
        let separator = "-";
        let longer = short_title.len() + separator.len() + word.len();
        if longer > LONGEST_SHORT_TITLE {
            break;
        }
        short_title.push_str(separator);
        short_title.push_str(word);
    }
    short_title
}

pub(super) fn body_text(what: &str, text: &TextLine) -> Result<(), String> {
    if text.as_str().starts_with(HEADING_MARKER) {
        return Err(format!(
            "{what} `{text}` starts with `#`, so the ticket file would read it as a Markdown heading: start it with something else"
        ));
    }
    if opens_a_fence(text.as_str()) {
        return Err(format!(
            "{what} `{text}` starts with a code fence, so the ticket file would read what follows it as code: start it with something else"
        ));
    }
    if holds_a_comment_opening(text.as_str()) {
        return Err(format!(
            "{what} `{text}` holds `<!--`, which opens a comment in the ticket file and hides what follows: write it another way"
        ));
    }
    Ok(())
}

pub(super) fn text_of(new_ticket: &NewTicket) -> Result<String, String> {
    let ticket = &new_ticket.ticket;
    body_text("the goal", &new_ticket.goal)?;
    for condition in new_ticket.done_when.as_slice() {
        body_text("the condition", condition)?;
    }
    let title = written_value(&ticket.title).ok_or_else(|| {
        format!(
            "the title `{}` needs double quotes in front matter, and quoted text cannot hold `\"` or `\\`",
            ticket.title
        )
    })?;
    let mut text = format!(
        "{FENCE}\nid: {}\ntitle: {title}\nstatus: {}\nscope: {}\ndate: {}\n",
        ticket.id, ticket.status, ticket.scope, ticket.date
    );
    let decisions: Vec<&str> = ticket.decisions.iter().map(|id| id.as_str()).collect();
    let after: Vec<&str> = ticket.after.iter().map(|id| id.as_str()).collect();
    for (key, ids) in [("decisions", decisions), ("after", after)] {
        if let Some(list) = (!ids.is_empty()).then(|| written_list(&ids)).flatten() {
            text.push_str(&format!("{key}: {list}\n"));
        }
    }
    text.push_str(&format!(
        "{FENCE}\n\n# {}: {}\n\n## Goal\n\n{}\n\n## Done when\n\n",
        ticket.id, ticket.title, new_ticket.goal
    ));
    for condition in new_ticket.done_when.as_slice() {
        text.push_str(&format!("- {condition}\n"));
    }
    Ok(text)
}

pub(super) fn with_status(text: &str, edit: &StatusEdit) -> Result<String, String> {
    let mut lines: Vec<String> = text.split_inclusive('\n').map(String::from).collect();
    let status_line =
        index_of_status_line(&lines).ok_or("the front matter has no `status` line to change")?;
    let ending = ending_of(&lines[status_line]).to_string();
    lines[status_line] = format!("{STATUS_KEY_PREFIX}{}{ending}", edit.status);
    if let Some(reason) = &edit.reason_to_add {
        add_reason(&mut lines, reason, line_ending_of(text));
    }
    Ok(lines.concat())
}

fn content_of(line: &str) -> &str {
    line.strip_suffix(ending_of(line)).unwrap_or(line)
}

fn ending_of(line: &str) -> &str {
    if line.ends_with(WINDOWS_LINE_ENDING) {
        WINDOWS_LINE_ENDING
    } else if line.ends_with(UNIX_LINE_ENDING) {
        UNIX_LINE_ENDING
    } else {
        ""
    }
}

fn line_ending_of(text: &str) -> &'static str {
    if text.contains(WINDOWS_LINE_ENDING) {
        WINDOWS_LINE_ENDING
    } else {
        UNIX_LINE_ENDING
    }
}

fn index_of_status_line(lines: &[String]) -> Option<usize> {
    if lines.first().map(|line| content_of(line)) != Some(FENCE) {
        return None;
    }
    lines
        .iter()
        .enumerate()
        .skip(1)
        .take_while(|(_, line)| content_of(line) != FENCE)
        .find(|(_, line)| content_of(line).starts_with(STATUS_KEY_PREFIX))
        .map(|(index, _)| index)
}

fn index_of_body(lines: &[String]) -> usize {
    lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, line)| content_of(line) == FENCE)
        .map_or(lines.len(), |(index, _)| index + 1)
}

fn add_reason(lines: &mut Vec<String>, reason: &TextLine, ending: &str) {
    let body = index_of_body(lines);
    let heading = lines
        .iter()
        .enumerate()
        .skip(body)
        .find(|(_, line)| content_of(line) == WHY_ABANDONED)
        .map(|(index, _)| index);
    match heading {
        Some(heading) => add_reason_to_section(lines, heading, reason, ending),
        None => add_section(lines, reason, ending),
    }
}

fn add_reason_to_section(lines: &mut Vec<String>, heading: usize, reason: &TextLine, ending: &str) {
    let end = lines
        .iter()
        .enumerate()
        .skip(heading + 1)
        .find(|(_, line)| content_of(line).starts_with(LEVEL_TWO_HEADING_PREFIX))
        .map_or(lines.len(), |(index, _)| index);
    let last_written = (heading..end)
        .rev()
        .find(|index| !content_of(&lines[*index]).trim().is_empty())
        .unwrap_or(heading);
    if ending_of(&lines[last_written]).is_empty() {
        lines[last_written].push_str(ending);
    }
    lines.insert(last_written + 1, format!("{ending}{reason}{ending}"));
}

fn add_section(lines: &mut Vec<String>, reason: &TextLine, ending: &str) {
    let ends_with_a_blank_line = lines
        .last()
        .is_some_and(|line| content_of(line).trim().is_empty() && !ending_of(line).is_empty());
    if let Some(last) = lines.last_mut()
        && ending_of(last).is_empty()
    {
        last.push_str(ending);
    }
    let separation = if ends_with_a_blank_line { "" } else { ending };
    lines.push(format!(
        "{separation}{WHY_ABANDONED}{ending}{ending}{reason}{ending}"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::TicketText;
    use crate::domain::{AtLeastOne, Day, DecisionId, ScopeId, Ticket, TicketId, TicketStatus};
    use crate::infrastructure::frontmatter;

    const TICKET: &str = "---\nid: T-0004\ntitle: Something by hand\nstatus: todo\nscope: cross-cutting\ndate: 2026-12-20\n---\n\n# T-0004: Something by hand\n\n## Goal\n\nWritten  by   hand, with odd   spacing.\n\n## Done when\n\n* a star bullet\n";

    fn line(text: &str) -> TextLine {
        TextLine::parse(text).unwrap()
    }

    fn new_ticket(title: &str) -> NewTicket {
        NewTicket {
            ticket: Ticket {
                id: TicketId::parse("T-0010").unwrap(),
                title: title.to_string(),
                status: TicketStatus::Todo,
                scope: ScopeId::parse("cross-cutting").unwrap(),
                date: Day::parse("2026-12-21").unwrap(),
                decisions: vec![
                    DecisionId::parse("D-0009").unwrap(),
                    DecisionId::parse("D-0029").unwrap(),
                ],
                after: Vec::new(),
                abandoned_for: Vec::new(),
                text: TicketText::default(),
            },
            goal: line("Let soroe write tickets."),
            done_when: AtLeastOne::from_vec(vec![line("One."), line("Two.")]).unwrap(),
        }
    }

    fn done() -> StatusEdit {
        StatusEdit {
            status: TicketStatus::Done,
            reason_to_add: None,
        }
    }

    fn abandoned(reason: &str) -> StatusEdit {
        StatusEdit {
            status: TicketStatus::Abandoned,
            reason_to_add: Some(line(reason)),
        }
    }

    #[test]
    fn a_new_ticket_is_written_in_the_documented_format() {
        assert_eq!(
            text_of(&new_ticket("Let soroe write tickets")).unwrap(),
            "---\nid: T-0010\ntitle: Let soroe write tickets\nstatus: todo\nscope: cross-cutting\ndate: 2026-12-21\ndecisions: [D-0009, D-0029]\n---\n\n# T-0010: Let soroe write tickets\n\n## Goal\n\nLet soroe write tickets.\n\n## Done when\n\n- One.\n- Two.\n"
        );
    }

    #[test]
    fn a_new_ticket_reads_back_with_its_title() {
        let text = text_of(&new_ticket("Storage: one repository, per level")).unwrap();
        let document = frontmatter::parse(&text).unwrap();
        assert_eq!(
            document.fields["title"].value,
            frontmatter::Value::Scalar("Storage: one repository, per level".to_string())
        );
    }

    #[test]
    fn a_title_that_front_matter_cannot_hold_is_refused() {
        assert!(text_of(&new_ticket("Storage: \"one\" repository")).is_err());
    }

    #[test]
    fn the_file_name_comes_from_the_title() {
        assert_eq!(
            file_stem_of(&new_ticket("Don't write: tickets, by HAND!")).as_deref(),
            Ok("T-0010-dont-write-tickets-by-hand")
        );
        assert!(file_stem_of(&new_ticket("¿¡!?")).is_err());
    }

    #[test]
    fn a_long_title_gives_a_file_name_cut_between_two_words() {
        let stem = file_stem_of(&new_ticket(
            "Record every misalignment incident between a decision and an agent for two weeks",
        ))
        .unwrap();
        assert_eq!(stem, "T-0010-record-every-misalignment-incident-between-a");
    }

    #[test]
    fn a_long_first_word_is_cut_at_the_same_length() {
        let word = "a".repeat(300);
        let stem = file_stem_of(&new_ticket(&format!("{word} and more"))).unwrap();
        assert_eq!(stem, format!("T-0010-{}", "a".repeat(LONGEST_SHORT_TITLE)));
    }

    #[test]
    fn a_status_change_leaves_every_other_byte_unchanged() {
        let changed = with_status(TICKET, &done()).unwrap();
        assert_eq!(changed, TICKET.replace("status: todo\n", "status: done\n"));
    }

    #[test]
    fn a_file_with_windows_line_endings_keeps_them() {
        let windows = TICKET.replace('\n', "\r\n");

        let changed = with_status(&windows, &abandoned("Superseded.")).unwrap();

        let expected = format!(
            "{}\r\n## Why abandoned\r\n\r\nSuperseded.\r\n",
            windows.replace("status: todo\r\n", "status: abandoned\r\n")
        );
        assert_eq!(changed, expected);
    }

    #[test]
    fn a_reason_is_added_in_its_own_section_at_the_end() {
        let changed = with_status(TICKET, &abandoned("Superseded by T-0005.")).unwrap();
        assert_eq!(
            changed,
            format!(
                "{}\n## Why abandoned\n\nSuperseded by T-0005.\n",
                TICKET.replace("status: todo", "status: abandoned")
            )
        );
    }

    #[test]
    fn abandoning_with_no_reason_to_add_changes_only_the_status() {
        let once = with_status(TICKET, &abandoned("Superseded.")).unwrap();
        let kept = StatusEdit {
            status: TicketStatus::Abandoned,
            reason_to_add: None,
        };
        let twice = with_status(&once, &kept).unwrap();
        assert_eq!(twice, once);
        assert_eq!(twice.matches("Superseded.").count(), 1);
        assert_eq!(twice.matches(WHY_ABANDONED).count(), 1);
    }

    #[test]
    fn text_that_would_read_as_a_heading_is_refused() {
        let mut heading_goal = new_ticket("Write tickets");
        heading_goal.goal = line("## Done when");
        let mut heading_condition = new_ticket("Write tickets");
        heading_condition.done_when =
            AtLeastOne::from_vec(vec![line("One."), line("# Two")]).unwrap();

        assert!(
            text_of(&heading_goal)
                .unwrap_err()
                .starts_with("the goal `## Done when` starts with `#`")
        );
        assert!(
            text_of(&heading_condition)
                .unwrap_err()
                .starts_with("the condition `# Two` starts with `#`")
        );
        assert!(
            body_text("the reason", &line("## Notes"))
                .unwrap_err()
                .starts_with("the reason `## Notes` starts with `#`")
        );
    }

    #[test]
    fn text_that_would_open_a_code_fence_is_refused() {
        for fence in ["```rust", "```", "~~~", "~~~~ text"] {
            let mut fenced_goal = new_ticket("Write tickets");
            fenced_goal.goal = line(fence);
            assert!(
                text_of(&fenced_goal)
                    .unwrap_err()
                    .starts_with(&format!("the goal `{fence}` starts with a code fence")),
                "{fence}"
            );
        }
        assert!(
            body_text("the condition", &line("```"))
                .unwrap_err()
                .starts_with("the condition ````` starts with a code fence")
        );
        assert!(
            body_text("the reason", &line("~~~"))
                .unwrap_err()
                .starts_with("the reason `~~~` starts with a code fence")
        );
    }

    #[test]
    fn code_written_inside_a_line_is_not_a_fence() {
        for text in [
            "`soroe check` passes.",
            "```soroe check``` passes.",
            "Run ``` to see.",
            "~~ struck ~~",
        ] {
            let mut ticket = new_ticket("Write tickets");
            ticket.goal = line(text);
            assert!(text_of(&ticket).is_ok(), "{text}");
        }
    }

    #[test]
    fn text_that_holds_a_comment_opening_is_refused() {
        for comment in [
            "<!-- hidden",
            "<!-- hidden -->",
            "Shown <!-- hidden --> shown",
            "Shown <!--",
        ] {
            let mut commented_goal = new_ticket("Write tickets");
            commented_goal.goal = line(comment);
            assert!(
                text_of(&commented_goal)
                    .unwrap_err()
                    .starts_with(&format!("the goal `{comment}` holds `<!--`")),
                "{comment}"
            );
        }
        assert!(
            body_text("the reason", &line("<!-- why"))
                .unwrap_err()
                .starts_with("the reason `<!-- why` holds `<!--`")
        );
    }

    #[test]
    fn a_goal_that_is_written_reads_back_as_it_was_given() {
        for goal in [
            "`soroe check` passes.",
            "```soroe check``` passes.",
            "Compare a < b and b -> c.",
            "Close issue #12.",
        ] {
            let mut ticket = new_ticket("Write tickets");
            ticket.goal = line(goal);
            let written = text_of(&ticket).unwrap();
            let sections = crate::infrastructure::markdown_sections::sections_of(&written);
            let read: Vec<(&str, &str)> = sections
                .iter()
                .map(|section| (section.title.as_str(), section.content.trim()))
                .collect();
            assert_eq!(
                read,
                [("Goal", goal), ("Done when", "- One.\n- Two.")],
                "{goal}"
            );
        }
    }

    #[test]
    fn a_hash_inside_the_text_is_not_a_heading() {
        let mut ticket = new_ticket("Write tickets");
        ticket.goal = line("Close issue #12.");
        assert!(text_of(&ticket).is_ok());
    }
    #[test]
    fn another_reason_joins_the_section_that_exists() {
        let once = with_status(TICKET, &abandoned("Superseded.")).unwrap();
        let twice = with_status(&once, &abandoned("And too costly.")).unwrap();
        assert_eq!(twice, format!("{once}\nAnd too costly.\n"));
        assert_eq!(twice.matches(WHY_ABANDONED).count(), 1);
    }

    #[test]
    fn a_reason_goes_before_a_section_that_follows() {
        let text = format!("{TICKET}\n## Why abandoned\n\n## Notes\n\nKept.\n");
        let changed = with_status(&text, &abandoned("Superseded.")).unwrap();
        assert_eq!(
            changed,
            format!(
                "{}\n## Why abandoned\n\nSuperseded.\n\n## Notes\n\nKept.\n",
                TICKET.replace("status: todo", "status: abandoned")
            )
        );
    }

    #[test]
    fn a_file_without_a_final_line_ending_gets_one_before_the_reason() {
        let text = TICKET.trim_end_matches('\n');
        let changed = with_status(text, &abandoned("Superseded.")).unwrap();
        assert!(
            changed.ends_with("* a star bullet\n\n## Why abandoned\n\nSuperseded.\n"),
            "{changed}"
        );
    }

    #[test]
    fn a_status_line_in_the_body_is_left_alone() {
        let text = "---\nid: T-0004\nstatus: todo\n---\n\nstatus: todo\n";
        assert_eq!(
            with_status(text, &done()).unwrap(),
            "---\nid: T-0004\nstatus: done\n---\n\nstatus: todo\n"
        );
    }

    #[test]
    fn a_file_with_no_status_line_is_an_error() {
        assert!(with_status("---\nid: T-0004\n---\n\nstatus: todo\n", &done()).is_err());
        assert!(with_status("# no front matter\n", &done()).is_err());
    }
}
