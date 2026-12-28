mod fields;
mod history;
mod record;
mod ticket_text;
mod ticket_writing;
mod tickets_lock;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::frontmatter::{self, Document};
use crate::application::{Finding, KnowledgeSource, Location, Reading, SourceUnavailable};
use crate::domain::{AlreadyKnown, Decision, Gate, KNOWLEDGE_FOLDERS, Scope, Ticket};

use fields::Fields;
pub use history::GitHistory;
use record::Record;
use tickets_lock::TicketsLock;

const MARKDOWN_SUFFIX: &str = ".md";
const NOT_A_FOLDER: &str = "this is not a folder, or something on its way is not one, so soroe cannot read the knowledge it should hold: put a folder here, or remove what is in the way, as an absent folder reads as an empty one";
const HIDDEN_PREFIX: &str = ".";
const FIRST_LINE: usize = 1;

pub struct KnowledgeFiles {
    root: PathBuf,
}

impl KnowledgeFiles {
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn load<R: Record>(&self, reading: &mut Reading) -> io::Result<()> {
        let directory = Path::new(R::DIRECTORY);
        let Some(file_names) = self.file_names_in(directory)? else {
            return Ok(());
        };
        for file_name in file_names {
            self.load_file::<R>(&directory.join(file_name), reading)?;
        }
        Ok(())
    }

    fn file_names_in(&self, directory: &Path) -> io::Result<Option<Vec<std::ffi::OsString>>> {
        let absolute = self.root.join(directory);
        if !absolute.is_dir() {
            return Ok(None);
        }
        let mut file_names = Vec::new();
        for entry in fs::read_dir(&absolute)? {
            let entry = entry?;
            let file_name = entry.file_name();
            let is_hidden = file_name.to_string_lossy().starts_with(HIDDEN_PREFIX);
            if !is_hidden && !entry.file_type()?.is_dir() {
                file_names.push(file_name);
            }
        }
        file_names.sort();
        Ok(Some(file_names))
    }

    fn load_file<R: Record>(&self, path: &Path, reading: &mut Reading) -> io::Result<()> {
        let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
            reading.findings.push(finding(
                path,
                FIRST_LINE,
                "the file name is not valid UTF-8",
            ));
            return Ok(());
        };
        let Some(stem) = file_name.strip_suffix(MARKDOWN_SUFFIX) else {
            reading.findings.push(finding(
                path,
                FIRST_LINE,
                "only Markdown knowledge files belong in this directory",
            ));
            return Ok(());
        };
        let record = match self.parse(path)? {
            Ok(document) => read_record::<R>(path, stem, &document, &mut reading.findings),
            Err(parse_problem) => {
                reading.findings.push(parse_problem);
                None
            }
        };
        match record {
            Some((record, location)) => file(record, location, reading),
            None => {
                if let Some(reference) = R::reference_announced_by(stem) {
                    reading.knowledge.note_unreadable(reference);
                }
            }
        }
        Ok(())
    }

    fn parse(&self, path: &Path) -> io::Result<Result<Document, Finding>> {
        let text = match fs::read_to_string(self.root.join(path)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                return Ok(Err(finding(
                    path,
                    FIRST_LINE,
                    "the file is not valid UTF-8",
                )));
            }
            Err(error) => return Err(error),
        };
        Ok(frontmatter::parse(&text).map_err(|error| finding(path, error.line, error.message)))
    }
}

impl KnowledgeSource for KnowledgeFiles {
    fn read(&self) -> Result<Reading, SourceUnavailable> {
        let tickets = self.root.join(<Ticket as Record>::DIRECTORY);
        let shared = TicketsLock::shared(&tickets).map_err(unreadable)?;
        self.read_holding(shared.as_ref())
    }
}

impl KnowledgeFiles {
    fn read_holding(&self, tickets: Option<&TicketsLock>) -> Result<Reading, SourceUnavailable> {
        let mut reading = Reading::default();
        fs::read_dir(&self.root)
            .and_then(|_| self.note_whether_it_is_set_up(&mut reading))
            .and_then(|()| self.note_folders_of_another_kind(&mut reading))
            .and_then(|()| self.load::<Scope>(&mut reading))
            .and_then(|()| self.load::<Decision>(&mut reading))
            .and_then(|()| self.load::<Gate>(&mut reading))
            .and_then(|()| match tickets {
                Some(_) => self.load::<Ticket>(&mut reading),
                None => Ok(()),
            })
            .map_err(unreadable)?;
        Ok(reading)
    }
}

impl KnowledgeFiles {
    fn note_whether_it_is_set_up(&self, reading: &mut Reading) -> io::Result<()> {
        if !self.holds_a_scope_file()? {
            reading.findings.push(Finding::not_set_up());
        }
        Ok(())
    }

    fn note_folders_of_another_kind(&self, reading: &mut Reading) -> io::Result<()> {
        for folder in KNOWLEDGE_FOLDERS {
            if self.is_of_another_kind(Path::new(folder))? {
                reading
                    .findings
                    .push(finding(Path::new(folder), FIRST_LINE, NOT_A_FOLDER));
            }
        }
        Ok(())
    }

    fn is_of_another_kind(&self, folder: &Path) -> io::Result<bool> {
        let absolute = self.root.join(folder);
        match fs::metadata(&absolute) {
            Ok(metadata) => Ok(!metadata.is_dir()),
            Err(error) if error.kind() == io::ErrorKind::NotADirectory => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::symlink_metadata(&absolute) {
                    Ok(_) => Ok(true),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
                    Err(error) => Err(error),
                }
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) fn holds_a_scope_file(&self) -> io::Result<bool> {
        let scopes = Path::new(<Scope as Record>::DIRECTORY);
        Ok(self
            .file_names_in(scopes)?
            .unwrap_or_default()
            .iter()
            .any(|name| {
                name.to_str()
                    .is_some_and(|name| name.ends_with(MARKDOWN_SUFFIX))
            }))
    }
}

fn unreadable(error: io::Error) -> SourceUnavailable {
    SourceUnavailable(format!("cannot read the repository: {error}"))
}

fn finding(path: &Path, line: usize, message: impl Into<String>) -> Finding {
    Finding {
        path: path.to_path_buf(),
        line,
        message: message.into(),
    }
}

fn read_record<R: Record>(
    path: &Path,
    stem: &str,
    document: &Document,
    findings: &mut Vec<Finding>,
) -> Option<(R, Location)> {
    let mut fields = Fields::new(path, document);
    let record = R::read(&mut fields, stem);
    fields.refuse_repeated_headings();
    let location = fields.location();
    let read_without_problem = fields.finish_reading(findings);
    record
        .filter(|_| read_without_problem)
        .map(|record| (record, location))
}

fn file<R: Record>(record: R, location: Location, reading: &mut Reading) {
    let reference = record.reference();
    match record.join(&mut reading.knowledge) {
        Ok(()) => reading.locations.record(reference, location),
        Err(AlreadyKnown(known)) => {
            let first_file = reading
                .locations
                .of(&known)
                .map(|first| first.file().display().to_string())
                .unwrap_or_default();
            reading.findings.push(finding(
                location.file(),
                location.line_of("id"),
                format!("the id `{known}` is already used by {first_file}"),
            ));
        }
    }
}
