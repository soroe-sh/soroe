use std::fmt;
use std::path::{Path, PathBuf};

use super::GitUnavailable;
use crate::domain::{HOOK_SCRIPT, HookPlan, HookRefusal, HookSlots, RemovalPlan};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HooksDirectory {
    pub path: PathBuf,
    pub inside_working_tree: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookFilesUnavailable(pub String);

pub trait GitRepository {
    fn hooks_directory(&self) -> Result<HooksDirectory, GitUnavailable>;
}

pub trait HookFiles {
    fn slots(&self, directory: &Path) -> Result<HookSlots, HookFilesUnavailable>;
    fn set_aside(&self, directory: &Path) -> Result<(), HookFilesUnavailable>;
    fn restore(&self, directory: &Path) -> Result<(), HookFilesUnavailable>;
    fn write(&self, directory: &Path, script: &str) -> Result<(), HookFilesUnavailable>;
    fn remove(&self, directory: &Path) -> Result<(), HookFilesUnavailable>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHookInstalled {
    pub directory: HooksDirectory,
    pub plan: HookPlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHookRemoved {
    pub directory: HooksDirectory,
    pub plan: RemovalPlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHookNotChanged {
    Git(GitUnavailable),
    Refused {
        directory: HooksDirectory,
        refusal: HookRefusal,
    },
    Files {
        directory: HooksDirectory,
        error: String,
    },
}

pub fn install_git_hook(
    repository: &impl GitRepository,
    files: &impl HookFiles,
) -> Result<GitHookInstalled, GitHookNotChanged> {
    let directory = repository
        .hooks_directory()
        .map_err(GitHookNotChanged::Git)?;
    let failed = |directory: &HooksDirectory, error: String| GitHookNotChanged::Files {
        directory: directory.clone(),
        error,
    };
    let slots = files
        .slots(&directory.path)
        .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?;
    let plan = match slots.plan() {
        Ok(plan) => plan,
        Err(refusal) => return Err(GitHookNotChanged::Refused { directory, refusal }),
    };
    match plan {
        HookPlan::Unchanged => {}
        HookPlan::Create | HookPlan::ReplaceEarlierVersion => files
            .write(&directory.path, HOOK_SCRIPT)
            .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?,
        HookPlan::SetAsideThenCreate => {
            files
                .set_aside(&directory.path)
                .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?;
            if let Err(HookFilesUnavailable(error)) = files.write(&directory.path, HOOK_SCRIPT) {
                let error = match files.restore(&directory.path) {
                    Ok(()) => format!("{error}. The hook that was there was put back"),
                    Err(HookFilesUnavailable(restoring)) => format!(
                        "{error}. The hook that was there could not be put back ({restoring}): it is still under its new name"
                    ),
                };
                return Err(failed(&directory, error));
            }
        }
    }
    Ok(GitHookInstalled { directory, plan })
}

pub fn uninstall_git_hook(
    repository: &impl GitRepository,
    files: &impl HookFiles,
) -> Result<GitHookRemoved, GitHookNotChanged> {
    let directory = repository
        .hooks_directory()
        .map_err(GitHookNotChanged::Git)?;
    let failed = |directory: &HooksDirectory, error: String| GitHookNotChanged::Files {
        directory: directory.clone(),
        error,
    };
    let plan = files
        .slots(&directory.path)
        .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?
        .removal();
    let done = match plan {
        RemovalPlan::NothingInstalled | RemovalPlan::NotSoroes => Ok(()),
        RemovalPlan::Remove => files.remove(&directory.path),
        RemovalPlan::RemoveAndRestore => files.restore(&directory.path),
    };
    done.map_err(|HookFilesUnavailable(error)| failed(&directory, error))?;
    Ok(GitHookRemoved { directory, plan })
}

impl fmt::Display for HookFilesUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::domain::HookFile;

    struct Repository(Result<HooksDirectory, GitUnavailable>);

    impl GitRepository for Repository {
        fn hooks_directory(&self) -> Result<HooksDirectory, GitUnavailable> {
            self.0.clone()
        }
    }

    fn repository() -> Repository {
        Repository(Ok(HooksDirectory {
            path: PathBuf::from("/repo/.git/hooks"),
            inside_working_tree: false,
        }))
    }

    struct Files {
        slots: RefCell<HookSlots>,
        writable: bool,
        restorable: bool,
    }

    impl Files {
        fn holding(hook: HookFile, set_aside: HookFile) -> Self {
            Self {
                slots: RefCell::new(HookSlots { hook, set_aside }),
                writable: true,
                restorable: true,
            }
        }

        fn now(&self) -> HookSlots {
            self.slots.borrow().clone()
        }
    }

    impl HookFiles for Files {
        fn slots(&self, _directory: &Path) -> Result<HookSlots, HookFilesUnavailable> {
            Ok(self.now())
        }

        fn set_aside(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            let mut slots = self.slots.borrow_mut();
            slots.set_aside = std::mem::replace(&mut slots.hook, HookFile::Absent);
            Ok(())
        }

        fn restore(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            if !self.restorable {
                return Err(HookFilesUnavailable("busy".to_string()));
            }
            let mut slots = self.slots.borrow_mut();
            slots.hook = std::mem::replace(&mut slots.set_aside, HookFile::Absent);
            Ok(())
        }

        fn write(&self, _directory: &Path, script: &str) -> Result<(), HookFilesUnavailable> {
            if !self.writable {
                return Err(HookFilesUnavailable("disk full".to_string()));
            }
            self.slots.borrow_mut().hook = HookFile::File(script.as_bytes().to_vec());
            Ok(())
        }

        fn remove(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            self.slots.borrow_mut().hook = HookFile::Absent;
            Ok(())
        }
    }

    fn foreign() -> HookFile {
        HookFile::File(b"#!/bin/sh\nexit 1\n".to_vec())
    }

    fn ours() -> HookFile {
        HookFile::File(HOOK_SCRIPT.as_bytes().to_vec())
    }

    #[test]
    fn an_existing_hook_is_set_aside_and_installing_again_changes_nothing() {
        let files = Files::holding(foreign(), HookFile::Absent);
        let installed = install_git_hook(&repository(), &files).unwrap();
        assert_eq!(installed.plan, HookPlan::SetAsideThenCreate);
        assert_eq!(
            files.now(),
            HookSlots {
                hook: ours(),
                set_aside: foreign()
            }
        );
        let again = install_git_hook(&repository(), &files).unwrap();
        assert_eq!(again.plan, HookPlan::Unchanged);
        let removed = uninstall_git_hook(&repository(), &files).unwrap();
        assert_eq!(removed.plan, RemovalPlan::RemoveAndRestore);
        assert_eq!(
            files.now(),
            HookSlots {
                hook: foreign(),
                set_aside: HookFile::Absent
            }
        );
    }

    #[test]
    fn a_taken_name_is_refused_and_nothing_is_written() {
        let files = Files::holding(foreign(), foreign());
        assert!(matches!(
            install_git_hook(&repository(), &files),
            Err(GitHookNotChanged::Refused {
                refusal: HookRefusal::SetAsideNameTaken,
                ..
            })
        ));
        assert_eq!(
            files.now(),
            HookSlots {
                hook: foreign(),
                set_aside: foreign()
            }
        );
    }

    #[test]
    fn a_failed_write_puts_the_hook_back() {
        let mut files = Files::holding(foreign(), HookFile::Absent);
        files.writable = false;
        let Err(GitHookNotChanged::Files { error, .. }) = install_git_hook(&repository(), &files)
        else {
            panic!("the write did not fail");
        };
        assert_eq!(error, "disk full. The hook that was there was put back");
        assert_eq!(files.now().hook, foreign());
        files.restorable = false;
        let Err(GitHookNotChanged::Files { error, .. }) = install_git_hook(&repository(), &files)
        else {
            panic!("the write did not fail");
        };
        assert!(error.contains("could not be put back (busy)"));
    }

    #[test]
    fn a_repository_git_cannot_read_is_reported() {
        let broken = Repository(Err(GitUnavailable("not a git repository".to_string())));
        let files = Files::holding(HookFile::Absent, HookFile::Absent);
        assert_eq!(
            install_git_hook(&broken, &files),
            Err(GitHookNotChanged::Git(GitUnavailable(
                "not a git repository".to_string()
            )))
        );
        assert_eq!(files.now().hook, HookFile::Absent);
    }

    #[test]
    fn uninstalling_leaves_a_hook_that_is_not_soroes() {
        let files = Files::holding(foreign(), HookFile::Absent);
        assert_eq!(
            uninstall_git_hook(&repository(), &files).unwrap().plan,
            RemovalPlan::NotSoroes
        );
        assert_eq!(files.now().hook, foreign());
        let installed = Files::holding(ours(), HookFile::Absent);
        assert_eq!(
            uninstall_git_hook(&repository(), &installed).unwrap().plan,
            RemovalPlan::Remove
        );
        assert_eq!(installed.now().hook, HookFile::Absent);
    }
}
