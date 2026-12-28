use std::fmt;

use super::RepositoryPath;

const SEPARATOR: char = '/';
const ANY_RUN: char = '*';
const ANY_SEGMENTS: &str = "**";
const NEGATION: char = '!';
const UNSUPPORTED: [char; 6] = ['?', '[', ']', '{', '}', '\\'];

#[derive(Debug, Clone, PartialEq, Eq)]
enum PatternSegment {
    AnySegments,
    Segment(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPattern {
    text: String,
    segments: Vec<PatternSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternRefusal {
    Empty,
    LeadingSlash,
    TrailingSlash,
    EmptySegment,
    RelativeSegment(String),
    Negation,
    UnsupportedCharacter(char),
    DoubleStarInsideSegment,
    WhitespaceAroundSegment(String),
}

impl PathPattern {
    pub const SYNTAX: &str = "a pattern is segments separated by `/`, where `*` stands for any characters inside one segment and a whole `**` segment for any number of segments";

    pub fn parse(text: &str) -> Result<Self, PatternRefusal> {
        if text.is_empty() {
            return Err(PatternRefusal::Empty);
        }
        if text.starts_with(SEPARATOR) {
            return Err(PatternRefusal::LeadingSlash);
        }
        if text.ends_with(SEPARATOR) {
            return Err(PatternRefusal::TrailingSlash);
        }
        if text.starts_with(NEGATION) {
            return Err(PatternRefusal::Negation);
        }
        if let Some(character) = text.chars().find(|c| UNSUPPORTED.contains(c)) {
            return Err(PatternRefusal::UnsupportedCharacter(character));
        }
        let segments = text
            .split(SEPARATOR)
            .map(segment)
            .collect::<Result<Vec<PatternSegment>, PatternRefusal>>()?;
        let mut segments = segments;
        segments.dedup_by(|current, previous| {
            current == &PatternSegment::AnySegments && previous == &PatternSegment::AnySegments
        });
        Ok(Self {
            text: text.to_string(),
            segments,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn matches(&self, path: &RepositoryPath) -> bool {
        let path: Vec<&str> = path.segments().collect();
        segments_match(&self.segments, &path)
    }
}

fn segment(text: &str) -> Result<PatternSegment, PatternRefusal> {
    match text {
        "" => Err(PatternRefusal::EmptySegment),
        _ if text.trim() != text => Err(PatternRefusal::WhitespaceAroundSegment(text.to_string())),
        "." | ".." => Err(PatternRefusal::RelativeSegment(text.to_string())),
        ANY_SEGMENTS => Ok(PatternSegment::AnySegments),
        _ if text.contains(ANY_SEGMENTS) => Err(PatternRefusal::DoubleStarInsideSegment),
        _ => Ok(PatternSegment::Segment(text.to_string())),
    }
}

fn segments_match(pattern: &[PatternSegment], path: &[&str]) -> bool {
    let mut pattern_index = 0;
    let mut path_index = 0;
    let mut last_any: Option<(usize, usize)> = None;
    while path_index < path.len() {
        match pattern.get(pattern_index) {
            Some(PatternSegment::AnySegments) => {
                last_any = Some((pattern_index, path_index));
                pattern_index += 1;
            }
            Some(PatternSegment::Segment(expected))
                if segment_matches(expected, path[path_index]) =>
            {
                pattern_index += 1;
                path_index += 1;
            }
            _ => match last_any {
                Some((any_index, any_path_index)) => {
                    pattern_index = any_index + 1;
                    path_index = any_path_index + 1;
                    last_any = Some((any_index, path_index));
                }
                None => return false,
            },
        }
    }
    pattern[pattern_index..]
        .iter()
        .all(|segment| *segment == PatternSegment::AnySegments)
}

fn segment_matches(pattern: &str, segment: &str) -> bool {
    let mut pieces = pattern.split(ANY_RUN);
    let Some(first) = pieces.next() else {
        return segment.is_empty();
    };
    let Some(mut remaining) = segment.strip_prefix(first) else {
        return false;
    };
    let mut pieces: Vec<&str> = pieces.collect();
    let Some(last) = pieces.pop() else {
        return remaining.is_empty();
    };
    for piece in pieces {
        match remaining.find(piece) {
            Some(start) => remaining = &remaining[start + piece.len()..],
            None => return false,
        }
    }
    remaining.ends_with(last)
}

impl fmt::Display for PathPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl fmt::Display for PatternRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::Empty => "it is empty".to_string(),
            Self::LeadingSlash => {
                "it starts with `/`, but every pattern is relative to the repository root"
                    .to_string()
            }
            Self::TrailingSlash => {
                "it ends with `/`: write `<directory>/**` for everything under a directory"
                    .to_string()
            }
            Self::EmptySegment => "it has an empty segment between two `/`".to_string(),
            Self::RelativeSegment(text) => format!("the segment `{text}` is not allowed"),
            Self::Negation => "it starts with `!`, and a pattern cannot exclude paths".to_string(),
            Self::UnsupportedCharacter(character) => {
                format!("`{}` is not allowed", character.escape_default())
            }
            Self::DoubleStarInsideSegment => "`**` is allowed only as a whole segment".to_string(),
            Self::WhitespaceAroundSegment(text) => {
                format!("the segment `{text}` starts or ends with whitespace")
            }
        };
        write!(f, "{reason}; {}", PathPattern::SYNTAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> PathPattern {
        PathPattern::parse(text).unwrap()
    }

    fn path(text: &str) -> RepositoryPath {
        RepositoryPath::parse(text).unwrap()
    }

    fn assert_matches(pattern_text: &str, matching: &[&str], not_matching: &[&str]) {
        let pattern = pattern(pattern_text);
        for text in matching {
            assert!(pattern.matches(&path(text)), "{pattern_text} on {text}");
        }
        for text in not_matching {
            assert!(!pattern.matches(&path(text)), "{pattern_text} on {text}");
        }
    }

    #[test]
    fn literal_segments_match_only_the_same_path() {
        assert_matches(
            "docs/README.md",
            &["docs/README.md"],
            &["docs", "docs/README.md/x", "other/docs/README.md"],
        );
    }

    #[test]
    fn a_double_star_at_the_start_matches_at_any_depth() {
        assert_matches(
            "**/Cargo.toml",
            &["Cargo.toml", "crates/soroe-core/Cargo.toml"],
            &["Cargo.lock", "crates/Cargo.toml/x"],
        );
    }

    #[test]
    fn a_double_star_in_the_middle_matches_any_number_of_segments_none_included() {
        assert_matches(
            "crates/**/tests/*.rs",
            &[
                "crates/tests/cli.rs",
                "crates/soroe-cli/tests/cli.rs",
                "crates/a/b/tests/c.rs",
            ],
            &["crates/soroe-cli/src/main.rs", "tests/cli.rs"],
        );
    }

    #[test]
    fn a_double_star_at_the_end_matches_the_directory_and_everything_under_it() {
        assert_matches(
            "docs/**",
            &["docs", "docs/README.md", "docs/decisions/D-0001-a.md"],
            &["documents/a.md", "src/docs/a.md"],
        );
        assert_matches("**", &["a", "a/b/c"], &[]);
    }

    #[test]
    fn a_star_stays_inside_one_segment() {
        assert_matches(
            "docs/*.md",
            &["docs/README.md", "docs/.md"],
            &["docs/decisions/D-0001-a.md", "docs/README.txt"],
        );
        assert_matches("*", &["Cargo.toml"], &["crates/Cargo.toml"]);
        assert_matches(
            "src/*_test*.rs",
            &["src/a_test.rs", "src/a_test_b.rs"],
            &["src/a.rs", "src/test.rs"],
        );
    }

    #[test]
    fn matching_is_case_sensitive() {
        assert_matches("docs/README.md", &["docs/README.md"], &["docs/readme.md"]);
        assert_matches("Docs/**", &["Docs/a"], &["docs/a"]);
    }

    #[test]
    fn a_trailing_slash_is_refused_with_the_pattern_to_write_instead() {
        let refusal = PathPattern::parse("docs/").unwrap_err();
        assert_eq!(refusal, PatternRefusal::TrailingSlash);
        assert!(
            refusal.to_string().contains("`<directory>/**`"),
            "{refusal}"
        );
    }

    #[test]
    fn refuses_what_is_not_in_the_syntax_and_says_what_is() {
        for (text, refusal) in [
            ("", PatternRefusal::Empty),
            ("/docs/**", PatternRefusal::LeadingSlash),
            ("docs//a.md", PatternRefusal::EmptySegment),
            (
                "docs/../a",
                PatternRefusal::RelativeSegment("..".to_string()),
            ),
            ("./docs", PatternRefusal::RelativeSegment(".".to_string())),
            ("!docs/**", PatternRefusal::Negation),
            ("src/?.rs", PatternRefusal::UnsupportedCharacter('?')),
            ("src/[ab].rs", PatternRefusal::UnsupportedCharacter('[')),
            ("src/{a,b}.rs", PatternRefusal::UnsupportedCharacter('{')),
            ("src\\a.rs", PatternRefusal::UnsupportedCharacter('\\')),
            ("src/**.rs", PatternRefusal::DoubleStarInsideSegment),
            ("src/a**", PatternRefusal::DoubleStarInsideSegment),
            (
                "docs/*.md ",
                PatternRefusal::WhitespaceAroundSegment("*.md ".to_string()),
            ),
            (
                " src/**",
                PatternRefusal::WhitespaceAroundSegment(" src".to_string()),
            ),
            (
                "src/ /a",
                PatternRefusal::WhitespaceAroundSegment(" ".to_string()),
            ),
        ] {
            assert_eq!(PathPattern::parse(text), Err(refusal.clone()), "{text}");
            assert!(
                refusal.to_string().ends_with(PathPattern::SYNTAX),
                "{refusal}"
            );
        }
    }

    #[test]
    fn whitespace_inside_a_segment_is_kept() {
        assert_matches("docs/a b.md", &["docs/a b.md"], &["docs/ab.md"]);
    }

    fn deep_path(depth: usize, last: &str) -> String {
        let mut segments = vec!["a"; depth - 1];
        segments.push(last);
        segments.join("/")
    }

    #[test]
    fn many_double_stars_in_a_row_match_in_polynomial_time() {
        let text = format!("{}x", "**/".repeat(20));
        let pattern = pattern(&text);
        assert_eq!(pattern.segments.len(), 2);
        assert!(!pattern.matches(&path(&deep_path(60, "y"))));
        assert!(pattern.matches(&path(&deep_path(60, "x"))));
    }

    #[test]
    fn alternating_double_stars_match_in_polynomial_time() {
        let text = format!("**/{}x", "a/**/".repeat(20));
        let pattern = pattern(&text);
        assert!(!pattern.matches(&path(&deep_path(60, "y"))));
        assert!(pattern.matches(&path(&deep_path(60, "x"))));
    }

    #[test]
    fn many_stars_in_a_segment_match_in_polynomial_time() {
        let text = format!("{}x", "*a".repeat(30));
        let pattern = pattern(&text);
        let name = "a".repeat(200);
        assert!(!pattern.matches(&path(&name)));
        assert!(pattern.matches(&path(&format!("{name}x"))));
    }

    #[test]
    fn reads_back_as_it_is_written() {
        assert_eq!(pattern("crates/**/*.rs").to_string(), "crates/**/*.rs");
    }
}
