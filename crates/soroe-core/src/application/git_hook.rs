use std::fmt;
use std::path::{Path, PathBuf};

use super::GitUnavailable;
use crate::domain::{
    COMMIT_MESSAGE_HOOK, HOOK_SCRIPT, HookPlan, HookRefusal, HookSlots, RemovalPlan, SET_ASIDE_HOOK,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HooksDirectory {
    path: PathBuf,
    pub inside_working_tree: bool,
    pub of_this_clone: bool,
}

impl HooksDirectory {
    pub(crate) fn at(path: PathBuf, inside_working_tree: bool) -> Self {
        Self {
            path,
            inside_working_tree,
            of_this_clone: true,
        }
    }

    pub(crate) fn set_by_the_configuration(mut self) -> Self {
        self.of_this_clone = false;
        self
    }

    pub(crate) fn as_path(&self) -> &Path {
        &self.path
    }

    pub fn shown(&self) -> String {
        self.path.display().to_string()
    }

    pub fn hook_shown(&self) -> String {
        self.path.join(COMMIT_MESSAGE_HOOK).display().to_string()
    }

    pub fn set_aside_shown(&self) -> String {
        self.path.join(SET_ASIDE_HOOK).display().to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeptBy {
    SecondName,
    Renaming,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookFilesUnavailable(pub String);

pub trait GitRepository {
    fn hooks_directory(&self) -> Result<HooksDirectory, GitUnavailable>;
}

pub trait HookFiles {
    fn slots(&self, directory: &Path) -> Result<HookSlots, HookFilesUnavailable>;
    fn set_aside(&self, directory: &Path) -> Result<KeptBy, HookFilesUnavailable>;
    fn restore(&self, directory: &Path) -> Result<(), HookFilesUnavailable>;
    fn forget_set_aside(&self, directory: &Path) -> Result<(), HookFilesUnavailable>;
    fn write(&self, directory: &Path, script: &str) -> Result<(), HookFilesUnavailable>;
    fn remove(&self, directory: &Path) -> Result<(), HookFilesUnavailable>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHookInstalled {
    pub directory: HooksDirectory,
    pub plan: HookPlan,
    pub kept_by: Option<KeptBy>,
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
        .slots(directory.as_path())
        .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?;
    let plan = match slots.plan() {
        Ok(plan) => plan,
        Err(refusal) => return Err(GitHookNotChanged::Refused { directory, refusal }),
    };
    let mut kept_by = None;
    match plan {
        HookPlan::Unchanged => {}
        HookPlan::Create | HookPlan::ReplaceEarlierVersion | HookPlan::FinishInterrupted => files
            .write(directory.as_path(), HOOK_SCRIPT)
            .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?,
        HookPlan::SetAsideThenCreate => {
            let kept = files
                .set_aside(directory.as_path())
                .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?;
            if let Err(HookFilesUnavailable(error)) = files.write(directory.as_path(), HOOK_SCRIPT)
            {
                let undone = match kept {
                    KeptBy::SecondName => files.forget_set_aside(directory.as_path()),
                    KeptBy::Renaming => files.restore(directory.as_path()),
                };
                let error = match (kept, undone) {
                    (KeptBy::SecondName, Ok(())) => {
                        format!("{error}. The hook that was there stayed in its place")
                    }
                    (KeptBy::Renaming, Ok(())) => {
                        format!("{error}. The hook that was there was put back")
                    }
                    (_, Err(HookFilesUnavailable(restoring))) => format!(
                        "{error}. The hook that was there could not be put back ({restoring}): it is still under the name {SET_ASIDE_HOOK}, and running the install again finishes it"
                    ),
                };
                return Err(failed(&directory, error));
            }
            kept_by = Some(kept);
        }
    }
    Ok(GitHookInstalled {
        directory,
        plan,
        kept_by,
    })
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
    let plan = match files
        .slots(directory.as_path())
        .map_err(|HookFilesUnavailable(error)| failed(&directory, error))?
        .removal()
    {
        Ok(plan) => plan,
        Err(refusal) => return Err(GitHookNotChanged::Refused { directory, refusal }),
    };
    let done = match plan {
        RemovalPlan::NothingInstalled | RemovalPlan::NotSoroes => Ok(()),
        RemovalPlan::Remove => files.remove(directory.as_path()),
        RemovalPlan::RemoveAndRestore | RemovalPlan::RestoreSetAside => {
            files.restore(directory.as_path())
        }
        RemovalPlan::ForgetSecondName => files.forget_set_aside(directory.as_path()),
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
        Repository(Ok(HooksDirectory::at(
            PathBuf::from("/repo/.git/hooks"),
            false,
        )))
    }

    struct Files {
        slots: RefCell<HookSlots>,
        writable: bool,
        restorable: bool,
        kept_by: KeptBy,
    }

    impl Files {
        fn holding(hook: HookFile, set_aside: HookFile) -> Self {
            Self {
                slots: RefCell::new(HookSlots {
                    hook,
                    set_aside,
                    one_file_under_both_names: false,
                }),
                writable: true,
                restorable: true,
                kept_by: KeptBy::Renaming,
            }
        }

        fn now(&self) -> HookSlots {
            self.slots.borrow().clone()
        }
    }

    fn held(hook: HookFile, set_aside: HookFile) -> HookSlots {
        HookSlots {
            hook,
            set_aside,
            one_file_under_both_names: false,
        }
    }

    impl HookFiles for Files {
        fn slots(&self, _directory: &Path) -> Result<HookSlots, HookFilesUnavailable> {
            Ok(self.now())
        }

        fn set_aside(&self, _directory: &Path) -> Result<KeptBy, HookFilesUnavailable> {
            let mut slots = self.slots.borrow_mut();
            match self.kept_by {
                KeptBy::Renaming => {
                    slots.set_aside = std::mem::replace(&mut slots.hook, HookFile::Absent);
                }
                KeptBy::SecondName => {
                    slots.set_aside = slots.hook.clone();
                    slots.one_file_under_both_names = true;
                }
            }
            Ok(self.kept_by)
        }

        fn restore(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            if !self.restorable {
                return Err(HookFilesUnavailable("busy".to_string()));
            }
            let mut slots = self.slots.borrow_mut();
            slots.hook = std::mem::replace(&mut slots.set_aside, HookFile::Absent);
            slots.one_file_under_both_names = false;
            Ok(())
        }

        fn forget_set_aside(&self, _directory: &Path) -> Result<(), HookFilesUnavailable> {
            if !self.restorable {
                return Err(HookFilesUnavailable("busy".to_string()));
            }
            let mut slots = self.slots.borrow_mut();
            assert!(slots.one_file_under_both_names);
            slots.set_aside = HookFile::Absent;
            slots.one_file_under_both_names = false;
            Ok(())
        }

        fn write(&self, _directory: &Path, script: &str) -> Result<(), HookFilesUnavailable> {
            if !self.writable {
                return Err(HookFilesUnavailable("disk full".to_string()));
            }
            let mut slots = self.slots.borrow_mut();
            slots.hook = HookFile::File(script.as_bytes().to_vec());
            slots.one_file_under_both_names = false;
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

    fn edited() -> HookFile {
        HookFile::File(format!("{HOOK_SCRIPT}echo mine\n").into_bytes())
    }

    #[test]
    fn an_existing_hook_is_set_aside_and_installing_again_changes_nothing() {
        for kept_by in [KeptBy::Renaming, KeptBy::SecondName] {
            let files = Files {
                kept_by,
                ..Files::holding(foreign(), HookFile::Absent)
            };
            let installed = install_git_hook(&repository(), &files).unwrap();
            assert_eq!(installed.plan, HookPlan::SetAsideThenCreate);
            assert_eq!(installed.kept_by, Some(kept_by));
            assert_eq!(files.now(), held(ours(), foreign()));
            let again = install_git_hook(&repository(), &files).unwrap();
            assert_eq!(again.plan, HookPlan::Unchanged);
            let removed = uninstall_git_hook(&repository(), &files).unwrap();
            assert_eq!(removed.plan, RemovalPlan::RemoveAndRestore);
            assert_eq!(files.now(), held(foreign(), HookFile::Absent));
        }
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
        assert_eq!(files.now(), held(foreign(), foreign()));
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
        assert_eq!(files.now(), held(foreign(), HookFile::Absent));
        files.restorable = false;
        let Err(GitHookNotChanged::Files { error, .. }) = install_git_hook(&repository(), &files)
        else {
            panic!("the write did not fail");
        };
        assert!(error.contains("could not be put back (busy)"));
        assert!(error.contains("running the install again finishes it"));
        assert_eq!(files.now(), held(HookFile::Absent, foreign()));
        files.writable = true;
        let finished = install_git_hook(&repository(), &files).unwrap();
        assert_eq!(finished.plan, HookPlan::FinishInterrupted);
        assert_eq!(files.now(), held(ours(), foreign()));
    }

    #[test]
    fn a_failed_write_after_a_second_name_leaves_the_hook_where_it_was() {
        let mut files = Files {
            kept_by: KeptBy::SecondName,
            ..Files::holding(foreign(), HookFile::Absent)
        };
        files.writable = false;
        let Err(GitHookNotChanged::Files { error, .. }) = install_git_hook(&repository(), &files)
        else {
            panic!("the write did not fail");
        };
        assert_eq!(
            error,
            "disk full. The hook that was there stayed in its place"
        );
        assert_eq!(files.now(), held(foreign(), HookFile::Absent));
    }

    #[test]
    fn an_install_that_stopped_half_way_is_finished_or_undone() {
        let renamed = Files::holding(HookFile::Absent, foreign());
        assert_eq!(
            install_git_hook(&repository(), &renamed).unwrap().plan,
            HookPlan::FinishInterrupted
        );
        assert_eq!(renamed.now(), held(ours(), foreign()));
        let renamed = Files::holding(HookFile::Absent, foreign());
        assert_eq!(
            uninstall_git_hook(&repository(), &renamed).unwrap().plan,
            RemovalPlan::RestoreSetAside
        );
        assert_eq!(renamed.now(), held(foreign(), HookFile::Absent));

        let linked = || {
            let files = Files::holding(foreign(), foreign());
            files.slots.borrow_mut().one_file_under_both_names = true;
            files
        };
        let files = linked();
        assert_eq!(
            install_git_hook(&repository(), &files).unwrap().plan,
            HookPlan::FinishInterrupted
        );
        assert_eq!(files.now(), held(ours(), foreign()));
        let files = linked();
        assert_eq!(
            uninstall_git_hook(&repository(), &files).unwrap().plan,
            RemovalPlan::ForgetSecondName
        );
        assert_eq!(files.now(), held(foreign(), HookFile::Absent));
    }

    #[test]
    fn an_edited_soroe_hook_is_left_alone_by_install_and_uninstall() {
        for set_aside in [HookFile::Absent, foreign()] {
            let files = Files::holding(edited(), set_aside.clone());
            for outcome in [
                install_git_hook(&repository(), &files).map(|_| ()),
                uninstall_git_hook(&repository(), &files).map(|_| ()),
            ] {
                assert!(matches!(
                    outcome,
                    Err(GitHookNotChanged::Refused {
                        refusal: HookRefusal::EditedSoroeHook,
                        ..
                    })
                ));
            }
            assert_eq!(files.now(), held(edited(), set_aside));
        }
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
