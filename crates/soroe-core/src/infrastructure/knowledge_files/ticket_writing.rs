use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use super::record::Record;
use super::ticket_text::{body_text, file_stem_of, text_of, with_status};
use super::{KnowledgeFiles, MARKDOWN_SUFFIX};
use crate::application::{TicketWriter, WriteFailure};
use crate::domain::{NewTicket, StatusEdit, Ticket, TicketId};

const WORKSPACE: &str = ".soroe-writing";

impl TicketWriter for KnowledgeFiles {
    fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
        let stem = file_stem_of(ticket).map_err(WriteFailure::NotStorable)?;
        let text = text_of(ticket).map_err(WriteFailure::NotStorable)?;
        let directory = tickets_directory();
        let path = directory.join(format!("{stem}{MARKDOWN_SUFFIX}"));
        let _held = self
            .hold_the_tickets()
            .map_err(|error| cannot_write(&directory, &error))?;
        let taken = self
            .files_numbered(&ticket.ticket.id)
            .map_err(|error| cannot_write(&directory, &error))?;
        if !taken.is_empty() {
            return Err(WriteFailure::NumberTaken(ticket.ticket.id.clone()));
        }
        self.write_whole(&path, &text)
            .map_err(|error| cannot_write(&path, &error))?;
        Ok(path)
    }

    fn change_status(&self, ticket: &TicketId, edit: &StatusEdit) -> Result<PathBuf, WriteFailure> {
        if let Some(reason) = &edit.reason_to_add {
            body_text("the reason", reason).map_err(WriteFailure::NotStorable)?;
        }
        let directory = tickets_directory();
        let _held = self
            .hold_the_tickets()
            .map_err(|error| cannot_write(&directory, &error))?;
        let path = self
            .file_of(ticket)
            .map_err(|error| cannot_write(&directory, &error))?;
        let text = fs::read_to_string(self.root.join(&path))
            .map_err(|error| cannot_write(&path, &error))?;
        let changed = with_status(&text, edit).map_err(|problem| {
            WriteFailure::Unavailable(format!("cannot change {}: {problem}", path.display()))
        })?;
        if changed != text {
            self.write_whole(&path, &changed)
                .map_err(|error| cannot_write(&path, &error))?;
        }
        Ok(path)
    }
}

impl KnowledgeFiles {
    fn hold_the_tickets(&self) -> io::Result<File> {
        let directory = self.root.join(tickets_directory());
        fs::create_dir_all(&directory)?;
        let lock = lock_for(&directory)?;
        lock.lock()?;
        Ok(lock)
    }

    fn write_whole(&self, path: &Path, text: &str) -> io::Result<()> {
        let workspace = self.root.join(tickets_directory()).join(WORKSPACE);
        match fs::remove_dir_all(&workspace) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        fs::create_dir(&workspace)?;
        let draft = workspace.join(path.file_name().unwrap_or(path.as_os_str()));
        let written =
            fs::write(&draft, text).and_then(|()| fs::rename(&draft, self.root.join(path)));
        let cleared = fs::remove_dir_all(&workspace);
        written.and(cleared)
    }

    fn file_of(&self, ticket: &TicketId) -> io::Result<PathBuf> {
        let matching = self.files_numbered(ticket)?;
        match matching.as_slice() {
            [path] => Ok(path.clone()),
            [] => Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("no file holds {ticket}"),
            )),
            _ => Err(io::Error::other(format!("several files hold {ticket}"))),
        }
    }

    fn files_numbered(&self, ticket: &TicketId) -> io::Result<Vec<PathBuf>> {
        let directory = tickets_directory();
        let mut matching = Vec::new();
        for entry in fs::read_dir(self.root.join(&directory))? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                continue;
            }
            let file_name = entry.file_name();
            let is_numbered = file_name.to_str().is_some_and(|name| {
                name.strip_prefix(ticket.as_str())
                    .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
            });
            if is_numbered {
                matching.push(directory.join(file_name));
            }
        }
        Ok(matching)
    }
}

#[cfg(unix)]
fn lock_for(tickets: &Path) -> io::Result<File> {
    File::open(tickets)
}

#[cfg(not(unix))]
fn lock_for(tickets: &Path) -> io::Result<File> {
    let canonical = fs::canonicalize(tickets)?;
    let name = format!(
        "soroe-tickets-{:016x}.lock",
        fnv1a(canonical.as_os_str().as_encoded_bytes())
    );
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(std::env::temp_dir().join(name))
}

#[cfg(not(unix))]
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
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
    fn a_number_held_by_another_file_is_refused_whatever_its_short_title() {
        let scratch = Scratch::new("taken");
        let files = scratch.files();
        let first = files.create(&new_ticket(1, "Write tickets")).unwrap();
        let before = fs::read_to_string(scratch.0.join(&first)).unwrap();

        for title in ["Write tickets", "Something else entirely", "W"] {
            let again = files.create(&new_ticket(1, title));
            assert_eq!(
                again,
                Err(WriteFailure::NumberTaken(TicketId::numbered(1).unwrap())),
                "{title}"
            );
        }

        assert_eq!(fs::read_to_string(scratch.0.join(&first)).unwrap(), before);
        assert_eq!(
            names_in(&scratch.0.join("docs/tickets")),
            [first_name(&first)]
        );
        assert_eq!(
            files.create(&new_ticket(10, "Write tickets")),
            Ok(PathBuf::from("docs/tickets/T-0010-write-tickets.md"))
        );
    }

    #[test]
    fn a_number_held_by_a_file_soroe_cannot_read_is_refused_too() {
        let scratch = Scratch::new("taken-unreadable");
        let files = scratch.files();
        fs::create_dir_all(scratch.0.join("docs/tickets")).unwrap();
        fs::write(scratch.0.join("docs/tickets/T-0002.md"), "not a ticket").unwrap();

        let refused = files.create(&new_ticket(2, "Write tickets"));

        assert_eq!(
            refused,
            Err(WriteFailure::NumberTaken(TicketId::numbered(2).unwrap()))
        );
        assert!(files.create(&new_ticket(20, "Write tickets")).is_ok());
    }

    #[test]
    fn writing_leaves_nothing_but_the_ticket_files() {
        let scratch = Scratch::new("nothing-else");
        let files = scratch.files();
        fs::create_dir_all(scratch.0.join("docs/tickets").join(WORKSPACE)).unwrap();
        fs::write(
            scratch
                .0
                .join("docs/tickets")
                .join(WORKSPACE)
                .join("T-0009-left.md"),
            "left by a writer that died",
        )
        .unwrap();
        let created = files.create(&new_ticket(1, "Write tickets")).unwrap();
        files
            .change_status(
                &TicketId::numbered(1).unwrap(),
                &StatusEdit {
                    status: TicketStatus::Done,
                    reason_to_add: None,
                },
            )
            .unwrap();

        assert_eq!(
            names_in(&scratch.0.join("docs/tickets")),
            [first_name(&created)]
        );
        assert!(check(&files).unwrap().is_clean());
    }

    fn names_in(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }

    fn first_name(path: &Path) -> String {
        path.file_name().unwrap().to_string_lossy().to_string()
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
