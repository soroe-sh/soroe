use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use super::record::Record;
use super::ticket_text::{body_text, file_stem_of, text_of, with_status};
use super::{KnowledgeFiles, MARKDOWN_SUFFIX};
use crate::application::{TicketWriter, WriteFailure};
use crate::domain::{NewTicket, StatusEdit, Ticket, TicketId};
use crate::infrastructure::replace_whole_file;

impl TicketWriter for KnowledgeFiles {
    fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
        let stem = file_stem_of(ticket).map_err(WriteFailure::NotStorable)?;
        let text = text_of(ticket).map_err(WriteFailure::NotStorable)?;
        let path = tickets_directory().join(format!("{stem}{MARKDOWN_SUFFIX}"));
        self.write_new(&path, &text)
            .map_err(|error| cannot_write(&path, &error))?;
        Ok(path)
    }

    fn change_status(&self, ticket: &TicketId, edit: &StatusEdit) -> Result<PathBuf, WriteFailure> {
        if let Some(reason) = &edit.reason_to_add {
            body_text("the reason", reason).map_err(WriteFailure::NotStorable)?;
        }
        let path = self
            .file_of(ticket)
            .map_err(|error| cannot_write(&tickets_directory(), &error))?;
        let absolute = self.root.join(&path);
        let text = fs::read_to_string(&absolute).map_err(|error| cannot_write(&path, &error))?;
        let changed = with_status(&text, edit).map_err(|problem| {
            WriteFailure::Unavailable(format!("cannot change {}: {problem}", path.display()))
        })?;
        if changed != text {
            replace_whole_file(&absolute, &changed).map_err(|error| cannot_write(&path, &error))?;
        }
        Ok(path)
    }
}

impl KnowledgeFiles {
    fn write_new(&self, path: &Path, text: &str) -> io::Result<()> {
        let absolute = self.root.join(path);
        if let Some(directory) = absolute.parent() {
            fs::create_dir_all(directory)?;
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&absolute)?;
        file.write_all(text.as_bytes()).inspect_err(|_| {
            let _ = fs::remove_file(&absolute);
        })
    }

    fn file_of(&self, ticket: &TicketId) -> io::Result<PathBuf> {
        let prefix = format!("{ticket}-");
        let directory = tickets_directory();
        let mut matching = Vec::new();
        for entry in fs::read_dir(self.root.join(&directory))? {
            let file_name = entry?.file_name();
            let is_the_ticket = file_name
                .to_str()
                .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(MARKDOWN_SUFFIX));
            if is_the_ticket {
                matching.push(directory.join(file_name));
            }
        }
        match matching.as_slice() {
            [path] => Ok(path.clone()),
            [] => Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("no file holds {ticket}"),
            )),
            _ => Err(io::Error::other(format!("several files hold {ticket}"))),
        }
    }
}

fn tickets_directory() -> PathBuf {
    PathBuf::from(<Ticket as Record>::DIRECTORY)
}

fn cannot_write(path: &Path, error: &io::Error) -> WriteFailure {
    WriteFailure::Unavailable(format!("cannot write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{KnowledgeSource, check};
    use crate::domain::{AtLeastOne, Day, ScopeId, TextLine, TicketStatus};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("soroe-writing-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for (path, text) in [
                (
                    "docs/scopes/cross-cutting.md",
                    "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n",
                ),
                ("docs/decisions/.keep", ""),
                ("docs/gates/.keep", ""),
            ] {
                let absolute = root.join(path);
                fs::create_dir_all(absolute.parent().unwrap()).unwrap();
                if !text.is_empty() {
                    fs::write(absolute, text).unwrap();
                }
            }
            Self(root)
        }

        fn files(&self) -> KnowledgeFiles {
            KnowledgeFiles::at(&self.0)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn new_ticket(number: u32, title: &str) -> NewTicket {
        let line = |text: &str| TextLine::parse(text).unwrap();
        NewTicket {
            ticket: Ticket {
                id: TicketId::numbered(number).unwrap(),
                title: title.to_string(),
                status: TicketStatus::Todo,
                scope: ScopeId::parse("cross-cutting").unwrap(),
                date: Day::parse("2026-12-21").unwrap(),
                decisions: Vec::new(),
                after: Vec::new(),
                abandoned_for: Vec::new(),
            },
            goal: line("A goal."),
            done_when: AtLeastOne::from_vec(vec![line("A condition.")]).unwrap(),
        }
    }

    #[test]
    fn a_created_ticket_is_read_back_by_the_check() {
        let scratch = Scratch::new("create");
        let files = scratch.files();

        let path = files.create(&new_ticket(1, "Write tickets")).unwrap();

        assert_eq!(path, PathBuf::from("docs/tickets/T-0001-write-tickets.md"));
        let report = check(&files).unwrap();
        assert!(report.is_clean(), "{:#?}", report.findings);
        let ticket = report.knowledge.ticket(&TicketId::numbered(1).unwrap());
        assert_eq!(
            ticket.map(|ticket| ticket.title.as_str()),
            Some("Write tickets")
        );
    }

    #[test]
    fn an_existing_file_is_never_overwritten() {
        let scratch = Scratch::new("exists");
        let files = scratch.files();
        files.create(&new_ticket(1, "Write tickets")).unwrap();

        let again = files.create(&new_ticket(1, "Write tickets"));

        assert!(matches!(again, Err(WriteFailure::Unavailable(_))));
    }

    #[test]
    fn a_changed_status_is_read_back_by_the_check() {
        let scratch = Scratch::new("status");
        let files = scratch.files();
        files.create(&new_ticket(1, "Write tickets")).unwrap();
        let abandon = StatusEdit {
            status: TicketStatus::Abandoned,
            reason_to_add: TextLine::parse("Superseded."),
        };

        files
            .change_status(&TicketId::numbered(1).unwrap(), &abandon)
            .unwrap();

        let reading = files.read().unwrap();
        assert!(reading.findings.is_empty(), "{:#?}", reading.findings);
        let ticket = reading.knowledge.ticket(&TicketId::numbered(1).unwrap());
        assert_eq!(
            ticket.map(|ticket| ticket.status),
            Some(TicketStatus::Abandoned)
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_status_change_replaces_the_file_whole_and_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new("whole");
        let files = scratch.files();
        let path = scratch
            .0
            .join(files.create(&new_ticket(1, "Write tickets")).unwrap());
        let opened_before = fs::File::open(&path).unwrap();
        let before = fs::read_to_string(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let done = StatusEdit {
            status: TicketStatus::Done,
            reason_to_add: None,
        };

        files
            .change_status(&TicketId::numbered(1).unwrap(), &done)
            .unwrap();

        assert_eq!(
            std::io::read_to_string(opened_before).unwrap(),
            before,
            "the old file was written over in place"
        );
        assert_ne!(fs::read_to_string(&path).unwrap(), before);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_ticket_with_no_file_cannot_change() {
        let scratch = Scratch::new("missing");
        let files = scratch.files();
        files.create(&new_ticket(1, "Write tickets")).unwrap();
        let done = StatusEdit {
            status: TicketStatus::Done,
            reason_to_add: None,
        };

        let changed = files.change_status(&TicketId::numbered(2).unwrap(), &done);

        assert!(matches!(changed, Err(WriteFailure::Unavailable(_))));
    }

    #[test]
    fn a_reason_that_would_read_as_a_heading_is_not_storable_and_not_written() {
        let scratch = Scratch::new("heading-reason");
        let files = scratch.files();
        let path = files.create(&new_ticket(1, "Write tickets")).unwrap();
        let before = fs::read_to_string(scratch.0.join(&path)).unwrap();
        let abandon = StatusEdit {
            status: TicketStatus::Abandoned,
            reason_to_add: TextLine::parse("## Notes"),
        };

        let changed = files.change_status(&TicketId::numbered(1).unwrap(), &abandon);

        assert!(matches!(changed, Err(WriteFailure::NotStorable(_))));
        assert_eq!(fs::read_to_string(scratch.0.join(&path)).unwrap(), before);
    }
}
