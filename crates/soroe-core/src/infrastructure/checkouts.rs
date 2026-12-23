use std::fs;
use std::path::{self, Component, Path, PathBuf};

use super::existing_path::resolved;
use crate::application::{PathKind, RepositoryLayout, Surroundings};
use crate::domain::{PathRefusal, Standpoint};

const GIT: &str = ".git";
const KNOWLEDGE_DIRECTORIES: [&str; 2] = ["docs/decisions", "docs/scopes"];
const GIT_DIRECTORY_FILE: &str = "HEAD";
const GIT_DIRECTORY_FOLDERS: [&str; 2] = ["objects", "refs"];

#[derive(Debug, Clone, Default)]
pub struct Checkouts {
    ceilings: Vec<PathBuf>,
}

impl Checkouts {
    pub fn bounded_by(ceilings: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut kept = Vec::new();
        for ceiling in ceilings.into_iter().filter(|ceiling| ceiling.is_absolute()) {
            let canonical = resolved(&ceiling);
            if canonical != ceiling {
                kept.push(canonical);
            }
            kept.push(ceiling);
        }
        Self { ceilings: kept }
    }

    fn is_ceiling(&self, directory: &Path) -> bool {
        self.ceilings.iter().any(|ceiling| ceiling == directory)
    }

    fn walk_from(&self, start: &Path) -> Surroundings {
        let mut knowledge = None;
        for (steps, directory) in start.ancestors().enumerate() {
            if steps > 0 && self.is_ceiling(directory) {
                break;
            }
            if directory.join(GIT).exists() {
                return Surroundings::Checkout {
                    top: directory.to_path_buf(),
                    standpoint: segments(start.strip_prefix(directory).unwrap_or(start))
                        .map_or(Standpoint::NotUtf8, Standpoint::below_the_root),
                    nested_knowledge: knowledge,
                };
            }
            if is_git_directory(directory) {
                return Surroundings::GitDirectory(directory.to_path_buf());
            }
            if knowledge.is_none() && holds_knowledge(directory) {
                knowledge = Some(directory.to_path_buf());
            }
        }
        Surroundings::NoCheckout { knowledge }
    }
}

fn holds_knowledge(root: &Path) -> bool {
    KNOWLEDGE_DIRECTORIES
        .iter()
        .any(|knowledge| root.join(knowledge).is_dir())
}

fn is_git_directory(directory: &Path) -> bool {
    directory.join(GIT_DIRECTORY_FILE).is_file()
        && GIT_DIRECTORY_FOLDERS
            .iter()
            .all(|folder| directory.join(folder).is_dir())
}

fn segments(relative: &Path) -> Option<Vec<String>> {
    relative
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name.to_str().map(str::to_string)),
            Component::ParentDir => Some(Some("..".to_string())),
            Component::CurDir | Component::RootDir | Component::Prefix(_) => None,
        })
        .collect()
}

impl RepositoryLayout for Checkouts {
    fn surroundings(&self, directory: &Path) -> Surroundings {
        let plain = directory.is_absolute()
            && !directory
                .components()
                .any(|component| component == Component::ParentDir);
        let start = if plain {
            directory.to_path_buf()
        } else {
            resolved(&path::absolute(directory).unwrap_or_else(|_| directory.to_path_buf()))
        };
        self.walk_from(&start)
    }

    fn holds_knowledge(&self, directory: &Path) -> bool {
        holds_knowledge(directory)
    }

    fn segments_below(&self, root: &Path, path: &Path) -> Result<Vec<String>, PathRefusal> {
        let resolved_path;
        let relative = match path.strip_prefix(root) {
            Ok(relative) => relative,
            Err(_) => {
                resolved_path = resolved(path);
                resolved_path
                    .strip_prefix(resolved(root))
                    .map_err(|_| PathRefusal::OutsideTheRepository)?
            }
        };
        segments(relative).ok_or(PathRefusal::NotUtf8)
    }

    fn kind_of(&self, path: &Path) -> PathKind {
        match fs::metadata(path) {
            Ok(metadata) if metadata.is_dir() => PathKind::Directory,
            Ok(_) => PathKind::NotADirectory,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => PathKind::Missing,
            Err(_) => PathKind::Directory,
        }
    }
}
