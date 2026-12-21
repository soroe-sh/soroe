use std::fmt;

use super::{NotAHarnessId, SessionId};

pub const SESSION_VARIABLE: &str = "SOROE_SESSION";
pub const TRAILER_KEY: &str = "Soroe-Session";
pub const LONGEST_HARNESS_NAME: usize = 32;
const SEPARATOR: char = ':';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotAHarnessName {
    Empty,
    TooLong(usize),
    DoesNotStartWithALetter,
    ForbiddenCharacter(char),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HarnessName(String);

impl HarnessName {
    pub fn parse(text: &str) -> Result<Self, NotAHarnessName> {
        if text.is_empty() {
            return Err(NotAHarnessName::Empty);
        }
        if text.len() > LONGEST_HARNESS_NAME {
            return Err(NotAHarnessName::TooLong(text.len()));
        }
        if !text.starts_with(|c: char| c.is_ascii_lowercase()) {
            return Err(NotAHarnessName::DoesNotStartWithALetter);
        }
        match text
            .chars()
            .find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-'))
        {
            Some(forbidden) => Err(NotAHarnessName::ForbiddenCharacter(forbidden)),
            None => Ok(Self(text.to_string())),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotASessionReference {
    Empty,
    NoHarness,
    Harness(NotAHarnessName),
    Session(NotAHarnessId),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionReference {
    harness: HarnessName,
    session: SessionId,
}

impl SessionReference {
    pub fn new(harness: HarnessName, session: SessionId) -> Self {
        Self { harness, session }
    }

    pub fn parse(text: &str) -> Result<Self, NotASessionReference> {
        if text.is_empty() {
            return Err(NotASessionReference::Empty);
        }
        let (harness, session) = text
            .split_once(SEPARATOR)
            .ok_or(NotASessionReference::NoHarness)?;
        let harness = HarnessName::parse(harness).map_err(NotASessionReference::Harness)?;
        let session = SessionId::parse(session).map_err(NotASessionReference::Session)?;
        Ok(Self { harness, session })
    }

    pub fn harness(&self) -> &HarnessName {
        &self.harness
    }

    pub fn session(&self) -> &SessionId {
        &self.session
    }

    pub fn export_line(&self) -> String {
        format!("export {SESSION_VARIABLE}={self}")
    }

    pub fn export_after(&self, environment: &str) -> Option<String> {
        let prefix = format!("export {SESSION_VARIABLE}=");
        let last = environment
            .lines()
            .map(str::trim)
            .rfind(|line| line.starts_with(&prefix));
        if last == Some(self.export_line().as_str()) {
            return None;
        }
        let separator = if environment.is_empty() || environment.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        Some(format!("{separator}{}\n", self.export_line()))
    }

    pub fn trailer(&self) -> SessionTrailer {
        SessionTrailer(self.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTrailer(SessionReference);

impl SessionTrailer {
    pub fn key(&self) -> &'static str {
        TRAILER_KEY
    }

    pub fn value(&self) -> String {
        self.0.to_string()
    }

    pub fn names(&self) -> &SessionReference {
        &self.0
    }

    pub fn what_git_did(&self, given: &str, answered: &str) -> GitAnswer {
        let line = self.to_string();
        if answered == given {
            return if lines_of(given).any(|written| content_of(written) == line) {
                GitAnswer::AlreadyThere
            } else {
                GitAnswer::NothingAdded
            };
        }
        let lines: Vec<&str> = lines_of(answered).collect();
        let without = |skipped: std::ops::Range<usize>| -> String {
            lines
                .iter()
                .enumerate()
                .filter(|(index, _)| !skipped.contains(index))
                .map(|(_, kept)| *kept)
                .collect()
        };
        let only_the_trailer = lines.iter().enumerate().any(|(index, written)| {
            if content_of(written) != line {
                return false;
            }
            if without(index..index + 1) == given {
                return true;
            }
            index > 0
                && content_of(lines[index - 1]).is_empty()
                && without(index - 1..index + 1) == given
        });
        if only_the_trailer {
            GitAnswer::OnlyTheTrailerAdded
        } else if lines.iter().any(|written| content_of(written) == line) {
            GitAnswer::MoreThanTheTrailer
        } else {
            GitAnswer::NothingAdded
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitAnswer {
    OnlyTheTrailerAdded,
    AlreadyThere,
    NothingAdded,
    MoreThanTheTrailer,
}

fn lines_of(text: &str) -> impl Iterator<Item = &str> {
    text.split_inclusive('\n')
}

fn content_of(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

pub fn holds_text(message: &str) -> bool {
    message
        .chars()
        .any(|c| !matches!(c, ' ' | '\t' | '\n' | '\r'))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageSource {
    Editor,
    Template,
    Message,
    Merge,
    Squash,
    Commit,
    Unknown(String),
}

impl MessageSource {
    pub fn from_hook_argument(argument: Option<&str>) -> Self {
        match argument {
            None | Some("") => Self::Editor,
            Some("template") => Self::Template,
            Some("message") => Self::Message,
            Some("merge") => Self::Merge,
            Some("squash") => Self::Squash,
            Some("commit") => Self::Commit,
            Some(other) => Self::Unknown(other.to_string()),
        }
    }

    pub fn is_written_before_the_hook(&self) -> bool {
        matches!(
            self,
            Self::Message | Self::Merge | Self::Squash | Self::Commit
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrailerDecision {
    Add(SessionTrailer),
    NoSession,
    NotASession(NotASessionReference),
    WrittenAfterTheHook(MessageSource),
}

pub fn trailer_for(session: Option<&str>, source: &MessageSource) -> TrailerDecision {
    let Some(session) = session else {
        return TrailerDecision::NoSession;
    };
    let reference = match SessionReference::parse(session) {
        Ok(reference) => reference,
        Err(refusal) => return TrailerDecision::NotASession(refusal),
    };
    if !source.is_written_before_the_hook() {
        return TrailerDecision::WrittenAfterTheHook(source.clone());
    }
    TrailerDecision::Add(reference.trailer())
}

impl fmt::Display for HarnessName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for SessionReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{SEPARATOR}{}", self.harness, self.session)
    }
}

impl fmt::Display for SessionTrailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{TRAILER_KEY}: {}", self.0)
    }
}

impl fmt::Display for MessageSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Editor => f.write_str("the editor"),
            Self::Template => f.write_str("a template filled in the editor"),
            Self::Message => f.write_str("message"),
            Self::Merge => f.write_str("merge"),
            Self::Squash => f.write_str("squash"),
            Self::Commit => f.write_str("commit"),
            Self::Unknown(other) => write!(f, "an unknown source {other:?}"),
        }
    }
}

impl fmt::Display for NotAHarnessName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the harness name is empty"),
            Self::TooLong(length) => write!(
                f,
                "the harness name is {length} bytes long, and soroe keeps at most {LONGEST_HARNESS_NAME}"
            ),
            Self::DoesNotStartWithALetter => {
                f.write_str("the harness name does not start with a lowercase ASCII letter")
            }
            Self::ForbiddenCharacter(_) => f.write_str(
                "the harness name holds a character other than the lowercase ASCII letters, digits and `-` that soroe keeps",
            ),
        }
    }
}

impl fmt::Display for NotASessionReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "{SESSION_VARIABLE} is empty"),
            Self::NoHarness => write!(
                f,
                "{SESSION_VARIABLE} does not name a harness before `{SEPARATOR}`, as in `claude-code{SEPARATOR}<session id>`"
            ),
            Self::Harness(refusal) => write!(f, "{SESSION_VARIABLE} is refused: {refusal}"),
            Self::Session(NotAHarnessId::ForbiddenCharacter(_, _)) => write!(
                f,
                "{SESSION_VARIABLE} is refused: the session id holds a character other than the ASCII letters, digits, `-` and `_` that soroe keeps"
            ),
            Self::Session(refusal) => write!(f, "{SESSION_VARIABLE} is refused: {refusal}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(text: &str) -> SessionReference {
        SessionReference::parse(text).unwrap()
    }

    #[test]
    fn a_session_reference_names_a_harness_and_a_session() {
        let named = reference("claude-code:abc-123_X");
        assert_eq!(named.harness().as_str(), "claude-code");
        assert_eq!(named.session().as_str(), "abc-123_X");
        assert_eq!(named.to_string(), "claude-code:abc-123_X");
        assert_eq!(
            SessionReference::new(
                HarnessName::parse("codex").unwrap(),
                SessionId::parse("s1").unwrap()
            )
            .to_string(),
            "codex:s1"
        );
    }

    #[test]
    fn a_session_reference_refuses_what_could_carry_other_text() {
        let long_session = format!("claude-code:{}", "a".repeat(129));
        let long_harness = format!("{}:abc", "a".repeat(33));
        for (text, refusal) in [
            ("", NotASessionReference::Empty),
            ("abc", NotASessionReference::NoHarness),
            (
                ":abc",
                NotASessionReference::Harness(NotAHarnessName::Empty),
            ),
            (
                "Claude:abc",
                NotASessionReference::Harness(NotAHarnessName::DoesNotStartWithALetter),
            ),
            (
                "claude code:abc",
                NotASessionReference::Harness(NotAHarnessName::ForbiddenCharacter(' ')),
            ),
            (
                long_harness.as_str(),
                NotASessionReference::Harness(NotAHarnessName::TooLong(33)),
            ),
            (
                "claude-code:",
                NotASessionReference::Session(NotAHarnessId::Empty(
                    crate::domain::HarnessIdKind::Session,
                )),
            ),
            (
                "claude-code:abc\nSigned-off-by: Mallory <m@example.com>",
                NotASessionReference::Session(NotAHarnessId::ForbiddenCharacter(
                    crate::domain::HarnessIdKind::Session,
                    '\n',
                )),
            ),
            (
                "claude-code:abc:def",
                NotASessionReference::Session(NotAHarnessId::ForbiddenCharacter(
                    crate::domain::HarnessIdKind::Session,
                    ':',
                )),
            ),
            (
                "claude-code:séance",
                NotASessionReference::Session(NotAHarnessId::ForbiddenCharacter(
                    crate::domain::HarnessIdKind::Session,
                    'é',
                )),
            ),
            (
                long_session.as_str(),
                NotASessionReference::Session(NotAHarnessId::TooLong(
                    crate::domain::HarnessIdKind::Session,
                    129,
                )),
            ),
        ] {
            assert_eq!(SessionReference::parse(text), Err(refusal), "{text:?}");
        }
    }

    #[test]
    fn a_refusal_never_repeats_the_value() {
        let hostile = "claude-code:abc\nSigned-off-by: Mallory";
        let message = SessionReference::parse(hostile).unwrap_err().to_string();
        assert!(!message.contains("Mallory"), "{message}");
        assert!(message.starts_with("SOROE_SESSION is refused"), "{message}");
        for (hostile, shown) in [
            ("claude-code:abc\nX", "\\n"),
            ("claude-code:s\u{e9}ance", "\u{e9}"),
            ("claude-code:a b", "' '"),
            ("claude code:abc", "' '"),
            ("claud\u{e9}:abc", "\u{e9}"),
            ("claude-code:a:b", "':'"),
        ] {
            let message = SessionReference::parse(hostile).unwrap_err().to_string();
            assert!(!message.contains(shown), "{hostile:?}: {message}");
            assert!(message.contains("a character other than"), "{message}");
        }
    }

    #[test]
    fn a_message_holds_text_unless_it_is_only_what_git_calls_whitespace() {
        for empty in ["", "\n", " \t\r\n\n  "] {
            assert!(!holds_text(empty), "{empty:?}");
        }
        for text in [
            "#42 fix the parser",
            "# only a comment line\n",
            "x",
            "\u{b}",
            "\u{a0}",
        ] {
            assert!(holds_text(text), "{text:?}");
        }
    }

    #[test]
    fn git_may_add_the_trailer_and_nothing_else() {
        let trailer = reference("claude-code:s1").trailer();
        for (given, answered, judged) in [
            (
                "Fix\n",
                "Fix\n\nSoroe-Session: claude-code:s1\n",
                GitAnswer::OnlyTheTrailerAdded,
            ),
            (
                "Fix\n\nCo-Authored-By: A <a@example.com>\n",
                "Fix\n\nCo-Authored-By: A <a@example.com>\nSoroe-Session: claude-code:s1\n",
                GitAnswer::OnlyTheTrailerAdded,
            ),
            (
                "Fix\r\n\r\nbody\r\n",
                "Fix\r\n\r\nbody\r\n\nSoroe-Session: claude-code:s1\n",
                GitAnswer::OnlyTheTrailerAdded,
            ),
            (
                "Fix\n\n# a comment\n",
                "Fix\n\nSoroe-Session: claude-code:s1\n\n# a comment\n",
                GitAnswer::OnlyTheTrailerAdded,
            ),
            (
                "Fix\n\nSoroe-Session: claude-code:s1\n",
                "Fix\n\nSoroe-Session: claude-code:s1\n",
                GitAnswer::AlreadyThere,
            ),
            ("Fix\n", "Fix\n", GitAnswer::NothingAdded),
            (
                "Fix\n",
                "Fix\n\nOther: claude-code:s1\n",
                GitAnswer::NothingAdded,
            ),
            (
                "Fix\n",
                "Fix\n\nfoo: injected\nSoroe-Session: claude-code:s1\n",
                GitAnswer::MoreThanTheTrailer,
            ),
            (
                "Fix\n\nB:c\n",
                "Fix\n\nB: c\nSoroe-Session: claude-code:s1\n",
                GitAnswer::MoreThanTheTrailer,
            ),
            (
                "Fix\n",
                "Fix\n\n\nSoroe-Session: claude-code:s1\n",
                GitAnswer::MoreThanTheTrailer,
            ),
            (
                "Fix\n",
                "Fix\n\nSoroe-Session: claude-code:s1\nSoroe-Session: claude-code:s1\n",
                GitAnswer::MoreThanTheTrailer,
            ),
        ] {
            assert_eq!(
                trailer.what_git_did(given, answered),
                judged,
                "{answered:?}"
            );
        }
    }

    #[test]
    fn the_trailer_is_one_line_with_the_reference() {
        let trailer = reference("claude-code:abc").trailer();
        assert_eq!(trailer.to_string(), "Soroe-Session: claude-code:abc");
        assert_eq!(trailer.key(), "Soroe-Session");
        assert_eq!(trailer.value(), "claude-code:abc");
    }

    #[test]
    fn the_export_line_needs_no_quoting() {
        let line = reference("claude-code:A-b_9").export_line();
        assert_eq!(line, "export SOROE_SESSION=claude-code:A-b_9");
        let value = line.trim_start_matches("export SOROE_SESSION=");
        assert!(
            value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,.-".contains(c))
        );
    }

    #[test]
    fn the_export_is_appended_unless_it_is_already_the_last_one() {
        let first = reference("claude-code:one");
        let second = reference("claude-code:two");
        assert_eq!(
            first.export_after(""),
            Some("export SOROE_SESSION=claude-code:one\n".to_string())
        );
        assert_eq!(
            first.export_after("export NODE_ENV=production"),
            Some("\nexport SOROE_SESSION=claude-code:one\n".to_string())
        );
        let once = "export SOROE_SESSION=claude-code:one\n";
        assert_eq!(first.export_after(once), None);
        assert_eq!(first.export_after(&format!("{once}export DEBUG=1\n")), None);
        let then_two = format!("{once}export SOROE_SESSION=claude-code:two\n");
        assert_eq!(second.export_after(&then_two), None);
        assert_eq!(
            first.export_after(&then_two),
            Some("export SOROE_SESSION=claude-code:one\n".to_string())
        );
    }

    #[test]
    fn only_a_message_written_before_the_hook_takes_the_trailer() {
        for (argument, source) in [
            (None, MessageSource::Editor),
            (Some(""), MessageSource::Editor),
            (Some("template"), MessageSource::Template),
            (Some("message"), MessageSource::Message),
            (Some("merge"), MessageSource::Merge),
            (Some("squash"), MessageSource::Squash),
            (Some("commit"), MessageSource::Commit),
            (Some("later"), MessageSource::Unknown("later".to_string())),
        ] {
            assert_eq!(MessageSource::from_hook_argument(argument), source);
        }
        for written_before in ["message", "merge", "squash", "commit"] {
            let source = MessageSource::from_hook_argument(Some(written_before));
            assert!(source.is_written_before_the_hook(), "{written_before}");
        }
        for written_after in [None, Some("template"), Some("later")] {
            let source = MessageSource::from_hook_argument(written_after);
            assert!(!source.is_written_before_the_hook(), "{written_after:?}");
        }
    }

    #[test]
    fn a_commit_in_a_known_session_takes_one_trailer_naming_it() {
        let message = MessageSource::Message;
        assert_eq!(
            trailer_for(Some("claude-code:abc"), &message),
            TrailerDecision::Add(reference("claude-code:abc").trailer())
        );
        assert_eq!(trailer_for(None, &message), TrailerDecision::NoSession);
        assert!(matches!(
            trailer_for(Some("claude-code:a\nb"), &message),
            TrailerDecision::NotASession(_)
        ));
        assert_eq!(
            trailer_for(Some("claude-code:abc"), &MessageSource::Template),
            TrailerDecision::WrittenAfterTheHook(MessageSource::Template)
        );
    }
}
