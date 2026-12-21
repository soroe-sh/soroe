use std::fs;
use std::path::{Component, Path};

use super::KnowledgeFiles;
use crate::application::{Located, RepositoryRoot, Workspace};
use crate::domain::RepositoryPath;

const GIT: &str = ".git";
const KNOWLEDGE_DIRECTORIES: [&str; 2] = ["docs/decisions", "docs/scopes"];

pub struct Checkouts;

impl Checkouts {
    pub fn is_checkout_with_knowledge(root: &Path) -> bool {
        root.join(GIT).exists() && holds_knowledge(root)
    }
}

fn holds_knowledge(root: &Path) -> bool {
    KNOWLEDGE_DIRECTORIES
        .iter()
        .any(|knowledge| root.join(knowledge).is_dir())
}

impl Workspace for Checkouts {
    type Source = KnowledgeFiles;

    fn locate(&self, file: &str) -> Option<Located<KnowledgeFiles>> {
        let file = Path::new(file);
        if !file.is_absolute() {
            return None;
        }
        let root = file
            .ancestors()
            .skip(1)
            .find(|directory| directory.join(GIT).exists())?;
        if !holds_knowledge(root) {
            return None;
        }
        let segments = file
            .strip_prefix(root)
            .ok()?
            .components()
            .map(|component| match component {
                Component::Normal(name) => name.to_str().map(str::to_string),
                Component::CurDir => Some(".".to_string()),
                Component::ParentDir => Some("..".to_string()),
                Component::RootDir | Component::Prefix(_) => None,
            })
            .collect::<Option<Vec<String>>>()?;
        if segments.iter().any(|segment| segment == GIT) {
            return None;
        }
        let identity = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
        Some(Located {
            knowledge: KnowledgeFiles::at(root),
            path: RepositoryPath::parse(&segments.join("/")).ok()?,
            repository: RepositoryRoot::at(identity),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("soroe-checkouts-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }

        fn path(&self, relative: &str) -> String {
            self.0.join(relative).to_str().unwrap().to_string()
        }

        fn make(&self, relative: &str) {
            fs::create_dir_all(self.0.join(relative)).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn located(file: &str) -> Option<String> {
        Checkouts
            .locate(file)
            .map(|located| located.path.to_string())
    }

    #[test]
    fn a_file_is_located_in_the_nearest_checkout_that_holds_knowledge() {
        let scratch = Scratch::new("nearest");
        scratch.make("repo/.git");
        scratch.make("repo/docs/scopes");
        assert_eq!(
            located(&scratch.path("repo/src/lib.rs")),
            Some("src/lib.rs".to_string())
        );
        assert_eq!(
            located(&scratch.path("repo/docs/decisions/D-0001-a.md")),
            Some("docs/decisions/D-0001-a.md".to_string())
        );
    }

    #[test]
    fn a_checkout_without_knowledge_is_no_soroe_repository_even_inside_one() {
        let scratch = Scratch::new("nested");
        scratch.make("repo/.git");
        scratch.make("repo/docs/decisions");
        scratch.make("repo/vendor/other/.git");
        assert_eq!(located(&scratch.path("repo/vendor/other/src/a.rs")), None);
    }

    #[test]
    fn a_file_outside_any_checkout_or_given_relative_is_not_located() {
        let scratch = Scratch::new("outside");
        scratch.make("plain/docs/scopes");
        assert_eq!(located(&scratch.path("plain/src/a.rs")), None);
        assert_eq!(located("src/a.rs"), None);
        assert_eq!(located(""), None);
    }

    #[test]
    fn a_file_inside_the_git_directory_is_not_located() {
        let scratch = Scratch::new("git-directory");
        scratch.make("repo/.git/hooks");
        scratch.make("repo/docs/scopes");
        assert_eq!(located(&scratch.path("repo/.git/config")), None);
        assert_eq!(located(&scratch.path("repo/.git/hooks/pre-commit")), None);
        assert_eq!(located(&scratch.path("repo/src/.git/x")), None);
        assert_eq!(
            located(&scratch.path("repo/.github/workflows/a.yml")),
            Some(".github/workflows/a.yml".to_string())
        );
    }

    #[test]
    fn a_located_file_names_the_canonical_root_of_its_repository() {
        let scratch = Scratch::new("identity");
        scratch.make("repo/.git");
        scratch.make("repo/docs/scopes");
        let canonical = fs::canonicalize(scratch.0.join("repo")).unwrap();
        let located = Checkouts.locate(&scratch.path("repo/src/a.rs")).unwrap();
        assert_eq!(located.repository.as_path(), canonical);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(scratch.0.join("repo"), scratch.0.join("alias")).unwrap();
            let through_link = Checkouts.locate(&scratch.path("alias/src/a.rs")).unwrap();
            assert_eq!(through_link.repository, located.repository);
        }
    }

    #[test]
    fn a_checkout_with_knowledge_is_told_apart_from_a_bare_directory() {
        let scratch = Scratch::new("with-knowledge");
        scratch.make("repo/.git");
        scratch.make("repo/docs/decisions");
        scratch.make("plain/docs/decisions");
        scratch.make("empty/.git");
        assert!(Checkouts::is_checkout_with_knowledge(
            &scratch.0.join("repo")
        ));
        assert!(!Checkouts::is_checkout_with_knowledge(
            &scratch.0.join("plain")
        ));
        assert!(!Checkouts::is_checkout_with_knowledge(
            &scratch.0.join("empty")
        ));
    }

    #[test]
    fn a_git_file_of_a_worktree_marks_a_checkout_too() {
        let scratch = Scratch::new("worktree");
        scratch.make("tree/docs/scopes");
        fs::write(scratch.0.join("tree/.git"), "gitdir: /elsewhere\n").unwrap();
        assert_eq!(
            located(&scratch.path("tree/a.rs")),
            Some("a.rs".to_string())
        );
    }
}
