use std::fmt;
use std::path::{Path, PathBuf};

use crate::domain::{PathRefusal, RepositoryPath, Standpoint};

pub trait RepositoryLayout {
    fn surroundings(&self, directory: &Path) -> Surroundings;

    fn holds_knowledge(&self, directory: &Path) -> bool;

    fn segments_below(&self, root: &Path, path: &Path) -> Option<Vec<String>>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surroundings {
    Checkout {
        top: PathBuf,
        below_top: Vec<String>,
    },
    GitDirectory(PathBuf),
    NoCheckout {
        knowledge: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootRequest {
    FromHere(PathBuf),
    Named(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundRoot {
    pub directory: PathBuf,
    pub standpoint: Standpoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoRoot {
    Outside {
        start: PathBuf,
        knowledge: Option<PathBuf>,
    },
    InGitDirectory {
        start: PathBuf,
        git_directory: PathBuf,
    },
    BelowTheRoot {
        named: PathBuf,
        top: PathBuf,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathNotInRepository {
    pub given: String,
    pub refusal: PathRefusal,
}

pub fn find_root(
    layout: &impl RepositoryLayout,
    request: RootRequest,
) -> Result<FoundRoot, NoRoot> {
    match request {
        RootRequest::FromHere(start) => match layout.surroundings(&start) {
            Surroundings::Checkout { top, below_top } => Ok(FoundRoot {
                directory: top,
                standpoint: Standpoint::below_the_root(below_top),
            }),
            Surroundings::GitDirectory(git_directory) => Err(NoRoot::InGitDirectory {
                start,
                git_directory,
            }),
            Surroundings::NoCheckout { knowledge } => Err(NoRoot::Outside { start, knowledge }),
        },
        RootRequest::Named(named) => match layout.surroundings(&named) {
            Surroundings::Checkout { top, below_top }
                if !below_top.is_empty() && !layout.holds_knowledge(&named) =>
            {
                Err(NoRoot::BelowTheRoot { named, top })
            }
            _ => Ok(FoundRoot {
                directory: named,
                standpoint: Standpoint::at_the_root(),
            }),
        },
    }
}

pub fn paths_given(
    layout: &impl RepositoryLayout,
    root: &FoundRoot,
    given: &[String],
) -> Result<Vec<RepositoryPath>, PathNotInRepository> {
    given
        .iter()
        .map(|text| {
            let path = Path::new(text);
            let read = if path.is_absolute() {
                layout
                    .segments_below(&root.directory, path)
                    .ok_or(PathRefusal::OutsideTheRepository)
                    .and_then(|segments| Standpoint::below_the_root(segments).path_to("."))
            } else {
                root.standpoint.path_to(text)
            };
            read.map_err(|refusal| PathNotInRepository {
                given: text.clone(),
                refusal,
            })
        })
        .collect()
}

impl fmt::Display for NoRoot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outside {
                start,
                knowledge: None,
            } => write!(
                f,
                "{} is in no git repository, so soroe does not know which repository to read. Run it inside the working tree of a repository, or name its root with `--root <dir>`",
                start.display()
            ),
            Self::Outside {
                start,
                knowledge: Some(knowledge),
            } => write!(
                f,
                "{} is in no git repository, so soroe does not know which repository to read. {} holds knowledge files: name it with `--root {}` to read it",
                start.display(),
                knowledge.display(),
                knowledge.display()
            ),
            Self::InGitDirectory {
                start,
                git_directory,
            } => write!(
                f,
                "{} is inside {}, where git keeps a repository, and there is no working tree to read there. Run soroe in the working tree, or name its root with `--root <dir>`",
                start.display(),
                git_directory.display()
            ),
            Self::BelowTheRoot { named, top } => write!(
                f,
                "`--root` names {}, a directory inside the repository at {}, not its root. Name the root with `--root {}`, or leave `--root` out and soroe finds it from the current directory",
                named.display(),
                top.display(),
                top.display()
            ),
        }
    }
}

impl fmt::Display for PathNotInRepository {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` is not a path in the repository: {}",
            self.given, self.refusal
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[derive(Default)]
    struct Layout {
        surroundings: BTreeMap<PathBuf, Surroundings>,
        knowledge: Vec<PathBuf>,
    }

    impl Layout {
        fn with(mut self, directory: &str, surroundings: Surroundings) -> Self {
            self.surroundings
                .insert(PathBuf::from(directory), surroundings);
            self
        }

        fn knowing(mut self, directory: &str) -> Self {
            self.knowledge.push(PathBuf::from(directory));
            self
        }
    }

    impl RepositoryLayout for Layout {
        fn surroundings(&self, directory: &Path) -> Surroundings {
            self.surroundings
                .get(directory)
                .cloned()
                .unwrap_or(Surroundings::NoCheckout { knowledge: None })
        }

        fn holds_knowledge(&self, directory: &Path) -> bool {
            self.knowledge.iter().any(|known| known == directory)
        }

        fn segments_below(&self, root: &Path, path: &Path) -> Option<Vec<String>> {
            path.strip_prefix(root).ok().map(|rest| {
                rest.iter()
                    .map(|segment| segment.to_string_lossy().into_owned())
                    .collect()
            })
        }
    }

    fn checkout(top: &str, below_top: &[&str]) -> Surroundings {
        Surroundings::Checkout {
            top: PathBuf::from(top),
            below_top: below_top
                .iter()
                .map(|segment| segment.to_string())
                .collect(),
        }
    }

    fn texts(given: &[&str]) -> Vec<String> {
        given.iter().map(|text| text.to_string()).collect()
    }

    #[test]
    fn from_a_subdirectory_the_root_is_the_top_of_its_checkout() {
        let layout =
            Layout::default().with("/repo/crates/core", checkout("/repo", &["crates", "core"]));
        let found = find_root(
            &layout,
            RootRequest::FromHere(PathBuf::from("/repo/crates/core")),
        )
        .unwrap();
        assert_eq!(found.directory, PathBuf::from("/repo"));
        assert_eq!(
            found.standpoint,
            Standpoint::below_the_root(texts(&["crates", "core"]))
        );
    }

    #[test]
    fn outside_any_checkout_there_is_no_root_and_knowledge_nearby_is_named() {
        let layout = Layout::default().with(
            "/plain/sub",
            Surroundings::NoCheckout {
                knowledge: Some(PathBuf::from("/plain")),
            },
        );
        let refused =
            find_root(&layout, RootRequest::FromHere(PathBuf::from("/plain/sub"))).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "/plain/sub is in no git repository, so soroe does not know which repository to read. /plain holds knowledge files: name it with `--root /plain` to read it"
        );
        let nowhere = find_root(
            &Layout::default(),
            RootRequest::FromHere(PathBuf::from("/home")),
        )
        .unwrap_err();
        assert!(
            nowhere
                .to_string()
                .contains("or name its root with `--root <dir>`"),
            "{nowhere}"
        );
    }

    #[test]
    fn inside_the_git_directory_there_is_no_working_tree_to_read() {
        let layout = Layout::default().with(
            "/repo/.git/hooks",
            Surroundings::GitDirectory(PathBuf::from("/repo/.git")),
        );
        assert_eq!(
            find_root(
                &layout,
                RootRequest::FromHere(PathBuf::from("/repo/.git/hooks"))
            ),
            Err(NoRoot::InGitDirectory {
                start: PathBuf::from("/repo/.git/hooks"),
                git_directory: PathBuf::from("/repo/.git"),
            })
        );
    }

    #[test]
    fn a_named_root_is_read_as_it_is_from_its_top() {
        let layout = Layout::default()
            .with("/repo", checkout("/repo", &[]))
            .with("/scratch/knowledge", checkout("/work", &["scratch"]))
            .knowing("/scratch/knowledge");
        for named in ["/repo", "/scratch/knowledge", "/not/in/a/checkout"] {
            assert_eq!(
                find_root(&layout, RootRequest::Named(PathBuf::from(named))),
                Ok(FoundRoot {
                    directory: PathBuf::from(named),
                    standpoint: Standpoint::at_the_root(),
                }),
                "{named}"
            );
        }
    }

    #[test]
    fn a_named_directory_below_the_top_without_knowledge_is_refused_with_the_root_to_name() {
        let layout = Layout::default().with("/repo/crates", checkout("/repo", &["crates"]));
        let refused =
            find_root(&layout, RootRequest::Named(PathBuf::from("/repo/crates"))).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "`--root` names /repo/crates, a directory inside the repository at /repo, not its root. Name the root with `--root /repo`, or leave `--root` out and soroe finds it from the current directory"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_relative_path_is_read_from_the_standpoint_and_an_absolute_one_from_the_root() {
        let layout = Layout::default();
        let root = FoundRoot {
            directory: PathBuf::from("/repo"),
            standpoint: Standpoint::below_the_root(texts(&["crates", "core"])),
        };
        let read = paths_given(
            &layout,
            &root,
            &texts(&["src/lib.rs", "../../docs/README.md", "/repo/AGENTS.md"]),
        )
        .unwrap();
        let read: Vec<&str> = read.iter().map(RepositoryPath::as_str).collect();
        assert_eq!(
            read,
            ["crates/core/src/lib.rs", "docs/README.md", "AGENTS.md"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_path_outside_the_repository_is_refused() {
        let layout = Layout::default();
        let root = FoundRoot {
            directory: PathBuf::from("/repo"),
            standpoint: Standpoint::below_the_root(texts(&["crates"])),
        };
        for (given, refusal) in [
            ("../../elsewhere.rs", PathRefusal::LeavesTheRepository),
            ("/etc/passwd", PathRefusal::OutsideTheRepository),
            ("/repo/../etc/passwd", PathRefusal::LeavesTheRepository),
            ("/repo", PathRefusal::NamesNothing),
        ] {
            assert_eq!(
                paths_given(&layout, &root, &texts(&[given])),
                Err(PathNotInRepository {
                    given: given.to_string(),
                    refusal,
                }),
                "{given}"
            );
        }
        assert_eq!(
            paths_given(&layout, &root, &texts(&["../../x"]))
                .unwrap_err()
                .to_string(),
            "`../../x` is not a path in the repository: it leaves the repository through `..`"
        );
    }
}
