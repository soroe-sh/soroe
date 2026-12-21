use std::fs;
use std::path::{Path, PathBuf};

use super::replaced_file::replace_whole_file;
use crate::application::{CommitMessage, MessageUnavailable};

pub struct CommitMessageFile(PathBuf);

impl CommitMessageFile {
    pub fn at(path: &Path) -> Self {
        Self(path.to_path_buf())
    }
}

impl CommitMessage for CommitMessageFile {
    fn read(&self) -> Result<String, MessageUnavailable> {
        fs::read_to_string(&self.0)
            .map_err(|error| MessageUnavailable(format!("{}: {error}", self.0.display())))
    }

    fn replace(&self, text: &str) -> Result<(), MessageUnavailable> {
        replace_whole_file(&self.0, text)
            .map(|_| ())
            .map_err(|error| MessageUnavailable(format!("{}: {error}", self.0.display())))
    }
}
