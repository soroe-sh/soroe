use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const MOST_LINKS_FOLLOWED: usize = 40;
const MOST_ATTEMPTS: u32 = 100;

pub fn replace_whole_file(path: &Path, text: &str) -> io::Result<PathBuf> {
    let target = resolved(path)?;
    let permissions = match fs::metadata(&target) {
        Ok(metadata) => Some(metadata.permissions()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    written_over(&target, text, permissions)?;
    Ok(target)
}

pub fn replace_whole_executable(path: &Path, text: &str) -> io::Result<()> {
    written_over(path, text, executable())
}

#[cfg(unix)]
fn executable() -> Option<fs::Permissions> {
    use std::os::unix::fs::PermissionsExt;
    Some(fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn executable() -> Option<fs::Permissions> {
    None
}

fn written_over(target: &Path, text: &str, permissions: Option<fs::Permissions>) -> io::Result<()> {
    let directory = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (temporary, mut file) = created_beside(&directory, &name)?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| match &permissions {
            Some(permissions) => fs::set_permissions(&temporary, permissions.clone()),
            None => Ok(()),
        })
        .and_then(|()| fs::rename(&temporary, target));
    drop(file);
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    if let Ok(directory) = File::open(&directory) {
        let _ = directory.sync_all();
    }
    Ok(())
}

fn resolved(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..MOST_LINKS_FOLLOWED {
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                let link = fs::read_link(&current)?;
                current = match current.parent() {
                    Some(parent) if link.is_relative() => parent.join(link),
                    _ => link,
                };
            }
            Ok(_) => return Ok(current),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(current),
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(format!(
        "{} goes through more than {MOST_LINKS_FOLLOWED} symbolic links",
        path.display()
    )))
}

pub(super) fn created_beside(directory: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    let mut last = None;
    for attempt in 0..MOST_ATTEMPTS {
        let temporary = directory.join(format!(
            ".{name}.soroe-{}-{attempt}.tmp",
            std::process::id()
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => last = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("no free name for a temporary file")))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("soroe-replaced-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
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
    fn a_file_is_created_or_replaced_whole_and_nothing_else_is_left() {
        let scratch = Scratch::new("whole");
        let path = scratch.0.join("settings.json");
        assert_eq!(replace_whole_file(&path, "{}\n").unwrap(), path);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}\n");
        fs::write(&path, "a much longer text than the next one").unwrap();
        replace_whole_file(&path, "short").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "short");
        assert_eq!(scratch.names(), ["settings.json"]);
    }

    #[test]
    fn a_failed_replacement_leaves_the_file_and_no_temporary_file() {
        let scratch = Scratch::new("failed");
        let path = scratch.0.join("settings.json");
        fs::create_dir_all(path.join("occupied")).unwrap();
        assert!(replace_whole_file(&path, "{}").is_err());
        assert!(path.join("occupied").is_dir());
        assert_eq!(scratch.names(), ["settings.json"]);
        assert!(replace_whole_file(&scratch.0.join("absent/settings.json"), "{}").is_err());
        assert_eq!(scratch.names(), ["settings.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_followed_and_its_target_replaced() {
        let scratch = Scratch::new("link");
        fs::create_dir_all(scratch.0.join("shared")).unwrap();
        let target = scratch.0.join("shared/settings.json");
        fs::write(&target, "old").unwrap();
        let link = scratch.0.join("settings.json");
        std::os::unix::fs::symlink("shared/settings.json", &link).unwrap();
        assert_eq!(replace_whole_file(&link, "new").unwrap(), target);
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        assert_eq!(scratch.names(), ["settings.json", "shared"]);
        let mut shared: Vec<String> = fs::read_dir(scratch.0.join("shared"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        shared.sort();
        assert_eq!(shared, ["settings.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn the_permissions_of_the_file_are_kept() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new("permissions");
        let path = scratch.0.join("settings.json");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        replace_whole_file(&path, "new").unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_executable_replaces_a_symbolic_link_itself_and_can_be_run() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new("executable");
        let target = scratch.0.join("elsewhere");
        fs::write(&target, "kept").unwrap();
        let link = scratch.0.join("hook");
        std::os::unix::fs::symlink("elsewhere", &link).unwrap();
        replace_whole_executable(&link, "#!/bin/sh\nexit 0\n").unwrap();
        assert!(
            !fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_to_string(&link).unwrap(), "#!/bin/sh\nexit 0\n");
        assert_eq!(fs::read_to_string(&target).unwrap(), "kept");
        assert_eq!(
            fs::metadata(&link).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(scratch.names(), ["elsewhere", "hook"]);
    }
}
