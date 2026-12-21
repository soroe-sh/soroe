pub const COMMIT_MESSAGE_HOOK: &str = "prepare-commit-msg";
pub const SET_ASIDE_HOOK: &str = "prepare-commit-msg.before-soroe";
const MARKER: &str = "soroe_managed_hook=prepare-commit-msg";
pub const GIT_HOOK_WITHOUT_SOROE: &str =
    "When `soroe` is not on the PATH, the git hook does nothing and the commit goes ahead.";

pub const HOOK_SCRIPT: &str = "#!/bin/sh
soroe_managed_hook=prepare-commit-msg
case \"$0\" in
    */*) hooks_directory=\"${0%/*}\" ;;
    *) hooks_directory=. ;;
esac
hook_set_aside=\"$hooks_directory/prepare-commit-msg.before-soroe\"
if [ -f \"$hook_set_aside\" ] && [ -x \"$hook_set_aside\" ]; then
    \"$hook_set_aside\" \"$@\" || exit $?
fi
if command -v soroe >/dev/null 2>&1; then
    soroe hook git prepare-commit-msg \"$@\"
fi
exit 0
";

pub const HOOK_SCRIPTS: &[&str] = &[HOOK_SCRIPT];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookFile {
    Absent,
    File(Vec<u8>),
    NotAFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ownership {
    Current,
    Earlier,
    Edited,
    Foreign,
}

impl HookFile {
    pub fn is_present(&self) -> bool {
        !matches!(self, Self::Absent)
    }

    fn ownership(&self, versions: &[&str]) -> Option<Ownership> {
        match self {
            Self::File(bytes) => Some(ownership_among(bytes, versions)),
            Self::Absent | Self::NotAFile => None,
        }
    }
}

pub fn ownership(bytes: &[u8]) -> Ownership {
    ownership_among(bytes, HOOK_SCRIPTS)
}

fn ownership_among(bytes: &[u8], versions: &[&str]) -> Ownership {
    if versions
        .last()
        .is_some_and(|current| current.as_bytes() == bytes)
    {
        Ownership::Current
    } else if versions.iter().any(|version| version.as_bytes() == bytes) {
        Ownership::Earlier
    } else if carries_the_marker(bytes) {
        Ownership::Edited
    } else {
        Ownership::Foreign
    }
}

fn carries_the_marker(bytes: &[u8]) -> bool {
    bytes
        .split(|byte| *byte == b'\n')
        .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == MARKER.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookSlots {
    pub hook: HookFile,
    pub set_aside: HookFile,
    pub one_file_under_both_names: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookPlan {
    Unchanged,
    Create,
    ReplaceEarlierVersion,
    SetAsideThenCreate,
    FinishInterrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookRefusal {
    SetAsideNameTaken,
    HookIsNotAFile,
    EditedSoroeHook,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovalPlan {
    NothingInstalled,
    NotSoroes,
    Remove,
    RemoveAndRestore,
    RestoreSetAside,
    ForgetSecondName,
}

impl HookSlots {
    pub fn plan(&self) -> Result<HookPlan, HookRefusal> {
        self.plan_among(HOOK_SCRIPTS)
    }

    pub fn removal(&self) -> Result<RemovalPlan, HookRefusal> {
        self.removal_among(HOOK_SCRIPTS)
    }

    fn interrupted(&self) -> bool {
        self.set_aside.is_present()
            && (self.hook == HookFile::Absent || self.one_file_under_both_names)
    }

    fn plan_among(&self, versions: &[&str]) -> Result<HookPlan, HookRefusal> {
        match (&self.hook, self.hook.ownership(versions)) {
            (HookFile::NotAFile, _) => Err(HookRefusal::HookIsNotAFile),
            (_, Some(Ownership::Current)) => Ok(HookPlan::Unchanged),
            (_, Some(Ownership::Earlier)) => Ok(HookPlan::ReplaceEarlierVersion),
            (_, Some(Ownership::Edited)) => Err(HookRefusal::EditedSoroeHook),
            _ if self.interrupted() => Ok(HookPlan::FinishInterrupted),
            _ if self.set_aside.is_present() => Err(HookRefusal::SetAsideNameTaken),
            (HookFile::Absent, _) => Ok(HookPlan::Create),
            _ => Ok(HookPlan::SetAsideThenCreate),
        }
    }

    fn removal_among(&self, versions: &[&str]) -> Result<RemovalPlan, HookRefusal> {
        match (&self.hook, self.hook.ownership(versions)) {
            (_, Some(Ownership::Current | Ownership::Earlier)) => {
                Ok(if self.set_aside.is_present() {
                    RemovalPlan::RemoveAndRestore
                } else {
                    RemovalPlan::Remove
                })
            }
            (_, Some(Ownership::Edited)) => Err(HookRefusal::EditedSoroeHook),
            (HookFile::Absent, _) if self.set_aside.is_present() => {
                Ok(RemovalPlan::RestoreSetAside)
            }
            (HookFile::Absent, _) => Ok(RemovalPlan::NothingInstalled),
            (HookFile::File(_), _) if self.interrupted() => Ok(RemovalPlan::ForgetSecondName),
            _ => Ok(RemovalPlan::NotSoroes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EARLIER: &str = "#!/bin/sh\nsoroe_managed_hook=prepare-commit-msg\nexit 0\n";
    const VERSIONS: &[&str] = &[EARLIER, HOOK_SCRIPT];

    fn slots(hook: HookFile, set_aside: HookFile) -> HookSlots {
        HookSlots {
            hook,
            set_aside,
            one_file_under_both_names: false,
        }
    }

    fn linked(hook: HookFile, set_aside: HookFile) -> HookSlots {
        HookSlots {
            one_file_under_both_names: true,
            ..slots(hook, set_aside)
        }
    }

    fn foreign() -> HookFile {
        HookFile::File(b"#!/bin/sh\nexit 1\n".to_vec())
    }

    fn ours() -> HookFile {
        HookFile::File(HOOK_SCRIPT.as_bytes().to_vec())
    }

    fn earlier() -> HookFile {
        HookFile::File(EARLIER.as_bytes().to_vec())
    }

    fn edited() -> HookFile {
        HookFile::File(format!("{HOOK_SCRIPT}echo mine\n").into_bytes())
    }

    #[test]
    fn the_script_carries_no_comment_and_only_its_exact_bytes_are_soroes() {
        let mut lines = HOOK_SCRIPT.lines();
        assert_eq!(lines.next(), Some("#!/bin/sh"));
        assert!(lines.all(|line| !line.trim_start().starts_with('#')));
        assert!(HOOK_SCRIPT.contains(MARKER));
        assert_eq!(HOOK_SCRIPTS.last(), Some(&HOOK_SCRIPT));
        assert_eq!(ownership(HOOK_SCRIPT.as_bytes()), Ownership::Current);
        assert_eq!(
            ownership(format!("{HOOK_SCRIPT}echo mine\n").as_bytes()),
            Ownership::Edited
        );
        assert_eq!(
            ownership(HOOK_SCRIPT.replace('\n', "\r\n").as_bytes()),
            Ownership::Edited
        );
        assert_eq!(
            ownership(b"#!/bin/sh\necho soroe_managed_hook=prepare-commit-msg\n"),
            Ownership::Foreign
        );
        assert_eq!(
            ownership_among(EARLIER.as_bytes(), VERSIONS),
            Ownership::Earlier
        );
        assert_eq!(ownership(EARLIER.as_bytes()), Ownership::Edited);
        assert!(HOOK_SCRIPT.contains(SET_ASIDE_HOOK));
        assert!(HOOK_SCRIPT.ends_with("exit 0\n"));
    }

    #[test]
    fn the_plan_keeps_what_is_there() {
        use HookFile::{Absent, NotAFile};
        for (slots, plan) in [
            (slots(Absent, Absent), Ok(HookPlan::Create)),
            (slots(ours(), Absent), Ok(HookPlan::Unchanged)),
            (slots(ours(), foreign()), Ok(HookPlan::Unchanged)),
            (
                slots(earlier(), Absent),
                Ok(HookPlan::ReplaceEarlierVersion),
            ),
            (
                slots(earlier(), foreign()),
                Ok(HookPlan::ReplaceEarlierVersion),
            ),
            (slots(foreign(), Absent), Ok(HookPlan::SetAsideThenCreate)),
            (
                slots(foreign(), foreign()),
                Err(HookRefusal::SetAsideNameTaken),
            ),
            (
                slots(foreign(), NotAFile),
                Err(HookRefusal::SetAsideNameTaken),
            ),
            (slots(NotAFile, Absent), Err(HookRefusal::HookIsNotAFile)),
            (slots(edited(), Absent), Err(HookRefusal::EditedSoroeHook)),
            (
                slots(edited(), foreign()),
                Err(HookRefusal::EditedSoroeHook),
            ),
        ] {
            assert_eq!(slots.plan_among(VERSIONS), plan, "{slots:?}");
        }
    }

    #[test]
    fn an_install_that_stopped_half_way_is_finished_by_the_next_one() {
        use HookFile::{Absent, NotAFile};
        assert_eq!(
            slots(Absent, foreign()).plan(),
            Ok(HookPlan::FinishInterrupted)
        );
        assert_eq!(
            slots(Absent, NotAFile).plan(),
            Ok(HookPlan::FinishInterrupted)
        );
        assert_eq!(
            linked(foreign(), foreign()).plan(),
            Ok(HookPlan::FinishInterrupted)
        );
        assert_eq!(linked(ours(), foreign()).plan(), Ok(HookPlan::Unchanged));
    }

    #[test]
    fn removal_puts_back_what_was_set_aside_and_never_touches_another_hook() {
        use HookFile::{Absent, NotAFile};
        for (slots, removal) in [
            (slots(Absent, Absent), Ok(RemovalPlan::NothingInstalled)),
            (slots(foreign(), Absent), Ok(RemovalPlan::NotSoroes)),
            (slots(foreign(), foreign()), Ok(RemovalPlan::NotSoroes)),
            (slots(NotAFile, foreign()), Ok(RemovalPlan::NotSoroes)),
            (slots(ours(), Absent), Ok(RemovalPlan::Remove)),
            (
                slots(earlier(), foreign()),
                Ok(RemovalPlan::RemoveAndRestore),
            ),
            (slots(ours(), foreign()), Ok(RemovalPlan::RemoveAndRestore)),
            (slots(Absent, foreign()), Ok(RemovalPlan::RestoreSetAside)),
            (
                linked(foreign(), foreign()),
                Ok(RemovalPlan::ForgetSecondName),
            ),
            (slots(edited(), Absent), Err(HookRefusal::EditedSoroeHook)),
            (
                slots(edited(), foreign()),
                Err(HookRefusal::EditedSoroeHook),
            ),
        ] {
            assert_eq!(slots.removal_among(VERSIONS), removal, "{slots:?}");
        }
    }
}
