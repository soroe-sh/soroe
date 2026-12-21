pub const COMMIT_MESSAGE_HOOK: &str = "prepare-commit-msg";
pub const SET_ASIDE_HOOK: &str = "prepare-commit-msg.before-soroe";
const MARKER: &str = "soroe_managed_hook=prepare-commit-msg";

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookFile {
    Absent,
    File(Vec<u8>),
    NotAFile,
}

impl HookFile {
    pub fn is_present(&self) -> bool {
        !matches!(self, Self::Absent)
    }

    pub fn is_soroes(&self) -> bool {
        match self {
            Self::File(bytes) => is_soroe_hook(bytes),
            Self::Absent | Self::NotAFile => false,
        }
    }
}

pub fn is_soroe_hook(bytes: &[u8]) -> bool {
    bytes
        .split(|byte| *byte == b'\n')
        .any(|line| line.strip_suffix(b"\r").unwrap_or(line) == MARKER.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookSlots {
    pub hook: HookFile,
    pub set_aside: HookFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookPlan {
    Unchanged,
    Create,
    ReplaceEarlierVersion,
    SetAsideThenCreate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookRefusal {
    SetAsideNameTaken,
    HookIsNotAFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovalPlan {
    NothingInstalled,
    NotSoroes,
    Remove,
    RemoveAndRestore,
}

impl HookSlots {
    pub fn plan(&self) -> Result<HookPlan, HookRefusal> {
        match &self.hook {
            HookFile::File(bytes) if is_soroe_hook(bytes) => {
                if bytes.as_slice() == HOOK_SCRIPT.as_bytes() {
                    Ok(HookPlan::Unchanged)
                } else {
                    Ok(HookPlan::ReplaceEarlierVersion)
                }
            }
            HookFile::NotAFile => Err(HookRefusal::HookIsNotAFile),
            _ if self.set_aside.is_present() => Err(HookRefusal::SetAsideNameTaken),
            HookFile::Absent => Ok(HookPlan::Create),
            HookFile::File(_) => Ok(HookPlan::SetAsideThenCreate),
        }
    }

    pub fn removal(&self) -> RemovalPlan {
        match (&self.hook, &self.set_aside) {
            (HookFile::Absent, _) => RemovalPlan::NothingInstalled,
            (hook, _) if !hook.is_soroes() => RemovalPlan::NotSoroes,
            (_, HookFile::Absent) => RemovalPlan::Remove,
            _ => RemovalPlan::RemoveAndRestore,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots(hook: HookFile, set_aside: HookFile) -> HookSlots {
        HookSlots { hook, set_aside }
    }

    fn foreign() -> HookFile {
        HookFile::File(b"#!/bin/sh\nexit 1\n".to_vec())
    }

    fn ours() -> HookFile {
        HookFile::File(HOOK_SCRIPT.as_bytes().to_vec())
    }

    fn earlier() -> HookFile {
        HookFile::File(b"#!/bin/sh\nsoroe_managed_hook=prepare-commit-msg\nexit 0\n".to_vec())
    }

    #[test]
    fn the_script_carries_no_comment_and_is_recognised_by_its_marker() {
        let mut lines = HOOK_SCRIPT.lines();
        assert_eq!(lines.next(), Some("#!/bin/sh"));
        assert!(lines.all(|line| !line.trim_start().starts_with('#')));
        assert!(is_soroe_hook(HOOK_SCRIPT.as_bytes()));
        assert!(!is_soroe_hook(
            b"#!/bin/sh\necho soroe_managed_hook=prepare-commit-msg\n"
        ));
        assert!(is_soroe_hook(
            b"#!/bin/sh\r\nsoroe_managed_hook=prepare-commit-msg\r\n"
        ));
        assert!(HOOK_SCRIPT.contains(SET_ASIDE_HOOK));
        assert!(HOOK_SCRIPT.ends_with("exit 0\n"));
    }

    #[test]
    fn the_plan_keeps_what_is_there() {
        use HookFile::{Absent, NotAFile};
        for (hook, set_aside, plan) in [
            (Absent, Absent, Ok(HookPlan::Create)),
            (ours(), Absent, Ok(HookPlan::Unchanged)),
            (ours(), foreign(), Ok(HookPlan::Unchanged)),
            (earlier(), Absent, Ok(HookPlan::ReplaceEarlierVersion)),
            (earlier(), foreign(), Ok(HookPlan::ReplaceEarlierVersion)),
            (foreign(), Absent, Ok(HookPlan::SetAsideThenCreate)),
            (foreign(), foreign(), Err(HookRefusal::SetAsideNameTaken)),
            (foreign(), NotAFile, Err(HookRefusal::SetAsideNameTaken)),
            (Absent, foreign(), Err(HookRefusal::SetAsideNameTaken)),
            (NotAFile, Absent, Err(HookRefusal::HookIsNotAFile)),
        ] {
            assert_eq!(
                slots(hook.clone(), set_aside.clone()).plan(),
                plan,
                "{hook:?} {set_aside:?}"
            );
        }
    }

    #[test]
    fn removal_puts_back_what_was_set_aside_and_never_touches_another_hook() {
        use HookFile::Absent;
        assert_eq!(
            slots(Absent, Absent).removal(),
            RemovalPlan::NothingInstalled
        );
        assert_eq!(slots(foreign(), Absent).removal(), RemovalPlan::NotSoroes);
        assert_eq!(slots(ours(), Absent).removal(), RemovalPlan::Remove);
        assert_eq!(
            slots(earlier(), foreign()).removal(),
            RemovalPlan::RemoveAndRestore
        );
    }
}
