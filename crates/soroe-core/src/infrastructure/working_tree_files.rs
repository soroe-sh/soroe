use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use crate::application::{Creation, TreeUnavailable, WorkingTree};
use crate::domain::Presence;

const SEPARATOR: char = '/';

pub struct WorkingTreeFiles {
    root: PathBuf,
}

impl WorkingTreeFiles {
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn absolute(&self, path: &str) -> PathBuf {
        path.split(SEPARATOR)
            .fold(self.root.clone(), |absolute, segment| {
                absolute.join(segment)
            })
    }

    fn parent_folder(&self, path: &str, absolute: &Path) -> Result<(), TreeUnavailable> {
        match absolute.parent() {
            Some(parent) => fs::create_dir_all(parent)
                .map_err(|error| cannot("create the folders of", path, &error)),
            None => Ok(()),
        }
    }
}

fn cannot(action: &str, path: &str, error: &io::Error) -> TreeUnavailable {
    TreeUnavailable(format!("cannot {action} {path}: {error}"))
}

impl WorkingTree for WorkingTreeFiles {
    fn presence(&self, path: &str) -> Result<Presence, TreeUnavailable> {
        let absolute = self.absolute(path);
        match fs::symlink_metadata(&absolute) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Presence::Absent),
            Err(error) if error.kind() == io::ErrorKind::NotADirectory => {
                return Ok(Presence::UnderAFile);
            }
            Err(error) => return Err(cannot("look at", path, &error)),
        }
        Ok(match fs::metadata(&absolute) {
            Ok(metadata) if metadata.is_file() => Presence::File,
            Ok(metadata) if metadata.is_dir() => Presence::Folder,
            Ok(_) | Err(_) => Presence::Other,
        })
    }

    fn read_text(&self, path: &str) -> Result<Option<String>, TreeUnavailable> {
        match fs::read_to_string(self.absolute(path)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(cannot("read", path, &error)),
        }
    }

    fn create_folder(&self, path: &str) -> Result<Creation, TreeUnavailable> {
        let absolute = self.absolute(path);
        self.parent_folder(path, &absolute)?;
        match fs::create_dir(&absolute) {
            Ok(()) => Ok(Creation::Created),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && absolute.is_dir() => {
                Ok(Creation::AlreadyThere)
            }
            Err(error) => Err(cannot("create", path, &error)),
        }
    }

    fn create_file(&self, path: &str, text: &str) -> Result<Creation, TreeUnavailable> {
        let absolute = self.absolute(path);
        self.parent_folder(path, &absolute)?;
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&absolute)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                return Ok(Creation::AlreadyThere);
            }
            Err(error) => return Err(cannot("create", path, &error)),
        };
        file.write_all(text.as_bytes())
            .and_then(|()| file.flush())
            .map_err(|error| cannot("write", path, &error))?;
        Ok(Creation::Created)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/working-tree-files")
                .join(format!("{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn creates_what_is_missing_and_never_writes_over_what_is_there() {
        let scratch = Scratch::new("create");
        let tree = WorkingTreeFiles::at(&scratch.0);
        assert_eq!(tree.presence("a/b.md"), Ok(Presence::Absent));
        assert_eq!(tree.create_file("a/b.md", "one\n"), Ok(Creation::Created));
        assert_eq!(tree.presence("a/b.md"), Ok(Presence::File));
        assert_eq!(tree.presence("a"), Ok(Presence::Folder));
        assert_eq!(
            tree.create_file("a/b.md", "two\n"),
            Ok(Creation::AlreadyThere)
        );
        assert_eq!(tree.read_text("a/b.md"), Ok(Some("one\n".to_string())));
        assert_eq!(tree.read_text("a/c.md"), Ok(None));
        assert_eq!(tree.create_folder("docs/decisions"), Ok(Creation::Created));
        assert_eq!(
            tree.create_folder("docs/decisions"),
            Ok(Creation::AlreadyThere)
        );
        assert!(tree.create_folder("a/b.md").is_err());
        assert_eq!(
            fs::read_to_string(scratch.0.join("a/b.md")).unwrap(),
            "one\n"
        );
    }

    #[test]
    fn says_when_a_folder_on_the_way_is_a_file() {
        let scratch = Scratch::new("under-a-file");
        fs::write(scratch.0.join("docs"), "").unwrap();
        let tree = WorkingTreeFiles::at(&scratch.0);
        assert_eq!(tree.presence("docs/scopes"), Ok(Presence::UnderAFile));
        assert!(tree.create_folder("docs/scopes").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_link_is_something_else_and_is_not_written_through() {
        let scratch = Scratch::new("dangling");
        std::os::unix::fs::symlink(scratch.0.join("nowhere"), scratch.0.join("AGENTS.md")).unwrap();
        let tree = WorkingTreeFiles::at(&scratch.0);
        assert_eq!(tree.presence("AGENTS.md"), Ok(Presence::Other));
        assert_eq!(
            tree.create_file("AGENTS.md", "text"),
            Ok(Creation::AlreadyThere)
        );
        assert!(!scratch.0.join("nowhere").exists());
    }
}
