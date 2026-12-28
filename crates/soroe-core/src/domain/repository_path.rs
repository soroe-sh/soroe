use std::fmt;

const SEPARATOR: char = '/';
const CURRENT: &str = ".";
const PARENT: &str = "..";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RepositoryPath(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathRefusal {
    NamesNothing,
    Absolute,
    Backslash,
    LeavesTheRepository,
    OutsideTheRepository,
    NotUtf8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standpoint {
    Below(Vec<String>),
    NotUtf8,
}

impl RepositoryPath {
    pub fn parse(text: &str) -> Result<Self, PathRefusal> {
        if text.starts_with(SEPARATOR) {
            return Err(PathRefusal::Absolute);
        }
        if text.contains('\\') {
            return Err(PathRefusal::Backslash);
        }
        let mut kept: Vec<&str> = Vec::new();
        for segment in text.split(SEPARATOR) {
            match segment {
                "" | CURRENT => {}
                PARENT => {
                    kept.pop().ok_or(PathRefusal::LeavesTheRepository)?;
                }
                name => kept.push(name),
            }
        }
        if kept.is_empty() {
            return Err(PathRefusal::NamesNothing);
        }
        Ok(Self(kept.join("/")))
    }

    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split(SEPARATOR)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Standpoint {
    pub fn at_the_root() -> Self {
        Self::Below(Vec::new())
    }

    pub fn below_the_root(segments: Vec<String>) -> Self {
        Self::Below(segments)
    }

    pub fn is_the_root(&self) -> bool {
        matches!(self, Self::Below(segments) if segments.is_empty())
    }

    pub fn path_to(&self, text: &str) -> Result<RepositoryPath, PathRefusal> {
        if text.starts_with(SEPARATOR) {
            return Err(PathRefusal::Absolute);
        }
        if text.is_empty() {
            return Err(PathRefusal::NamesNothing);
        }
        let Self::Below(segments) = self else {
            return Err(PathRefusal::NotUtf8);
        };
        let mut joined = segments.clone();
        joined.push(text.to_string());
        RepositoryPath::parse(&joined.join("/"))
    }
}

impl fmt::Display for RepositoryPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for PathRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NamesNothing => "it names no file or directory inside the repository",
            Self::Absolute => "it starts with `/`: give it relative to the root of the repository",
            Self::Backslash => "it holds `\\`: separate the segments of a path with `/`",
            Self::LeavesTheRepository => "it leaves the repository through `..`",
            Self::OutsideTheRepository => "it is outside the repository",
            Self::NotUtf8 => {
                "a name on its way, in the path or in the directory soroe runs in, is not UTF-8, and soroe reads paths as UTF-8"
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalised(text: &str) -> Result<String, PathRefusal> {
        RepositoryPath::parse(text).map(|path| path.to_string())
    }

    #[test]
    fn keeps_a_plain_relative_path_as_it_is() {
        assert_eq!(
            normalised("crates/soroe-core/src/lib.rs"),
            Ok("crates/soroe-core/src/lib.rs".to_string())
        );
    }

    #[test]
    fn drops_current_directories_empty_segments_and_resolved_parents() {
        assert_eq!(normalised("./a//b"), Ok("a/b".to_string()));
        assert_eq!(normalised("a/b/"), Ok("a/b".to_string()));
        assert_eq!(normalised("a/./c/../b"), Ok("a/b".to_string()));
    }

    #[test]
    fn refuses_a_path_that_leaves_the_repository_or_is_not_relative() {
        assert_eq!(normalised("../a"), Err(PathRefusal::LeavesTheRepository));
        assert_eq!(
            normalised("a/../../b"),
            Err(PathRefusal::LeavesTheRepository)
        );
        assert_eq!(normalised("/etc/passwd"), Err(PathRefusal::Absolute));
        assert_eq!(normalised("src\\main.rs"), Err(PathRefusal::Backslash));
    }

    #[test]
    fn refuses_a_path_that_names_nothing() {
        for text in ["", ".", "./", "a/.."] {
            assert_eq!(normalised(text), Err(PathRefusal::NamesNothing), "{text}");
        }
    }

    fn seen_from(segments: &[&str], text: &str) -> Result<String, PathRefusal> {
        Standpoint::below_the_root(segments.iter().map(|segment| segment.to_string()).collect())
            .path_to(text)
            .map(|path| path.to_string())
    }

    #[test]
    fn a_path_is_read_from_the_standpoint_it_is_given_at() {
        assert_eq!(
            seen_from(&["crates", "soroe-core", "src"], "domain/day.rs"),
            Ok("crates/soroe-core/src/domain/day.rs".to_string())
        );
        assert_eq!(
            seen_from(&["crates", "soroe-core", "src"], "../../../docs/README.md"),
            Ok("docs/README.md".to_string())
        );
        assert_eq!(
            seen_from(&[], "./docs//README.md"),
            Ok("docs/README.md".to_string())
        );
        assert!(Standpoint::at_the_root().is_the_root());
        assert!(!Standpoint::below_the_root(vec!["crates".to_string()]).is_the_root());
    }

    #[test]
    fn a_path_seen_from_a_standpoint_cannot_leave_the_repository() {
        assert_eq!(
            seen_from(&["crates", "soroe-core"], "../../../outside.rs"),
            Err(PathRefusal::LeavesTheRepository)
        );
        assert_eq!(seen_from(&["crates"], ".."), Err(PathRefusal::NamesNothing));
        assert_eq!(
            seen_from(&["crates"], "/etc/passwd"),
            Err(PathRefusal::Absolute)
        );
        assert_eq!(
            seen_from(&["crates"], "a\\b.rs"),
            Err(PathRefusal::Backslash)
        );
    }

    #[test]
    fn an_empty_path_names_nothing_from_any_standpoint() {
        assert_eq!(seen_from(&[], ""), Err(PathRefusal::NamesNothing));
        assert_eq!(seen_from(&["crates"], ""), Err(PathRefusal::NamesNothing));
    }

    #[test]
    fn a_standpoint_that_is_not_utf8_reads_no_relative_path() {
        assert_eq!(
            Standpoint::NotUtf8.path_to("x.rs"),
            Err(PathRefusal::NotUtf8)
        );
        assert_eq!(
            Standpoint::NotUtf8.path_to(""),
            Err(PathRefusal::NamesNothing)
        );
        assert_eq!(
            Standpoint::NotUtf8.path_to("/x.rs"),
            Err(PathRefusal::Absolute)
        );
        assert!(!Standpoint::NotUtf8.is_the_root());
    }

    #[test]
    fn keeps_the_case_of_each_segment() {
        assert_eq!(
            normalised("Docs/README.md"),
            Ok("Docs/README.md".to_string())
        );
    }
}
