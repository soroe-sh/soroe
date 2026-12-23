use crate::domain::WrittenSection;

const LEVEL_TWO_HEADING_PREFIX: &str = "## ";
const COMMENT_OPENING: &str = "<!--";
const COMMENT_CLOSING: &str = "-->";
const FENCE_MARKERS: [char; 2] = ['`', '~'];
const SHORTEST_FENCE: usize = 3;
const MOST_INDENTATION_BEFORE_A_BLOCK: usize = 3;

pub fn opens_a_fence(line: &str) -> bool {
    Fence::opened_by(line).is_some()
}

pub fn holds_a_comment_opening(line: &str) -> bool {
    line.contains(COMMENT_OPENING)
}

pub fn sections_of(markdown: &str) -> Vec<WrittenSection> {
    read(markdown).finish()
}

pub fn headings_of(markdown: &str) -> Vec<Heading> {
    read(markdown).headings
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    pub line_index: usize,
    pub title: String,
}

fn read(markdown: &str) -> Reading {
    let mut reading = Reading::default();
    for (line_index, line) in markdown.lines().enumerate() {
        reading.line_index = line_index;
        reading.take(line);
    }
    reading
}

#[derive(Default)]
struct Reading {
    finished: Vec<WrittenSection>,
    current: Option<WrittenSection>,
    headings: Vec<Heading>,
    line_index: usize,
    inside_comment: bool,
    open_fence: Option<Fence>,
}

#[derive(Clone, Copy)]
struct Fence {
    marker: char,
    length: usize,
}

impl Fence {
    fn opened_by(line: &str) -> Option<Self> {
        let fence = Self::of(line)?;
        let is_an_opening =
            fence.marker != '`' || !line.trim_start().trim_start_matches('`').contains('`');
        is_an_opening.then_some(fence)
    }

    fn of(line: &str) -> Option<Self> {
        let indentation = line.len() - line.trim_start_matches(' ').len();
        if indentation > MOST_INDENTATION_BEFORE_A_BLOCK {
            return None;
        }
        let rest = &line[indentation..];
        let marker = rest.chars().next().filter(|c| FENCE_MARKERS.contains(c))?;
        let length = rest.chars().take_while(|c| *c == marker).count();
        (length >= SHORTEST_FENCE).then_some(Self { marker, length })
    }

    fn is_closed_by(self, line: &str) -> bool {
        Self::of(line).is_some_and(|candidate| {
            candidate.marker == self.marker
                && candidate.length >= self.length
                && line.trim().chars().all(|c| c == self.marker)
        })
    }
}

fn comment_opened_by(line: &str) -> Option<&str> {
    let indentation = line.len() - line.trim_start_matches(' ').len();
    if indentation > MOST_INDENTATION_BEFORE_A_BLOCK {
        return None;
    }
    line[indentation..].strip_prefix(COMMENT_OPENING)
}

fn without_closed_comments(line: &str) -> String {
    let mut visible = String::new();
    let mut rest = line;
    while let Some((before, after_opening)) = rest.split_once(COMMENT_OPENING) {
        match after_opening.split_once(COMMENT_CLOSING) {
            Some((_, after)) => {
                visible.push_str(before);
                rest = after;
            }
            None => break,
        }
    }
    visible.push_str(rest);
    visible
}

impl Reading {
    fn take(&mut self, line: &str) {
        if let Some(fence) = self.open_fence {
            if fence.is_closed_by(line) {
                self.open_fence = None;
            }
            self.add_to_current(line);
            return;
        }
        if !self.inside_comment
            && let Some(fence) = Fence::opened_by(line)
        {
            self.open_fence = Some(fence);
            self.add_to_current(line);
            return;
        }
        let visible = self.without_comments(line);
        match visible.trim_end().strip_prefix(LEVEL_TWO_HEADING_PREFIX) {
            Some(title) => self.start(title.trim()),
            None => self.add_to_current(&visible),
        }
    }

    fn without_comments(&mut self, line: &str) -> String {
        let mut rest = line;
        if self.inside_comment {
            match rest.split_once(COMMENT_CLOSING) {
                Some((_, after)) => {
                    self.inside_comment = false;
                    rest = after;
                }
                None => return String::new(),
            }
        } else if let Some(opened) = comment_opened_by(line) {
            match opened.split_once(COMMENT_CLOSING) {
                Some((_, after)) => rest = after,
                None => {
                    self.inside_comment = true;
                    return String::new();
                }
            }
        }
        without_closed_comments(rest)
    }

    fn start(&mut self, title: &str) {
        self.headings.push(Heading {
            line_index: self.line_index,
            title: title.to_string(),
        });
        let previous = self.current.replace(WrittenSection::new(title, ""));
        self.finished.extend(previous);
    }

    fn add_to_current(&mut self, line: &str) {
        if let Some(section) = self.current.as_mut() {
            section.content.push_str(line);
            section.content.push('\n');
        }
    }

    fn finish(mut self) -> Vec<WrittenSection> {
        self.finished.extend(self.current.take());
        self.finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(markdown: &str) -> Vec<(String, String)> {
        sections_of(markdown)
            .into_iter()
            .map(|section| (section.title, section.content.trim().to_string()))
            .collect()
    }

    fn section(title: &str, content: &str) -> (String, String) {
        (title.to_string(), content.to_string())
    }

    #[test]
    fn reads_what_lies_between_one_level_two_heading_and_the_next() {
        assert_eq!(
            summary("## Intent\nA problem.\n\n## Gates\nAll green.\n"),
            [
                section("Intent", "A problem."),
                section("Gates", "All green.")
            ]
        );
    }

    #[test]
    fn text_before_the_first_heading_belongs_to_no_section() {
        assert_eq!(
            summary("Closes #12.\n# Title\n## Intent\nA problem.\n"),
            [section("Intent", "A problem.")]
        );
    }

    #[test]
    fn a_description_with_no_heading_has_no_section() {
        assert!(sections_of("Just a sentence.\n").is_empty());
        assert!(sections_of("").is_empty());
    }

    #[test]
    fn other_levels_of_heading_are_content_not_boundaries() {
        assert_eq!(
            summary("## Intent\n### Detail\nText.\n#### Deeper\n"),
            [section("Intent", "### Detail\nText.\n#### Deeper")]
        );
    }

    #[test]
    fn a_heading_needs_its_space_and_starts_the_line() {
        assert_eq!(
            summary("## Intent\n##Gates\n text ## Gates\n  ## Gates\n"),
            [section("Intent", "##Gates\n text ## Gates\n  ## Gates")]
        );
    }

    #[test]
    fn a_title_ignores_the_blanks_around_it_and_keeps_its_case() {
        assert_eq!(
            summary("##  Decisions applied  \n- D-0001\n## intent\n"),
            [
                section("Decisions applied", "- D-0001"),
                section("intent", "")
            ]
        );
    }

    #[test]
    fn comments_on_one_line_or_many_are_removed() {
        assert_eq!(
            summary(
                "## Intent\n<!-- one -->\n<!--\nmany\n## Gates\n-->\nkept <!-- gone --> text\n"
            ),
            [section("Intent", "kept  text")]
        );
    }

    #[test]
    fn a_comment_marker_in_the_middle_of_a_line_without_a_closing_is_text() {
        assert_eq!(
            summary("## Intent\nUse `<!--` carefully\n## Gates\nOk.\n"),
            [
                section("Intent", "Use `<!--` carefully"),
                section("Gates", "Ok.")
            ]
        );
    }

    #[test]
    fn a_comment_closed_in_the_middle_of_a_line_is_removed() {
        assert_eq!(
            summary("## Intent\nkept <!-- gone --> text <!-- also --> end\n"),
            [section("Intent", "kept  text  end")]
        );
    }

    #[test]
    fn a_comment_that_starts_a_line_and_spans_lines_is_removed() {
        assert_eq!(
            summary("## Intent\n   <!-- first\n## Gates\nHidden.\n--> after\n## Gates\nOk.\n"),
            [section("Intent", "after"), section("Gates", "Ok.")]
        );
    }

    #[test]
    fn a_comment_indented_by_four_spaces_does_not_span_lines() {
        assert_eq!(
            summary("## Intent\n    <!-- open\n## Gates\nOk.\n"),
            [section("Intent", "<!-- open"), section("Gates", "Ok.")]
        );
    }

    #[test]
    fn a_comment_that_never_closes_hides_the_rest() {
        assert_eq!(
            summary("## Intent\nText.\n<!-- open\n## Gates\nHidden.\n"),
            [section("Intent", "Text.")]
        );
    }

    #[test]
    fn a_heading_inside_a_fenced_block_is_content() {
        assert_eq!(
            summary(
                "## Intent\n```md\n## Gates\n```\n~~~~\n## Options discarded\n~~~\n~~~~\n## Gates\nOk.\n"
            ),
            [
                section(
                    "Intent",
                    "```md\n## Gates\n```\n~~~~\n## Options discarded\n~~~\n~~~~"
                ),
                section("Gates", "Ok.")
            ]
        );
    }

    #[test]
    fn a_fence_that_never_closes_swallows_the_rest() {
        assert_eq!(
            summary("## Intent\n```\n## Gates\n"),
            [section("Intent", "```\n## Gates")]
        );
    }

    #[test]
    fn a_comment_marker_inside_a_fenced_block_is_content() {
        assert_eq!(
            summary("## Intent\n```\n<!-- x\n```\n## Gates\nOk.\n"),
            [
                section("Intent", "```\n<!-- x\n```"),
                section("Gates", "Ok.")
            ]
        );
    }

    #[test]
    fn a_fence_inside_a_comment_opens_nothing() {
        assert_eq!(
            summary("## Intent\n<!--\n```\n-->\n## Gates\nOk.\n"),
            [section("Intent", ""), section("Gates", "Ok.")]
        );
    }

    #[test]
    fn each_heading_is_known_with_the_index_of_its_line() {
        assert_eq!(
            headings_of(
                "Intro.\n## Decision\nA.\n```\n## Decision\n```\n<!--\n## Why\n-->\n##  Decision \n"
            ),
            [
                Heading {
                    line_index: 1,
                    title: "Decision".to_string()
                },
                Heading {
                    line_index: 9,
                    title: "Decision".to_string()
                }
            ]
        );
    }

    #[test]
    fn windows_line_endings_are_read_like_unix_ones() {
        assert_eq!(
            summary("## Intent\r\nA problem.\r\n## Gates\r\n"),
            [section("Intent", "A problem."), section("Gates", "")]
        );
    }
}
