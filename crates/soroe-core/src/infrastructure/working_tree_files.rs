use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::PathBuf;

use super::existing_path::resolved;
use super::markdown_sections::sections_of;
use super::replaced_file::created_beside;
use crate::application::{Creation, FilesOfTheTeam, TreeUnavailable, WorkingTree};
use crate::domain::{Description, Presence};

const SEPARATOR: char = '/';

pub struct WorkingTreeFiles {
    root: PathBuf,
}

enum Found {
    Nothing,
    Link,
    Folder,
    File,
    Other,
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

    fn found(&self, relative: &str, path: &str) -> Result<Found, TreeUnavailable> {
        match fs::symlink_metadata(self.absolute(relative)) {
            Ok(metadata) if metadata.file_type().is_symlink() => Ok(Found::Link),
            Ok(metadata) if metadata.is_dir() => Ok(Found::Folder),
            Ok(metadata) if metadata.is_file() => Ok(Found::File),
            Ok(_) => Ok(Found::Other),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Found::Nothing),
            Err(error) => Err(cannot("look at", path, &error)),
        }
    }

    fn folders_on_the_way(&self, path: &str) -> Result<(), TreeUnavailable> {
        let segments: Vec<&str> = path.split(SEPARATOR).collect();
        for count in 1..segments.len() {
            let relative = segments[..count].join("/");
            if let Found::Nothing = self.found(&relative, path)? {
                match fs::create_dir(self.absolute(&relative)) {
                    Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                        return Err(cannot("create the folders of", path, &error));
                    }
                    _ => {}
                }
            }
            match self.found(&relative, path)? {
                Found::Folder => {}
                Found::Link => return Err(through_a_link(path, &relative)),
                Found::Nothing | Found::File | Found::Other => {
                    return Err(TreeUnavailable(format!(
                        "cannot create {path}: {relative} is not a folder"
                    )));
                }
            }
        }
        Ok(())
    }
}

fn cannot(action: &str, path: &str, error: &io::Error) -> TreeUnavailable {
    TreeUnavailable(format!("cannot {action} {path}: {error}"))
}

fn through_a_link(path: &str, link: &str) -> TreeUnavailable {
    TreeUnavailable(format!(
        "cannot create {path}: {link} is a symbolic link, and soroe writes nothing through one"
    ))
}

fn nothing_left(path: &str, error: &io::Error) -> TreeUnavailable {
    TreeUnavailable(format!(
        "cannot write {path}: {error}. Nothing of {path} was left in the repository"
    ))
}

impl WorkingTree for WorkingTreeFiles {
    fn presence(&self, path: &str) -> Result<Presence, TreeUnavailable> {
        let segments: Vec<&str> = path.split(SEPARATOR).collect();
        for count in 1..=segments.len() {
            let relative = segments[..count].join("/");
            let last = count == segments.len();
            match self.found(&relative, path)? {
                Found::Nothing => return Ok(Presence::Absent),
                Found::Link => return Ok(Presence::Link(relative)),
                Found::Folder if last => return Ok(Presence::Folder),
                Found::Folder => {}
                Found::File if last => return Ok(Presence::File),
                Found::Other if last => return Ok(Presence::Other),
                Found::File | Found::Other => return Ok(Presence::UnderAFile),
            }
        }
        Ok(Presence::Absent)
    }

    fn read_text(&self, path: &str) -> Result<Option<String>, TreeUnavailable> {
        match fs::read_to_string(self.absolute(path)) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(cannot("read", path, &error)),
        }
    }

    fn create_folder(&self, path: &str) -> Result<Creation, TreeUnavailable> {
        self.folders_on_the_way(path)?;
        let created = fs::create_dir(self.absolute(path));
        match (created, self.found(path, path)?) {
            (Ok(()), _) => Ok(Creation::Created),
            (Err(_), Found::Link) => Err(through_a_link(path, path)),
            (Err(error), Found::Folder) if error.kind() == io::ErrorKind::AlreadyExists => {
                Ok(Creation::AlreadyThere)
            }
            (Err(error), _) => Err(cannot("create", path, &error)),
        }
    }

    fn create_file(&self, path: &str, text: &str) -> Result<Creation, TreeUnavailable> {
        self.folders_on_the_way(path)?;
        let absolute = self.absolute(path);
        let (Some(folder), Some(name)) = (absolute.parent(), absolute.file_name()) else {
            return Err(TreeUnavailable(format!(
                "cannot create {path}: it names no file"
            )));
        };
        let (temporary, file) = created_beside(folder, &name.to_string_lossy())
            .map_err(|error| nothing_left(path, &error))?;
        let linked = written(file, text).and_then(|()| fs::hard_link(&temporary, &absolute));
        let removed = fs::remove_file(&temporary);
        match linked {
            Ok(()) => removed.map(|()| Creation::Created).map_err(|error| {
                TreeUnavailable(format!(
                    "wrote {path} whole, but cannot remove the temporary file {}: {error}",
                    temporary.display()
                ))
            }),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                Ok(Creation::AlreadyThere)
            }
            Err(error) => Err(nothing_left(path, &error)),
        }
    }
}

impl FilesOfTheTeam for WorkingTreeFiles {
    fn names_in(&self, folder: &str) -> Result<Vec<String>, TreeUnavailable> {
        if !folder.is_empty() && self.presence(folder)? != Presence::Folder {
            return Ok(Vec::new());
        }
        let shown = if folder.is_empty() { "." } else { folder };
        let unreadable = |error: io::Error| cannot("list", shown, &error);
        let mut names = Vec::new();
        for entry in fs::read_dir(self.absolute(folder)).map_err(unreadable)? {
            if let Ok(name) = entry.map_err(unreadable)?.file_name().into_string() {
                names.push(name);
            }
        }
        names.sort();
        Ok(names)
    }

    fn description_in(&self, path: &str) -> Result<Description, TreeUnavailable> {
        let bytes = fs::read(self.absolute(path)).map_err(|error| cannot("read", path, &error))?;
        Ok(Description::new(sections_of(&String::from_utf8_lossy(
            &bytes,
        ))))
    }

    fn leads_to(&self, path: &str, target: &str) -> bool {
        let named = self.absolute(path);
        let followed = match (fs::read_link(&named), named.parent()) {
            (Ok(link), Some(folder)) => folder.join(link),
            _ => named,
        };
        resolved(&followed) == resolved(&self.absolute(target))
    }
}

fn written(mut file: File, text: &str) -> io::Result<()> {
    file.write_all(text.as_bytes())
        .and_then(|()| file.flush())
        .and_then(|()| file.sync_all())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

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

        fn names(&self, folder: &str) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(self.0.join(folder))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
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
        assert_eq!(scratch.names("a"), ["b.md"]);
    }

    #[test]
    fn says_when_a_folder_on_the_way_is_a_file() {
        let scratch = Scratch::new("under-a-file");
        fs::write(scratch.0.join("docs"), "").unwrap();
        let tree = WorkingTreeFiles::at(&scratch.0);
        assert_eq!(tree.presence("docs/scopes"), Ok(Presence::UnderAFile));
        assert_eq!(tree.presence("docs/scopes/x.md"), Ok(Presence::UnderAFile));
        assert!(tree.create_folder("docs/scopes").is_err());
        assert!(tree.create_file("docs/scopes/x.md", "x").is_err());
        assert_eq!(scratch.names(""), ["docs"]);
    }

    #[test]
    fn a_folder_where_the_file_goes_is_left_and_no_temporary_file_stays() {
        let scratch = Scratch::new("unwritable");
        fs::create_dir(scratch.0.join("AGENTS.md")).unwrap();
        let tree = WorkingTreeFiles::at(&scratch.0);
        assert_eq!(
            tree.create_file("AGENTS.md", "text"),
            Ok(Creation::AlreadyThere)
        );
        assert_eq!(scratch.names(""), ["AGENTS.md"]);
        assert!(scratch.0.join("AGENTS.md").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_at_or_on_the_way_is_named_and_never_written_through() {
        use std::os::unix::fs::symlink;

        let scratch = Scratch::new("links");
        let outside = scratch.0.join("outside");
        let root = scratch.0.join("root");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&root).unwrap();
        fs::write(outside.join("file"), "").unwrap();
        symlink(&outside, root.join("docs")).unwrap();
        symlink(outside.join("nowhere"), root.join(".github")).unwrap();
        symlink(outside.join("file"), root.join("AGENTS.md")).unwrap();
        fs::create_dir(root.join("inside")).unwrap();
        symlink("inside", root.join(".claude")).unwrap();
        let tree = WorkingTreeFiles::at(&root);
        for (path, link) in [
            ("docs", "docs"),
            ("docs/scopes", "docs"),
            ("docs/scopes/cross-cutting.md", "docs"),
            (".github/workflows/soroe.yml", ".github"),
            ("AGENTS.md", "AGENTS.md"),
            (".claude/settings.json", ".claude"),
        ] {
            assert_eq!(tree.presence(path), Ok(Presence::Link(link.to_string())));
        }
        for (path, link) in [
            ("docs/scopes/cross-cutting.md", "docs"),
            (".github/workflows/soroe.yml", ".github"),
            (".claude/settings.json", ".claude"),
        ] {
            assert_eq!(
                tree.create_file(path, "text"),
                Err(TreeUnavailable(format!(
                    "cannot create {path}: {link} is a symbolic link, and soroe writes nothing through one"
                )))
            );
        }
        assert_eq!(
            tree.create_folder("docs/decisions"),
            Err(TreeUnavailable(
                "cannot create docs/decisions: docs is a symbolic link, and soroe writes nothing through one".to_string()
            ))
        );
        assert!(tree.create_folder("docs").is_err());
        assert_eq!(scratch.names("outside"), ["file"]);
        assert!(scratch.names("root/inside").is_empty());
        assert_eq!(fs::read_to_string(outside.join("file")).unwrap(), "");
    }
}
