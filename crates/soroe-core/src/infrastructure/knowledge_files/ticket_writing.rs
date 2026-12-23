use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use super::record::Record;
use super::ticket_text::{body_text, file_stem_of, text_of, with_status};
use super::tickets_lock::TicketsLock;
use super::{KnowledgeFiles, MARKDOWN_SUFFIX};
use crate::application::{
    ExclusiveSession, Finding, KnowledgeSource, Reading, SourceUnavailable, TicketStore,
    WriteFailure,
};
use crate::domain::{NewTicket, StatusEdit, Ticket, TicketId};
use crate::infrastructure::replace_whole_file;

pub struct TicketsHeld<'a> {
    files: &'a KnowledgeFiles,
    lock: Option<TicketsLock>,
}

impl TicketStore for KnowledgeFiles {
    type Session<'a> = TicketsHeld<'a>;

    fn exclusive_session(&self) -> Result<TicketsHeld<'_>, WriteFailure> {
        let directory = tickets_directory();
        let set_up = self
            .holds_a_scope_file()
            .map_err(|error| cannot_write(&directory, &error))?;
        if !set_up {
            return Ok(TicketsHeld {
                files: self,
                lock: None,
            });
        }
        let lock = TicketsLock::exclusive(&self.root.join(&directory))
            .map_err(|error| cannot_write(&directory, &error))?;
        Ok(TicketsHeld {
            files: self,
            lock: Some(lock),
        })
    }
}

impl KnowledgeSource for TicketsHeld<'_> {
    fn read(&self) -> Result<Reading, SourceUnavailable> {
        let mut reading = self.files.read_holding(self.lock.as_ref())?;
        if self.lock.is_none() && !reading.findings.iter().any(Finding::is_not_set_up) {
            reading.findings.push(Finding::not_set_up());
        }
        Ok(reading)
    }
}

impl ExclusiveSession for TicketsHeld<'_> {
    fn create(&self, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
        self.held()?;
        let stem = file_stem_of(ticket).map_err(WriteFailure::NotStorable)?;
        let text = text_of(ticket).map_err(WriteFailure::NotStorable)?;
        let path = tickets_directory().join(format!("{stem}{MARKDOWN_SUFFIX}"));
        self.files
            .write_new(&path, &text)
            .map_err(|error| cannot_write(&path, &error))?;
        Ok(path)
    }

    fn change_status(&self, ticket: &TicketId, edit: &StatusEdit) -> Result<PathBuf, WriteFailure> {
        self.held()?;
        if let Some(reason) = &edit.reason_to_add {
            body_text("the reason", reason).map_err(WriteFailure::NotStorable)?;
        }
        let path = self
            .files
            .file_of(ticket)
            .map_err(|error| cannot_write(&tickets_directory(), &error))?;
        let absolute = self.files.root.join(&path);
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

impl TicketsHeld<'_> {
    fn held(&self) -> Result<(), WriteFailure> {
        match self.lock {
            Some(_) => Ok(()),
            None => Err(WriteFailure::Unavailable(Finding::not_set_up().to_string())),
        }
    }
}

impl KnowledgeFiles {
    fn write_new(&self, path: &Path, text: &str) -> io::Result<()> {
        let absolute = self.root.join(path);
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
    use std::time::{Duration, Instant};

    use super::*;
    use crate::application::check;
    use crate::domain::TicketText;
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

        fn tickets(&self) -> PathBuf {
            self.0.join("docs/tickets")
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
                text: TicketText::default(),
            },
            goal: line("A goal."),
            done_when: AtLeastOne::from_vec(vec![line("A condition.")]).unwrap(),
        }
    }

    fn create(files: &KnowledgeFiles, ticket: &NewTicket) -> Result<PathBuf, WriteFailure> {
        files.exclusive_session()?.create(ticket)
    }

    fn change(
        files: &KnowledgeFiles,
        number: u32,
        edit: &StatusEdit,
    ) -> Result<PathBuf, WriteFailure> {
        files
            .exclusive_session()?
            .change_status(&TicketId::numbered(number).unwrap(), edit)
    }

    fn done() -> StatusEdit {
        StatusEdit {
            status: TicketStatus::Done,
            reason_to_add: None,
        }
    }

    fn names_in(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_created_ticket_is_read_back_by_the_check() {
        let scratch = Scratch::new("create");
        let files = scratch.files();

        let path = create(&files, &new_ticket(1, "Write tickets")).unwrap();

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
    fn a_repository_with_no_scope_reads_as_not_set_up_and_gets_no_tickets_folder() {
        let scratch = Scratch::new("not-set-up");
        fs::remove_dir_all(scratch.0.join("docs/scopes")).unwrap();
        let files = scratch.files();
        let session = files.exclusive_session().unwrap();
        let reading = session.read().unwrap();
        assert_eq!(reading.findings, [Finding::not_set_up()]);
        assert_eq!(
            session.create(&new_ticket(1, "Write tickets")),
            Err(WriteFailure::Unavailable(Finding::not_set_up().to_string()))
        );
        assert!(!scratch.tickets().exists());
        fs::remove_dir_all(scratch.0.join("docs")).unwrap();
        assert_eq!(
            files.exclusive_session().unwrap().read().unwrap().findings,
            [Finding::not_set_up()]
        );
        assert!(!scratch.0.join("docs").exists());
    }

    #[test]
    fn an_existing_file_is_never_overwritten() {
        let scratch = Scratch::new("exists");
        let files = scratch.files();
        fs::create_dir_all(scratch.tickets()).unwrap();
        let by_hand = scratch.tickets().join("T-0001-write-tickets.md");
        fs::write(&by_hand, "written by a person").unwrap();

        let again = create(&files, &new_ticket(1, "Write tickets"));

        assert!(matches!(again, Err(WriteFailure::Unavailable(_))));
        assert_eq!(fs::read_to_string(&by_hand).unwrap(), "written by a person");
    }

    #[test]
    fn a_missing_tickets_directory_reads_as_no_ticket_and_the_first_ticket_creates_it() {
        let scratch = Scratch::new("no-tickets");
        let files = scratch.files();

        let reading = files.read().unwrap();

        assert!(reading.findings.is_empty(), "{:#?}", reading.findings);
        assert_eq!(reading.knowledge.tickets().count(), 0);
        assert!(!scratch.tickets().exists());

        let path = create(&files, &new_ticket(1, "Write tickets")).unwrap();

        assert_eq!(names_in(&scratch.tickets()), ["T-0001-write-tickets.md"]);
        assert!(scratch.0.join(path).is_file());
        assert!(check(&files).unwrap().is_clean());
    }

    #[test]
    fn a_session_reads_without_taking_the_lock_again() {
        let scratch = Scratch::new("session-reads");
        let files = scratch.files();
        create(&files, &new_ticket(1, "Write tickets")).unwrap();
        let session = files.exclusive_session().unwrap();

        let started = Instant::now();
        let reading = session.read().unwrap();

        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(reading.knowledge.tickets().count(), 1);
        let outside = files.read();
        assert!(
            outside
                .as_ref()
                .is_err_and(|error| error.0.contains("another soroe process")),
            "{outside:?}"
        );
        drop(session);
        assert!(files.read().is_ok());
    }

    #[test]
    fn writing_leaves_nothing_but_the_ticket_files() {
        let scratch = Scratch::new("nothing-else");
        let files = scratch.files();
        let created = create(&files, &new_ticket(1, "Write tickets")).unwrap();
        change(&files, 1, &done()).unwrap();

        assert_eq!(
            names_in(&scratch.tickets()),
            [created.file_name().unwrap().to_string_lossy().to_string()]
        );
        assert!(check(&files).unwrap().is_clean());
    }

    #[test]
    fn a_changed_status_is_read_back_by_the_check() {
        let scratch = Scratch::new("status");
        let files = scratch.files();
        create(&files, &new_ticket(1, "Write tickets")).unwrap();
        let abandon = StatusEdit {
            status: TicketStatus::Abandoned,
            reason_to_add: TextLine::parse("Superseded."),
        };

        change(&files, 1, &abandon).unwrap();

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
    fn a_status_change_keeps_the_permissions_of_the_file() {
        use std::os::unix::fs::PermissionsExt as _;

        let scratch = Scratch::new("permissions");
        let files = scratch.files();
        let path = scratch
            .0
            .join(create(&files, &new_ticket(1, "Write tickets")).unwrap());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

        change(&files, 1, &done()).unwrap();

        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("status: done\n")
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o7777,
            0o640
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_status_change_writes_through_a_symbolic_link() {
        let scratch = Scratch::new("symlink");
        let files = scratch.files();
        let path = scratch
            .0
            .join(create(&files, &new_ticket(1, "Write tickets")).unwrap());
        let target = scratch.0.join("T-0001-kept-elsewhere.md");
        fs::rename(&path, &target).unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();

        change(&files, 1, &done()).unwrap();

        assert!(
            fs::symlink_metadata(&path)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(
            fs::read_to_string(&target)
                .unwrap()
                .contains("status: done\n")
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
            .join(create(&files, &new_ticket(1, "Write tickets")).unwrap());
        let opened_before = fs::File::open(&path).unwrap();
        let before = fs::read_to_string(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

        change(&files, 1, &done()).unwrap();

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
        create(&files, &new_ticket(1, "Write tickets")).unwrap();

        let changed = change(&files, 2, &done());

        assert!(matches!(changed, Err(WriteFailure::Unavailable(_))));
    }

    #[test]
    fn a_reason_that_would_read_as_a_heading_is_not_storable_and_not_written() {
        let scratch = Scratch::new("heading-reason");
        let files = scratch.files();
        let path = create(&files, &new_ticket(1, "Write tickets")).unwrap();
        let before = fs::read_to_string(scratch.0.join(&path)).unwrap();
        let abandon = StatusEdit {
            status: TicketStatus::Abandoned,
            reason_to_add: TextLine::parse("## Notes"),
        };

        let changed = change(&files, 1, &abandon);

        assert!(matches!(changed, Err(WriteFailure::NotStorable(_))));
        assert_eq!(fs::read_to_string(scratch.0.join(&path)).unwrap(), before);
    }
}
