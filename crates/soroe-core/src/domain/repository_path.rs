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

    #[test]
    fn keeps_the_case_of_each_segment() {
        assert_eq!(
            normalised("Docs/README.md"),
            Ok("Docs/README.md".to_string())
        );
    }
}
