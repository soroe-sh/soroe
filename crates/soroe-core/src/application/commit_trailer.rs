use std::fmt;

use crate::domain::{
    GitAnswer, MessageSource, NotASessionReference, SessionReference, SessionTrailer,
    TrailerDecision, holds_text, trailer_for,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitUnavailable(pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageUnavailable(pub String);

pub trait CommitMessage {
    fn read(&self) -> Result<String, MessageUnavailable>;
    fn replace(&self, text: &str) -> Result<(), MessageUnavailable>;
}

pub trait Trailers {
    fn with_trailer(
        &self,
        message: &str,
        trailer: &SessionTrailer,
    ) -> Result<String, GitUnavailable>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marked {
    Added(SessionTrailer),
    AlreadyThere(SessionTrailer),
    NoSession,
    NotASession(NotASessionReference),
    WrittenAfterTheHook(MessageSource),
    EmptyMessage,
    MoreThanTheTrailer(SessionTrailer),
    Failed(String),
}

pub fn mark_commit_message(
    message: &impl CommitMessage,
    git: &impl Trailers,
    session: Option<&str>,
    source: &MessageSource,
) -> Marked {
    let trailer = match trailer_for(session, source) {
        TrailerDecision::Add(trailer) => trailer,
        TrailerDecision::NoSession => return Marked::NoSession,
        TrailerDecision::NotASession(refusal) => return Marked::NotASession(refusal),
        TrailerDecision::WrittenAfterTheHook(source) => {
            return Marked::WrittenAfterTheHook(source);
        }
    };
    let text = match message.read() {
        Ok(text) => text,
        Err(MessageUnavailable(error)) => {
            return Marked::Failed(format!("cannot read the commit message: {error}"));
        }
    };
    if !holds_text(&text) {
        return Marked::EmptyMessage;
    }
    let ended = if text.ends_with('\n') {
        text.clone()
    } else {
        format!("{text}\n")
    };
    let marked = match git.with_trailer(&ended, &trailer) {
        Ok(marked) => marked,
        Err(GitUnavailable(error)) => return Marked::Failed(error),
    };
    match trailer.what_git_did(&ended, &marked) {
        GitAnswer::OnlyTheTrailerAdded => {}
        GitAnswer::AlreadyThere => return Marked::AlreadyThere(trailer),
        GitAnswer::MoreThanTheTrailer => return Marked::MoreThanTheTrailer(trailer),
        GitAnswer::NothingAdded => {
            return Marked::Failed(format!(
                "git did not write the line `{trailer}`, so the message was left as it was"
            ));
        }
    }
    match message.replace(&marked) {
        Ok(()) => Marked::Added(trailer),
        Err(MessageUnavailable(error)) => {
            Marked::Failed(format!("cannot write the commit message: {error}"))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvironmentUnavailable {
    NotOffered,
    Failed(String),
}

pub trait SessionEnvironment {
    fn read(&self) -> Result<String, EnvironmentUnavailable>;
    fn append(&self, text: &str) -> Result<(), EnvironmentUnavailable>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exported {
    Appended,
    AlreadyLast,
    NotOffered,
}

pub fn export_session(
    environment: &impl SessionEnvironment,
    reference: &SessionReference,
) -> Result<Exported, String> {
    let existing = match environment.read() {
        Ok(existing) => existing,
        Err(EnvironmentUnavailable::NotOffered) => return Ok(Exported::NotOffered),
        Err(EnvironmentUnavailable::Failed(error)) => return Err(error),
    };
    let Some(text) = reference.export_after(&existing) else {
        return Ok(Exported::AlreadyLast);
    };
    match environment.append(&text) {
        Ok(()) => Ok(Exported::Appended),
        Err(EnvironmentUnavailable::NotOffered) => Ok(Exported::NotOffered),
        Err(EnvironmentUnavailable::Failed(error)) => Err(error),
    }
}

impl fmt::Display for GitUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    struct Message {
        text: RefCell<Result<String, MessageUnavailable>>,
        writable: bool,
    }

    impl Message {
        fn holding(text: &str) -> Self {
            Self {
                text: RefCell::new(Ok(text.to_string())),
                writable: true,
            }
        }

        fn text(&self) -> String {
            self.text.borrow().clone().unwrap()
        }
    }

    impl CommitMessage for Message {
        fn read(&self) -> Result<String, MessageUnavailable> {
            self.text.borrow().clone()
        }

        fn replace(&self, text: &str) -> Result<(), MessageUnavailable> {
            if !self.writable {
                return Err(MessageUnavailable("read-only".to_string()));
            }
            *self.text.borrow_mut() = Ok(text.to_string());
            Ok(())
        }
    }

    struct Git {
        available: bool,
        adds_more: bool,
        calls: RefCell<Vec<String>>,
    }

    impl Git {
        fn working() -> Self {
            Self {
                available: true,
                adds_more: false,
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl Trailers for Git {
        fn with_trailer(
            &self,
            message: &str,
            trailer: &SessionTrailer,
        ) -> Result<String, GitUnavailable> {
            self.calls
                .borrow_mut()
                .push(format!("with_trailer {message:?}"));
            if !self.available {
                return Err(GitUnavailable("git is not on the PATH".to_string()));
            }
            let line = trailer.to_string();
            if self.adds_more {
                return Ok(format!("{message}\nfoo: injected\n{line}\n"));
            }
            if message.lines().any(|existing| existing == line) {
                return Ok(message.to_string());
            }
            Ok(format!("{message}\n{line}\n"))
        }
    }

    fn mark(message: &Message, git: &Git, session: Option<&str>) -> Marked {
        mark_commit_message(message, git, session, &MessageSource::Message)
    }

    #[test]
    fn a_message_in_a_known_session_gets_the_trailer_once() {
        let message = Message::holding("Fix the parser\n");
        let git = Git::working();
        let trailer = SessionReference::parse("claude-code:s1").unwrap().trailer();
        assert_eq!(
            mark(&message, &git, Some("claude-code:s1")),
            Marked::Added(trailer.clone())
        );
        assert_eq!(
            message.text(),
            "Fix the parser\n\nSoroe-Session: claude-code:s1\n"
        );
        assert_eq!(
            mark(&message, &git, Some("claude-code:s1")),
            Marked::AlreadyThere(trailer)
        );
        assert!(matches!(
            mark(&message, &git, Some("claude-code:s2")),
            Marked::Added(_)
        ));
        assert_eq!(message.text().matches("Soroe-Session").count(), 2);
    }

    #[test]
    fn without_a_session_git_is_not_even_asked() {
        let message = Message::holding("Fix\n");
        let git = Git::working();
        assert_eq!(mark(&message, &git, None), Marked::NoSession);
        assert!(git.calls.borrow().is_empty());
        assert_eq!(message.text(), "Fix\n");
    }

    #[test]
    fn a_hostile_session_changes_nothing() {
        let message = Message::holding("Fix\n");
        let git = Git::working();
        for hostile in [
            "claude-code:abc\nSigned-off-by: Mallory <m@example.com>",
            "claude-code:abc\rX",
            "abc",
            "claude-code:éa",
        ] {
            assert!(matches!(
                mark(&message, &git, Some(hostile)),
                Marked::NotASession(_)
            ));
        }
        let long = format!("claude-code:{}", "a".repeat(10_000));
        assert!(matches!(
            mark(&message, &git, Some(&long)),
            Marked::NotASession(_)
        ));
        assert!(git.calls.borrow().is_empty());
        assert_eq!(message.text(), "Fix\n");
    }

    #[test]
    fn a_message_still_to_be_written_or_empty_is_left_alone() {
        let git = Git::working();
        let empty = Message::holding("\n# Please enter the commit message\n");
        for source in [MessageSource::Editor, MessageSource::Template] {
            assert_eq!(
                mark_commit_message(&empty, &git, Some("claude-code:s1"), &source),
                Marked::WrittenAfterTheHook(source.clone())
            );
        }
        for blank in ["", "\n", " \t\r\n\n"] {
            let message = Message::holding(blank);
            assert_eq!(
                mark(&message, &git, Some("claude-code:s1")),
                Marked::EmptyMessage
            );
            assert_eq!(message.text(), blank);
        }
        assert_eq!(empty.text(), "\n# Please enter the commit message\n");
        assert!(git.calls.borrow().is_empty());
    }

    #[test]
    fn a_message_of_comment_lines_is_text_since_git_keeps_them_without_an_editor() {
        let message = Message::holding("#42 fix the parser\n");
        let git = Git::working();
        assert!(matches!(
            mark(&message, &git, Some("claude-code:s1")),
            Marked::Added(_)
        ));
        assert_eq!(
            message.text(),
            "#42 fix the parser\n\nSoroe-Session: claude-code:s1\n"
        );
    }

    #[test]
    fn an_answer_of_git_that_changes_more_than_the_trailer_is_not_written() {
        let message = Message::holding("Fix\n");
        let git = Git {
            adds_more: true,
            ..Git::working()
        };
        assert!(matches!(
            mark(&message, &git, Some("claude-code:s1")),
            Marked::MoreThanTheTrailer(_)
        ));
        assert_eq!(message.text(), "Fix\n");
    }

    #[test]
    fn a_message_without_a_final_line_break_is_given_one_before_git_reads_it() {
        let message = Message::holding("Subject");
        let git = Git::working();
        assert!(matches!(
            mark(&message, &git, Some("claude-code:s1")),
            Marked::Added(_)
        ));
        assert_eq!(
            git.calls.borrow().last().unwrap(),
            "with_trailer \"Subject\\n\""
        );
    }

    #[test]
    fn every_failure_is_reported_and_leaves_the_message() {
        let git = Git {
            available: false,
            adds_more: false,
            calls: RefCell::new(Vec::new()),
        };
        let message = Message::holding("Fix\n");
        assert_eq!(
            mark(&message, &git, Some("claude-code:s1")),
            Marked::Failed("git is not on the PATH".to_string())
        );
        let unreadable = Message {
            text: RefCell::new(Err(MessageUnavailable("gone".to_string()))),
            writable: true,
        };
        assert_eq!(
            mark(&unreadable, &Git::working(), Some("claude-code:s1")),
            Marked::Failed("cannot read the commit message: gone".to_string())
        );
        let read_only = Message {
            text: RefCell::new(Ok("Fix\n".to_string())),
            writable: false,
        };
        assert_eq!(
            mark(&read_only, &Git::working(), Some("claude-code:s1")),
            Marked::Failed("cannot write the commit message: read-only".to_string())
        );
    }

    struct Environment {
        offered: bool,
        text: RefCell<String>,
    }

    impl SessionEnvironment for Environment {
        fn read(&self) -> Result<String, EnvironmentUnavailable> {
            if !self.offered {
                return Err(EnvironmentUnavailable::NotOffered);
            }
            Ok(self.text.borrow().clone())
        }

        fn append(&self, text: &str) -> Result<(), EnvironmentUnavailable> {
            self.text.borrow_mut().push_str(text);
            Ok(())
        }
    }

    #[test]
    fn the_session_is_exported_once_and_again_only_when_another_came_after() {
        let environment = Environment {
            offered: true,
            text: RefCell::new("export NODE_ENV=production".to_string()),
        };
        let first = SessionReference::parse("claude-code:one").unwrap();
        let second = SessionReference::parse("claude-code:two").unwrap();
        assert_eq!(export_session(&environment, &first), Ok(Exported::Appended));
        assert_eq!(
            export_session(&environment, &first),
            Ok(Exported::AlreadyLast)
        );
        assert_eq!(
            export_session(&environment, &second),
            Ok(Exported::Appended)
        );
        assert_eq!(export_session(&environment, &first), Ok(Exported::Appended));
        assert_eq!(
            *environment.text.borrow(),
            "export NODE_ENV=production\nexport SOROE_SESSION=claude-code:one\nexport SOROE_SESSION=claude-code:two\nexport SOROE_SESSION=claude-code:one\n"
        );
        let absent = Environment {
            offered: false,
            text: RefCell::new(String::new()),
        };
        assert_eq!(export_session(&absent, &first), Ok(Exported::NotOffered));
    }
}
