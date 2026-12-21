use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use crate::application::{HeldRecord, MemoryUnavailable, SessionMemory};
use crate::domain::{DecisionId, DeliveryRecord, SessionId};

const PATIENCE: Duration = Duration::from_secs(2);
const PAUSE: Duration = Duration::from_millis(5);
const HEADER: &str = "soroe delivered decisions, version 1";
const PROBLEMS_REPORTED: &str = "problems reported";
const SUFFIX: &str = ".delivered";
const SYSTEM_DIRECTORY: &str = "soroe-sessions";

pub struct SessionFiles {
    directory: PathBuf,
    private: bool,
}

impl SessionFiles {
    pub fn at(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            private: false,
        }
    }

    pub fn in_system_directory(runtime_directory: Option<PathBuf>) -> Self {
        let base = runtime_directory
            .filter(|directory| directory.is_absolute())
            .unwrap_or_else(std::env::temp_dir);
        Self {
            directory: base.join(SYSTEM_DIRECTORY),
            private: true,
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    fn prepared_directory(&self) -> io::Result<&Path> {
        if self.private {
            create_private(&self.directory)?;
        } else {
            fs::create_dir_all(&self.directory)?;
        }
        Ok(&self.directory)
    }
}

pub struct HeldFile {
    file: File,
}

impl SessionMemory for SessionFiles {
    type Held<'a> = HeldFile;

    fn hold(&self, session: &SessionId) -> Result<HeldFile, MemoryUnavailable> {
        let unavailable = |error: io::Error| {
            MemoryUnavailable(format!(
                "cannot keep what this session was given in {}: {error}",
                self.directory.display()
            ))
        };
        let directory = self.prepared_directory().map_err(unavailable)?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(directory.join(format!("{}{SUFFIX}", session.as_str())))
            .map_err(unavailable)?;
        locked(&file).map_err(unavailable)?;
        Ok(HeldFile { file })
    }
}

impl HeldRecord for HeldFile {
    fn recall(&mut self) -> DeliveryRecord {
        let mut text = String::new();
        match self
            .file
            .seek(SeekFrom::Start(0))
            .and_then(|_| self.file.read_to_string(&mut text))
        {
            Ok(_) => parse(&text).unwrap_or_default(),
            Err(_) => DeliveryRecord::default(),
        }
    }

    fn keep(&mut self, record: &DeliveryRecord) -> Result<(), MemoryUnavailable> {
        let text = written(record);
        self.file
            .set_len(0)
            .and_then(|()| self.file.seek(SeekFrom::Start(0)))
            .and_then(|_| self.file.write_all(text.as_bytes()))
            .and_then(|()| self.file.flush())
            .map_err(|error| {
                MemoryUnavailable(format!("cannot write what this session was given: {error}"))
            })
    }
}

fn locked(file: &File) -> io::Result<()> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) if Instant::now() >= deadline => {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "another hook of this session has held its record for more than 2 seconds",
                ));
            }
            Err(TryLockError::WouldBlock) => thread::sleep(PAUSE),
        }
    }
}

fn parse(text: &str) -> Option<DeliveryRecord> {
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let mut problems_reported = false;
    let mut given = Vec::new();
    for line in lines {
        if line == PROBLEMS_REPORTED {
            problems_reported = true;
        } else {
            given.push(DecisionId::parse(line)?);
        }
    }
    Some(DeliveryRecord::recalled(given, problems_reported))
}

fn written(record: &DeliveryRecord) -> String {
    let mut text = format!("{HEADER}\n");
    if record.has_reported_problems() {
        text.push_str(PROBLEMS_REPORTED);
        text.push('\n');
    }
    for id in record.given() {
        text.push_str(id.as_str());
        text.push('\n');
    }
    text
}

#[cfg(unix)]
fn create_private(directory: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};

    match fs::DirBuilder::new().mode(0o700).create(directory) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    let metadata = fs::symlink_metadata(directory)?;
    if !metadata.file_type().is_dir() || metadata.mode() & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the directory is not a private directory: soroe uses it only when it is a real directory that only its owner can open",
        ));
    }
    Ok(())
}

#[cfg(not(unix))]
fn create_private(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};

    use super::*;
    use crate::application::{HeldRecord, forget_deliveries};

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("soroe-sessions-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            Self(root)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn session(text: &str) -> SessionId {
        SessionId::parse(text).unwrap()
    }

    fn id(text: &str) -> DecisionId {
        DecisionId::parse(text).unwrap()
    }

    #[test]
    fn a_record_kept_is_recalled_by_the_next_hold() {
        let scratch = Scratch::new("kept");
        let files = SessionFiles::at(&scratch.0);
        let record = DeliveryRecord::recalled([id("D-0002"), id("D-0001")], true);
        files.hold(&session("s1")).unwrap().keep(&record).unwrap();
        assert_eq!(files.hold(&session("s1")).unwrap().recall(), record);
        assert_eq!(
            fs::read_to_string(scratch.0.join("s1.delivered")).unwrap(),
            "soroe delivered decisions, version 1\nproblems reported\nD-0001\nD-0002\n"
        );
        assert_eq!(
            files.hold(&session("s2")).unwrap().recall(),
            DeliveryRecord::default()
        );
    }

    #[test]
    fn a_shorter_record_leaves_nothing_of_the_longer_one() {
        let scratch = Scratch::new("shorter");
        let files = SessionFiles::at(&scratch.0);
        files
            .hold(&session("s1"))
            .unwrap()
            .keep(&DeliveryRecord::recalled(
                [id("D-0001"), id("D-0002")],
                false,
            ))
            .unwrap();
        forget_deliveries(&files, &session("s1")).unwrap();
        assert_eq!(
            files.hold(&session("s1")).unwrap().recall(),
            DeliveryRecord::default()
        );
    }

    #[test]
    fn a_file_that_cannot_be_read_as_a_record_is_an_empty_record() {
        let scratch = Scratch::new("garbled");
        fs::create_dir_all(&scratch.0).unwrap();
        for garbled in [
            "",
            "D-0001\n",
            "soroe delivered decisions, version 1\nD-00\n",
            "soroe delivered decisions, version 2\nD-0001\n",
        ] {
            fs::write(scratch.0.join("s1.delivered"), garbled).unwrap();
            assert_eq!(
                SessionFiles::at(&scratch.0)
                    .hold(&session("s1"))
                    .unwrap()
                    .recall(),
                DeliveryRecord::default(),
                "{garbled:?}"
            );
        }
    }

    #[test]
    fn two_writers_of_one_session_never_lose_a_decision_nor_garble_the_file() {
        let scratch = Scratch::new("at-once");
        fs::create_dir_all(&scratch.0).unwrap();
        let writers = 16;
        let barrier = Arc::new(Barrier::new(writers));
        let handles: Vec<_> = (0..writers)
            .map(|index| {
                let directory = scratch.0.clone();
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    let files = SessionFiles::at(directory);
                    barrier.wait();
                    let mut held = files.hold(&session("shared")).unwrap();
                    let recalled = held.recall();
                    let mut given: Vec<DecisionId> = recalled.given().cloned().collect();
                    given.push(id(&format!("D-{:04}", index + 1)));
                    thread::sleep(Duration::from_millis(2));
                    held.keep(&DeliveryRecord::recalled(given, false)).unwrap();
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        let recalled = SessionFiles::at(&scratch.0)
            .hold(&session("shared"))
            .unwrap()
            .recall();
        assert_eq!(recalled.given().count(), writers);
    }

    #[test]
    fn a_hold_gives_up_after_its_patience_and_says_why() {
        let scratch = Scratch::new("patience");
        let files = SessionFiles::at(&scratch.0);
        let _first = files.hold(&session("s1")).unwrap();
        let started = Instant::now();
        let refusal = files.hold(&session("s1")).err().unwrap();
        assert!(started.elapsed() >= PATIENCE);
        assert!(refusal.0.contains("more than 2 seconds"), "{}", refusal.0);
    }

    #[test]
    fn a_hostile_session_id_never_reaches_a_path() {
        let scratch = Scratch::new("hostile");
        for hostile in ["../escape", "..", "a/b", "/etc/passwd", "s1.delivered"] {
            assert!(SessionId::parse(hostile).is_err(), "{hostile}");
        }
        let files = SessionFiles::at(&scratch.0);
        files.hold(&session("s1")).unwrap();
        let names: Vec<String> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["s1.delivered"]);
    }

    #[cfg(unix)]
    #[test]
    fn the_system_directory_is_private_and_one_that_others_can_open_is_refused() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new("private");
        fs::create_dir_all(&scratch.0).unwrap();
        let files = SessionFiles::in_system_directory(Some(scratch.0.clone()));
        files.hold(&session("s1")).unwrap();
        let mode = fs::metadata(files.directory())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
        fs::set_permissions(files.directory(), fs::Permissions::from_mode(0o777)).unwrap();
        let refusal = files.hold(&session("s1")).err().unwrap();
        assert!(
            refusal.0.contains("not a private directory"),
            "{}",
            refusal.0
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_in_place_of_the_system_directory_is_refused() {
        let scratch = Scratch::new("link");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, scratch.0.join(SYSTEM_DIRECTORY)).unwrap();
        let files = SessionFiles::in_system_directory(Some(scratch.0.clone()));
        assert!(files.hold(&session("s1")).is_err());
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    }

    #[test]
    fn a_relative_runtime_directory_is_not_used() {
        let files = SessionFiles::in_system_directory(Some(PathBuf::from("relative")));
        assert_eq!(
            files.directory(),
            std::env::temp_dir().join(SYSTEM_DIRECTORY)
        );
    }
}
