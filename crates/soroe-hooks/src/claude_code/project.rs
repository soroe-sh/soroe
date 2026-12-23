use soroe_core::application::{Creation, HarnessHook, TreeUnavailable, WorkingTree};
use soroe_core::domain::{Harness, HarnessSettings, HarnessSurvey, Presence};

use super::settings::{Change, SETTINGS_FILE, install};

pub const PROJECT_FOLDER: &str = ".claude";

pub struct ProjectSettings<'t, T> {
    tree: &'t T,
}

impl<'t, T: WorkingTree> ProjectSettings<'t, T> {
    pub fn in_tree(tree: &'t T) -> Self {
        Self { tree }
    }
}

impl<T: WorkingTree> HarnessHook for ProjectSettings<'_, T> {
    fn harness(&self) -> Harness {
        Harness::ClaudeCode
    }

    fn survey(&self) -> Result<HarnessSurvey, TreeUnavailable> {
        let in_use = matches!(
            self.tree.presence(PROJECT_FOLDER)?,
            Presence::Folder | Presence::Link(_)
        );
        let settings = match self.tree.presence(SETTINGS_FILE)? {
            Presence::Absent => HarnessSettings::Absent,
            Presence::Link(link) => HarnessSettings::ThroughALink {
                path: SETTINGS_FILE,
                link,
            },
            Presence::File => match self.tree.read_text(SETTINGS_FILE) {
                Ok(Some(text)) => match install(Some(&text)) {
                    Ok(installation) if installation.change == Change::Unchanged => {
                        HarnessSettings::HoldTheHook
                    }
                    Ok(_) => HarnessSettings::HoldOtherSettings,
                    Err(refusal) => HarnessSettings::Unusable(refusal.to_string()),
                },
                Ok(None) => HarnessSettings::Absent,
                Err(TreeUnavailable(error)) => HarnessSettings::Unusable(error),
            },
            Presence::Folder | Presence::Other | Presence::UnderAFile => {
                HarnessSettings::NotAFile(SETTINGS_FILE)
            }
        };
        Ok(HarnessSurvey {
            harness: Harness::ClaudeCode,
            in_use,
            settings_file: SETTINGS_FILE,
            settings,
        })
    }

    fn install(&self) -> Result<Creation, TreeUnavailable> {
        let created = install(None).map_err(|refusal| TreeUnavailable(refusal.to_string()))?;
        self.tree.create_file(SETTINGS_FILE, &created.text)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;

    #[derive(Default)]
    struct Tree {
        folders: Vec<&'static str>,
        files: RefCell<BTreeMap<String, String>>,
    }

    impl WorkingTree for Tree {
        fn presence(&self, path: &str) -> Result<Presence, TreeUnavailable> {
            Ok(if self.folders.contains(&path) {
                Presence::Folder
            } else if self.files.borrow().contains_key(path) {
                Presence::File
            } else {
                Presence::Absent
            })
        }

        fn read_text(&self, path: &str) -> Result<Option<String>, TreeUnavailable> {
            Ok(self.files.borrow().get(path).cloned())
        }

        fn create_folder(&self, _path: &str) -> Result<Creation, TreeUnavailable> {
            Ok(Creation::Created)
        }

        fn create_file(&self, path: &str, text: &str) -> Result<Creation, TreeUnavailable> {
            let mut files = self.files.borrow_mut();
            if files.contains_key(path) {
                return Ok(Creation::AlreadyThere);
            }
            files.insert(path.to_string(), text.to_string());
            Ok(Creation::Created)
        }
    }

    fn settings_of(tree: &Tree) -> (bool, HarnessSettings) {
        let survey = ProjectSettings::in_tree(tree).survey().unwrap();
        assert_eq!(survey.harness, Harness::ClaudeCode);
        (survey.in_use, survey.settings)
    }

    #[test]
    fn surveys_the_project_settings_and_creates_them_only_when_absent() {
        let tree = Tree::default();
        assert_eq!(settings_of(&tree), (false, HarnessSettings::Absent));
        let tree = Tree {
            folders: vec![PROJECT_FOLDER],
            ..Tree::default()
        };
        assert_eq!(settings_of(&tree), (true, HarnessSettings::Absent));
        assert_eq!(
            ProjectSettings::in_tree(&tree).install(),
            Ok(Creation::Created)
        );
        assert_eq!(settings_of(&tree), (true, HarnessSettings::HoldTheHook));
        assert_eq!(
            ProjectSettings::in_tree(&tree).install(),
            Ok(Creation::AlreadyThere)
        );
        tree.files.borrow_mut().insert(
            SETTINGS_FILE.to_string(),
            "{\"model\": \"x\"}\n".to_string(),
        );
        assert_eq!(
            settings_of(&tree),
            (true, HarnessSettings::HoldOtherSettings)
        );
        tree.files
            .borrow_mut()
            .insert(SETTINGS_FILE.to_string(), "{".to_string());
        assert!(matches!(
            settings_of(&tree),
            (true, HarnessSettings::Unusable(reason)) if reason.contains("not valid JSON")
        ));
    }
}
