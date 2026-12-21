use std::fs;
use std::io;
use std::path::Path;

use super::replaced_file::replace_whole_executable;
use crate::application::{HookFiles, HookFilesUnavailable, KeptBy};
use crate::domain::{COMMIT_MESSAGE_HOOK, HookFile, HookSlots, SET_ASIDE_HOOK};

pub struct GitHookFiles;

fn unavailable(action: &str, path: &Path, error: &io::Error) -> HookFilesUnavailable {
    HookFilesUnavailable(format!("cannot {action} {}: {error}", path.display()))
}

fn looked_at(path: &Path) -> Result<HookFile, HookFilesUnavailable> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HookFile::Absent),
        Err(error) => return Err(unavailable("look at", path, &error)),
        Ok(_) => {}
    }
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => fs::read(path)
            .map(HookFile::File)
            .map_err(|error| unavailable("read", path, &error)),
        Ok(_) | Err(_) => Ok(HookFile::NotAFile),
    }
}

fn is_a_symbolic_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
}

#[cfg(unix)]
fn one_file(first: &Path, second: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::symlink_metadata(first), fs::symlink_metadata(second)) {
        (Ok(first), Ok(second)) => first.dev() == second.dev() && first.ino() == second.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn one_file(_first: &Path, _second: &Path) -> bool {
    false
}

fn appeared(set_aside: &Path) -> HookFilesUnavailable {
    HookFilesUnavailable(format!(
        "{} appeared while soroe was working. Nothing was written",
        set_aside.display()
    ))
}

impl HookFiles for GitHookFiles {
    fn slots(&self, directory: &Path) -> Result<HookSlots, HookFilesUnavailable> {
        let hook = directory.join(COMMIT_MESSAGE_HOOK);
        let set_aside = directory.join(SET_ASIDE_HOOK);
        Ok(HookSlots {
            hook: looked_at(&hook)?,
            set_aside: looked_at(&set_aside)?,
            one_file_under_both_names: one_file(&hook, &set_aside),
        })
    }

    fn set_aside(&self, directory: &Path) -> Result<KeptBy, HookFilesUnavailable> {
        let hook = directory.join(COMMIT_MESSAGE_HOOK);
        let set_aside = directory.join(SET_ASIDE_HOOK);
        if cfg!(unix) && !is_a_symbolic_link(&hook) {
            match fs::hard_link(&hook, &set_aside) {
                Ok(()) => return Ok(KeptBy::SecondName),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    return Err(appeared(&set_aside));
                }
                Err(_) => {}
            }
        }
        if fs::symlink_metadata(&set_aside).is_ok() {
            return Err(appeared(&set_aside));
        }
        fs::rename(&hook, &set_aside)
            .map(|()| KeptBy::Renaming)
            .map_err(|error| unavailable("move", &hook, &error))
    }

    fn restore(&self, directory: &Path) -> Result<(), HookFilesUnavailable> {
        let set_aside = directory.join(SET_ASIDE_HOOK);
        fs::rename(&set_aside, directory.join(COMMIT_MESSAGE_HOOK))
            .map_err(|error| unavailable("move back", &set_aside, &error))
    }

    fn forget_set_aside(&self, directory: &Path) -> Result<(), HookFilesUnavailable> {
        let hook = directory.join(COMMIT_MESSAGE_HOOK);
        let set_aside = directory.join(SET_ASIDE_HOOK);
        if !one_file(&hook, &set_aside) {
            return Err(HookFilesUnavailable(format!(
                "{} is no longer a second name of {}, so soroe left both",
                set_aside.display(),
                hook.display()
            )));
        }
        fs::remove_file(&set_aside).map_err(|error| unavailable("remove", &set_aside, &error))
    }

    fn write(&self, directory: &Path, script: &str) -> Result<(), HookFilesUnavailable> {
        fs::create_dir_all(directory).map_err(|error| unavailable("create", directory, &error))?;
        let hook = directory.join(COMMIT_MESSAGE_HOOK);
        replace_whole_executable(&hook, script).map_err(|error| unavailable("write", &hook, &error))
    }

    fn remove(&self, directory: &Path) -> Result<(), HookFilesUnavailable> {
        let hook = directory.join(COMMIT_MESSAGE_HOOK);
        fs::remove_file(&hook).map_err(|error| unavailable("remove", &hook, &error))
    }
}
