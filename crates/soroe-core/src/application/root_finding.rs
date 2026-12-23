use std::fmt;
use std::path::{Path, PathBuf};

use crate::domain::{PathRefusal, RepositoryPath, Standpoint};

pub trait RepositoryLayout {
    fn surroundings(&self, directory: &Path) -> Surroundings;

    fn holds_knowledge(&self, directory: &Path) -> bool;

    fn segments_below(&self, root: &Path, path: &Path) -> Result<Vec<String>, PathRefusal>;

    fn kind_of(&self, path: &Path) -> PathKind;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    Missing,
    NotADirectory,
    Directory,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surroundings {
    Checkout {
        top: PathBuf,
        standpoint: Standpoint,
        nested_knowledge: Option<PathBuf>,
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
    InsideAnotherRepository {
        start: PathBuf,
        inner: PathBuf,
        top: PathBuf,
    },
    MissingRoot(PathBuf),
    RootNotADirectory(PathBuf),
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
            Surroundings::Checkout {
                top,
                nested_knowledge: Some(inner),
                ..
            } => Err(NoRoot::InsideAnotherRepository { start, inner, top }),
            Surroundings::Checkout {
                top, standpoint, ..
            } => Ok(FoundRoot {
                directory: top,
                standpoint,
            }),
            Surroundings::GitDirectory(git_directory) => Err(NoRoot::InGitDirectory {
                start,
                git_directory,
            }),
            Surroundings::NoCheckout { knowledge } => Err(NoRoot::Outside { start, knowledge }),
        },
        RootRequest::Named(named) => match layout.kind_of(&named) {
            PathKind::Missing => Err(NoRoot::MissingRoot(named)),
            PathKind::NotADirectory => Err(NoRoot::RootNotADirectory(named)),
            PathKind::Directory => match layout.surroundings(&named) {
                Surroundings::Checkout {
                    top, standpoint, ..
                } if !standpoint.is_the_root() && !layout.holds_knowledge(&named) => {
                    Err(NoRoot::BelowTheRoot { named, top })
                }
                _ => Ok(FoundRoot {
                    directory: named,
                    standpoint: Standpoint::at_the_root(),
                }),
            },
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
            Self::InsideAnotherRepository { start, inner, top } => {
                if start == inner {
                    write!(
                        f,
                        "{} holds knowledge files but no `.git`, and it is inside the git repository at {}, so soroe does not know which of the two to read or write. ",
                        inner.display(),
                        top.display()
                    )?;
                } else {
                    write!(
                        f,
                        "{} is inside {}, which holds knowledge files but no `.git`, and inside the git repository at {}, so soroe does not know which of the two to read or write. ",
                        start.display(),
                        inner.display(),
                        top.display()
                    )?;
                }
                write!(
                    f,
                    "Name the one you mean: `--root {}` for {}, or `--root {}` for the repository at {}",
                    inner.display(),
                    inner.display(),
                    top.display(),
                    top.display()
                )
            }
            Self::MissingRoot(named) => write!(
                f,
                "`--root` names {}, which does not exist. Name the root of a repository with `--root <dir>`",
                named.display()
            ),
            Self::RootNotADirectory(named) => write!(
                f,
                "`--root` names {}, which is not a directory. Name the root of a repository with `--root <dir>`",
                named.display()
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
        kinds: BTreeMap<PathBuf, PathKind>,
    }

    impl Layout {
        fn with(mut self, directory: &str, surroundings: Surroundings) -> Self {
            self.surroundings
                .insert(PathBuf::from(directory), surroundings);
            self
        }

        fn being(mut self, path: &str, kind: PathKind) -> Self {
            self.kinds.insert(PathBuf::from(path), kind);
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

        fn segments_below(&self, root: &Path, path: &Path) -> Result<Vec<String>, PathRefusal> {
            path.strip_prefix(root)
                .map_err(|_| PathRefusal::OutsideTheRepository)
                .map(|rest| {
                    rest.iter()
                        .map(|segment| segment.to_string_lossy().into_owned())
                        .collect()
                })
        }

        fn kind_of(&self, path: &Path) -> PathKind {
            self.kinds.get(path).copied().unwrap_or(PathKind::Directory)
        }
    }

    fn checkout(top: &str, below_top: &[&str]) -> Surroundings {
        Surroundings::Checkout {
            top: PathBuf::from(top),
            standpoint: Standpoint::below_the_root(texts(below_top)),
            nested_knowledge: None,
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

    fn find_root_from_the_folder() -> String {
        let layout = Layout::default().with(
            "/outer/vendor/proj",
            Surroundings::Checkout {
                top: PathBuf::from("/outer"),
                standpoint: Standpoint::below_the_root(texts(&["vendor", "proj"])),
                nested_knowledge: Some(PathBuf::from("/outer/vendor/proj")),
            },
        );
        find_root(
            &layout,
            RootRequest::FromHere(PathBuf::from("/outer/vendor/proj")),
        )
        .unwrap_err()
        .to_string()
    }

    #[test]
    fn a_directory_with_knowledge_but_no_git_inside_a_checkout_is_refused_naming_both() {
        let layout = Layout::default().with(
            "/outer/vendor/proj/src",
            Surroundings::Checkout {
                top: PathBuf::from("/outer"),
                standpoint: Standpoint::below_the_root(texts(&["vendor", "proj", "src"])),
                nested_knowledge: Some(PathBuf::from("/outer/vendor/proj")),
            },
        );
        let refused = find_root(
            &layout,
            RootRequest::FromHere(PathBuf::from("/outer/vendor/proj/src")),
        )
        .unwrap_err();
        assert_eq!(
            refused.to_string(),
            "/outer/vendor/proj/src is inside /outer/vendor/proj, which holds knowledge files but no `.git`, and inside the git repository at /outer, so soroe does not know which of the two to read or write. Name the one you mean: `--root /outer/vendor/proj` for /outer/vendor/proj, or `--root /outer` for the repository at /outer"
        );
        let at_the_folder = find_root_from_the_folder();
        assert_eq!(
            at_the_folder,
            "/outer/vendor/proj holds knowledge files but no `.git`, and it is inside the git repository at /outer, so soroe does not know which of the two to read or write. Name the one you mean: `--root /outer/vendor/proj` for /outer/vendor/proj, or `--root /outer` for the repository at /outer"
        );
    }

    #[test]
    fn a_named_root_that_is_missing_or_not_a_directory_is_refused_before_anything_else() {
        let layout = Layout::default()
            .with("/repo/Cargo.toml", checkout("/repo", &["Cargo.toml"]))
            .with("/repo/missing", checkout("/repo", &["missing"]))
            .being("/repo/Cargo.toml", PathKind::NotADirectory)
            .being("/repo/missing", PathKind::Missing);
        assert_eq!(
            find_root(
                &layout,
                RootRequest::Named(PathBuf::from("/repo/Cargo.toml"))
            )
            .unwrap_err()
            .to_string(),
            "`--root` names /repo/Cargo.toml, which is not a directory. Name the root of a repository with `--root <dir>`"
        );
        assert_eq!(
            find_root(&layout, RootRequest::Named(PathBuf::from("/repo/missing")))
                .unwrap_err()
                .to_string(),
            "`--root` names /repo/missing, which does not exist. Name the root of a repository with `--root <dir>`"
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
