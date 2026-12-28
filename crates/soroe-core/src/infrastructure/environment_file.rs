use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::application::{EnvironmentUnavailable, SessionEnvironment};

pub struct EnvironmentFile(Option<PathBuf>);

impl EnvironmentFile {
    pub fn named(variable: Option<OsString>) -> Self {
        Self(
            variable
                .filter(|value| !value.is_empty())
                .map(PathBuf::from),
        )
    }

    fn path(&self) -> Result<&Path, EnvironmentUnavailable> {
        self.0.as_deref().ok_or(EnvironmentUnavailable::NotOffered)
    }
}

impl SessionEnvironment for EnvironmentFile {
    fn read(&self) -> Result<String, EnvironmentUnavailable> {
        let path = self.path()?;
        match fs::read(path) {
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(EnvironmentUnavailable::Failed(format!(
                "cannot read {}: {error}",
                path.display()
            ))),
        }
    }

    fn append(&self, text: &str) -> Result<(), EnvironmentUnavailable> {
        let path = self.path()?;
        OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .and_then(|mut file| file.write_all(text.as_bytes()))
            .map_err(|error| {
                EnvironmentUnavailable::Failed(format!(
                    "cannot append to {}: {error}",
                    path.display()
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{Exported, export_session};
    use crate::domain::SessionReference;

    #[test]
    fn the_export_is_appended_to_the_file_once() {
        let directory =
            std::env::temp_dir().join(format!("soroe-environment-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("env.sh");
        fs::write(&path, "export NODE_ENV=production").unwrap();
        let file = EnvironmentFile::named(Some(path.clone().into_os_string()));
        let reference = SessionReference::parse("claude-code:abc").unwrap();
        assert_eq!(export_session(&file, &reference), Ok(Exported::Appended));
        assert_eq!(export_session(&file, &reference), Ok(Exported::AlreadyLast));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "export NODE_ENV=production\nexport SOROE_SESSION=claude-code:abc\n"
        );
        let absent = EnvironmentFile::named(Some(OsString::new()));
        assert_eq!(
            export_session(&absent, &reference),
            Ok(Exported::NotOffered)
        );
        let missing = EnvironmentFile::named(Some(directory.join("new.sh").into_os_string()));
        assert_eq!(export_session(&missing, &reference), Ok(Exported::Appended));
        let _ = fs::remove_dir_all(&directory);
    }
}
