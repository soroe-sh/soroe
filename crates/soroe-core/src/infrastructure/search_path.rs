use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::application::Programs;

const SOROE: &str = "soroe";
const WINDOWS_SUFFIX: &str = ".exe";

pub struct SearchPath {
    directories: Vec<PathBuf>,
}

impl SearchPath {
    pub fn from(path: Option<OsString>) -> Self {
        Self {
            directories: path
                .map(|path| env::split_paths(&path).collect())
                .unwrap_or_default(),
        }
    }

    fn finds(&self, program: &str) -> bool {
        let names = if cfg!(windows) {
            vec![format!("{program}{WINDOWS_SUFFIX}"), program.to_string()]
        } else {
            vec![program.to_string()]
        };
        self.directories
            .iter()
            .filter(|directory| !directory.as_os_str().is_empty())
            .any(|directory| names.iter().any(|name| directory.join(name).is_file()))
    }
}

impl Programs for SearchPath {
    fn soroe_is_on_the_path(&self) -> bool {
        self.finds(SOROE)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    #[test]
    fn finds_a_program_in_one_of_the_directories() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/search-path")
            .join(std::process::id().to_string());
        let with = root.join("with");
        let without = root.join("without");
        fs::create_dir_all(&with).unwrap();
        fs::create_dir_all(&without).unwrap();
        let name = if cfg!(windows) { "soroe.exe" } else { "soroe" };
        fs::write(with.join(name), "").unwrap();
        let joined = |directories: &[&Path]| Some(env::join_paths(directories).unwrap());
        assert!(SearchPath::from(joined(&[&without, &with])).soroe_is_on_the_path());
        assert!(!SearchPath::from(joined(&[&without])).soroe_is_on_the_path());
        assert!(!SearchPath::from(None).soroe_is_on_the_path());
        let _ = fs::remove_dir_all(&root);
    }
}
