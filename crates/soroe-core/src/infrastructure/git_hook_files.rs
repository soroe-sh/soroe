use std::fs;
use std::io;
use std::path::Path;

use super::replaced_file::replace_whole_executable;
use crate::application::{HookFiles, HookFilesUnavailable};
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

impl HookFiles for GitHookFiles {
    fn slots(&self, directory: &Path) -> Result<HookSlots, HookFilesUnavailable> {
        Ok(HookSlots {
            hook: looked_at(&directory.join(COMMIT_MESSAGE_HOOK))?,
            set_aside: looked_at(&directory.join(SET_ASIDE_HOOK))?,
        })
    }

    fn set_aside(&self, directory: &Path) -> Result<(), HookFilesUnavailable> {
        let hook = directory.join(COMMIT_MESSAGE_HOOK);
        let set_aside = directory.join(SET_ASIDE_HOOK);
        if fs::symlink_metadata(&set_aside).is_ok() {
            return Err(HookFilesUnavailable(format!(
                "{} appeared while soroe was working",
                set_aside.display()
            )));
        }
        fs::rename(&hook, &set_aside).map_err(|error| unavailable("move", &hook, &error))
    }

    fn restore(&self, directory: &Path) -> Result<(), HookFilesUnavailable> {
        let set_aside = directory.join(SET_ASIDE_HOOK);
        fs::rename(&set_aside, directory.join(COMMIT_MESSAGE_HOOK))
            .map_err(|error| unavailable("move back", &set_aside, &error))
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
