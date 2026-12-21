use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::bounded_lock::lock_within;
use crate::application::{HeldRecord, MemoryUnavailable, RepositoryRoot, SessionMemory};
use crate::domain::{DecisionId, DeliveryRecord, Recipient};

const PATIENCE: Duration = Duration::from_secs(2);
const BUSY: &str = "another hook of this session has held its record for more than 2 seconds";
const HEADER: &str = "soroe delivered decisions, version 2";
const REPOSITORY: &str = "repository: ";
const PROBLEMS_REPORTED: &str = "problems reported";
const SUFFIX: &str = ".delivered";
const MAIN_AGENT: &str = "main";
const SUBAGENT: &str = "agent-";
const SYSTEM_DIRECTORY: &str = "soroe-sessions";
const FNV_OFFSET_BASIS: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const FNV_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

pub struct SessionFiles {
    directory: PathBuf,
    system: bool,
}

impl SessionFiles {
    pub fn at(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
            system: false,
        }
    }

    pub fn in_system_directory(runtime_directory: Option<PathBuf>) -> Self {
        let base = runtime_directory
            .filter(|directory| directory.is_absolute())
            .unwrap_or_else(std::env::temp_dir);
        Self {
            directory: base.join(SYSTEM_DIRECTORY),
            system: true,
        }
    }

    fn session_directory(&self, recipient: &Recipient) -> PathBuf {
        self.directory.join(recipient.session.as_str())
    }

    fn prepared_session_directory(&self, recipient: &Recipient) -> io::Result<(PathBuf, Owner)> {
        if self.system {
            guarded::own_private_directory(&self.directory, true)
                .map_err(about(&self.directory))?;
        } else {
            create_all_private(&self.directory)?;
        }
        let session = self.session_directory(recipient);
        let owner = guarded::own_private_directory(&session, true).map_err(about(&session))?;
        Ok((session, owner))
    }

    fn unavailable(&self) -> impl Fn(io::Error) -> MemoryUnavailable + '_ {
        move |error| {
            MemoryUnavailable(format!(
                "cannot keep what this session was given in {}: {error}",
                self.directory.display()
            ))
        }
    }
}

pub struct HeldFile {
    file: File,
    repository: String,
}

impl SessionMemory for SessionFiles {
    type Held<'a> = HeldFile;

    fn hold(
        &self,
        recipient: &Recipient,
        repository: &RepositoryRoot,
    ) -> Result<HeldFile, MemoryUnavailable> {
        let (directory, owner) = self
            .prepared_session_directory(recipient)
            .map_err(self.unavailable())?;
        let record = directory.join(record_name(recipient, repository.as_path()));
        let file = guarded::record(&record, owner, true)
            .map_err(about(&record))
            .map_err(self.unavailable())?;
        lock_within(&file, File::try_lock, PATIENCE, BUSY).map_err(self.unavailable())?;
        Ok(HeldFile {
            file,
            repository: repository_line(repository.as_path()),
        })
    }

    fn forget(&self, recipient: &Recipient) -> Result<(), MemoryUnavailable> {
        let directory = self.session_directory(recipient);
        match fs::symlink_metadata(&directory) {
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(self.unavailable()(error)),
        }
        let owner = guarded::own_private_directory(&directory, false)
            .map_err(about(&directory))
            .map_err(self.unavailable())?;
        let prefix = format!("{}.", agent_tag(recipient));
        let entries = fs::read_dir(&directory).map_err(self.unavailable())?;
        let mut failures = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    failures.push(error.to_string());
                    continue;
                }
            };
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if !(name.starts_with(&prefix) && name.ends_with(SUFFIX)) {
                continue;
            }
            let emptied = guarded::record(&entry.path(), owner, false)
                .and_then(|file| {
                    lock_within(&file, File::try_lock, PATIENCE, BUSY)?;
                    Ok(file)
                })
                .and_then(|file| file.set_len(0));
            if let Err(error) = emptied {
                failures.push(format!("{name}: {error}"));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(MemoryUnavailable(format!(
                "cannot forget every record of this session in {}: {}",
                directory.display(),
                failures.join("; ")
            )))
        }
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
            Ok(_) => parse(&text, &self.repository).unwrap_or_default(),
            Err(_) => DeliveryRecord::default(),
        }
    }

    fn keep(&mut self, record: &DeliveryRecord) -> Result<(), MemoryUnavailable> {
        let text = written(record, &self.repository);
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

fn agent_tag(recipient: &Recipient) -> String {
    match &recipient.agent {
        None => MAIN_AGENT.to_string(),
        Some(agent) => format!("{SUBAGENT}{agent}"),
    }
}

fn record_name(recipient: &Recipient, root: &Path) -> String {
    format!(
        "{}.{:032x}{SUFFIX}",
        agent_tag(recipient),
        fnv1a_128(root.as_os_str().as_encoded_bytes())
    )
}

fn fnv1a_128(bytes: &[u8]) -> u128 {
    bytes.iter().fold(FNV_OFFSET_BASIS, |hash, byte| {
        (hash ^ u128::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

fn repository_line(root: &Path) -> String {
    format!(
        "{REPOSITORY}{}",
        root.as_os_str().to_string_lossy().escape_debug()
    )
}

fn parse(text: &str, repository: &str) -> Option<DeliveryRecord> {
    let mut lines = text.lines();
    if lines.next()? != HEADER || lines.next()? != repository {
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

fn written(record: &DeliveryRecord, repository: &str) -> String {
    let mut text = format!("{HEADER}\n{repository}\n");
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
fn create_all_private(directory: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;

    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
}

#[cfg(not(unix))]
fn create_all_private(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)
}

fn about(path: &Path) -> impl Fn(io::Error) -> io::Error + '_ {
    move |error| io::Error::new(error.kind(), format!("{}: {error}", path.display()))
}

fn refused(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, reason.to_string())
}

#[cfg(unix)]
type Owner = u32;

#[cfg(not(unix))]
type Owner = ();

#[cfg(unix)]
mod guarded {
    use std::fs::{self, File, Metadata, OpenOptions};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{Owner, refused};

    const PROBE_ATTEMPTS: u32 = 100;
    static PROBES: AtomicU64 = AtomicU64::new(0);

    pub(super) fn own_private_directory(directory: &Path, create: bool) -> io::Result<Owner> {
        if create {
            match fs::DirBuilder::new().mode(0o700).create(directory) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
                _ => {}
            }
        }
        let before = fs::symlink_metadata(directory)?;
        if before.file_type().is_symlink() {
            return Err(refused(
                "it is a symbolic link, and soroe keeps its memory only in a real directory",
            ));
        }
        if !before.file_type().is_dir() {
            return Err(refused("it is not a directory"));
        }
        if before.mode() & 0o077 != 0 {
            return Err(refused(
                "others can open it, and soroe keeps its memory only in a directory that only its owner can open",
            ));
        }
        let running_user = running_user_in(directory)?;
        let after = fs::symlink_metadata(directory)?;
        if !same_file(&before, &after) {
            return Err(refused("it was replaced while soroe checked it"));
        }
        if before.uid() != running_user {
            return Err(refused(
                "another user owns it, and soroe keeps its memory only in a directory of the user it runs as",
            ));
        }
        Ok(running_user)
    }

    fn running_user_in(directory: &Path) -> io::Result<Owner> {
        for _ in 0..PROBE_ATTEMPTS {
            let probe = directory.join(format!(
                ".soroe-owner-probe-{}-{}",
                std::process::id(),
                PROBES.fetch_add(1, Ordering::Relaxed)
            ));
            match OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&probe)
            {
                Ok(file) => {
                    let owner = file.metadata().map(|metadata| metadata.uid());
                    drop(file);
                    let removed = fs::remove_file(&probe);
                    let owner = owner?;
                    removed?;
                    return Ok(owner);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => {
                    return Err(io::Error::new(
                        error.kind(),
                        format!(
                            "soroe cannot create a file in it to tell that the user it runs as owns it: {error}"
                        ),
                    ));
                }
            }
        }
        Err(refused(
            "soroe could not create a file in it to tell that the user it runs as owns it",
        ))
    }

    pub(super) fn record(path: &Path, owner: Owner, create: bool) -> io::Result<File> {
        if create {
            match OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)
            {
                Ok(file) => {
                    let named = fs::symlink_metadata(path)?;
                    return verified(file, &named, owner);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        let named = fs::symlink_metadata(path)?;
        if !named.file_type().is_file() {
            return Err(refused(
                "the record is a symbolic link or not a regular file, so soroe neither reads nor writes it",
            ));
        }
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        verified(file, &named, owner)
    }

    fn verified(file: File, named: &Metadata, owner: Owner) -> io::Result<File> {
        let opened = file.metadata()?;
        if !opened.file_type().is_file() || !same_file(&opened, named) {
            return Err(refused(
                "the record was replaced while soroe opened it, so soroe neither reads nor writes it",
            ));
        }
        if opened.nlink() != 1 {
            return Err(refused(
                "the record has more than one name, a hard link, so soroe neither reads nor writes it",
            ));
        }
        if opened.uid() != owner {
            return Err(refused(
                "another user owns the record, so soroe neither reads nor writes it",
            ));
        }
        Ok(file)
    }

    fn same_file(one: &Metadata, other: &Metadata) -> bool {
        one.dev() == other.dev() && one.ino() == other.ino()
    }
}

#[cfg(not(unix))]
mod guarded {
    use std::fs::{self, File};
    use std::io;
    use std::path::Path;

    use super::{Owner, refused};

    pub(super) fn own_private_directory(directory: &Path, create: bool) -> io::Result<Owner> {
        if create {
            match fs::create_dir(directory) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
                _ => {}
            }
        }
        if !fs::symlink_metadata(directory)?.file_type().is_dir() {
            return Err(refused(
                "it is not a directory, and soroe keeps its memory only in a real directory",
            ));
        }
        Ok(())
    }

    pub(super) fn record(path: &Path, (): Owner, create: bool) -> io::Result<File> {
        if create {
            match OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(path)
            {
                Ok(file) => return Ok(file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        if !fs::symlink_metadata(path)?.file_type().is_file() {
            return Err(refused(
                "the record is a symbolic link or not a regular file, so soroe neither reads nor writes it",
            ));
        }
        OpenOptions::new().read(true).write(true).open(path)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};
    use std::thread;
    use std::time::Instant;

    use super::*;
    use crate::application::{HeldRecord, forget_deliveries};
    use crate::domain::{AgentId, SessionId};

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

    fn main_agent(text: &str) -> Recipient {
        Recipient::main_agent_of(SessionId::parse(text).unwrap())
    }

    fn subagent(session: &str, agent: &str) -> Recipient {
        Recipient::subagent(
            SessionId::parse(session).unwrap(),
            AgentId::parse(agent).unwrap(),
        )
    }

    fn root(text: &str) -> RepositoryRoot {
        RepositoryRoot::at(text)
    }

    fn id(text: &str) -> DecisionId {
        DecisionId::parse(text).unwrap()
    }

    fn names_in(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_name_of_a_record_is_stable_and_safe() {
        assert_eq!(fnv1a_128(b""), FNV_OFFSET_BASIS);
        assert_eq!(fnv1a_128(b"a"), 0xd228_cb69_6f1a_8caf_7891_2b70_4e4a_8964);
        assert_eq!(
            record_name(&main_agent("s1"), Path::new("/work/repo")),
            format!("main.{:032x}.delivered", fnv1a_128(b"/work/repo"))
        );
        assert_ne!(
            record_name(&main_agent("s1"), Path::new("/work/one")),
            record_name(&main_agent("s1"), Path::new("/work/two"))
        );
        let longest = subagent("s1", &"a".repeat(128));
        let name = record_name(&longest, Path::new(&format!("/{}", "x/".repeat(2000))));
        assert!(name.len() < 255, "{}", name.len());
        assert!(!name.contains('/') && !name.contains(".."));
    }

    #[test]
    fn a_record_kept_is_recalled_by_the_next_hold() {
        let scratch = Scratch::new("kept");
        let files = SessionFiles::at(&scratch.0);
        let record = DeliveryRecord::recalled([id("D-0002"), id("D-0001")], true);
        files
            .hold(&main_agent("s1"), &root("/work/repo"))
            .unwrap()
            .keep(&record)
            .unwrap();
        assert_eq!(
            files
                .hold(&main_agent("s1"), &root("/work/repo"))
                .unwrap()
                .recall(),
            record
        );
        let name = record_name(&main_agent("s1"), Path::new("/work/repo"));
        assert_eq!(
            fs::read_to_string(scratch.0.join("s1").join(name)).unwrap(),
            "soroe delivered decisions, version 2\nrepository: /work/repo\nproblems reported\nD-0001\nD-0002\n"
        );
        assert_eq!(
            files
                .hold(&main_agent("s2"), &root("/work/repo"))
                .unwrap()
                .recall(),
            DeliveryRecord::default()
        );
    }

    #[test]
    fn repositories_and_agents_of_one_session_are_kept_apart() {
        let scratch = Scratch::new("apart");
        let files = SessionFiles::at(&scratch.0);
        let record = DeliveryRecord::recalled([id("D-0001")], false);
        files
            .hold(&main_agent("s1"), &root("/work/one"))
            .unwrap()
            .keep(&record)
            .unwrap();
        for (recipient, repository) in [
            (main_agent("s1"), "/work/two"),
            (subagent("s1", "agent-1"), "/work/one"),
        ] {
            assert_eq!(
                files.hold(&recipient, &root(repository)).unwrap().recall(),
                DeliveryRecord::default()
            );
        }
        assert_eq!(names_in(&scratch.0), ["s1"]);
        assert_eq!(names_in(&scratch.0.join("s1")).len(), 3);
    }

    #[test]
    fn a_record_of_another_repository_under_the_same_name_is_an_empty_record() {
        let scratch = Scratch::new("collision");
        let files = SessionFiles::at(&scratch.0);
        files
            .hold(&main_agent("s1"), &root("/work/one"))
            .unwrap()
            .keep(&DeliveryRecord::recalled([id("D-0001")], false))
            .unwrap();
        let name = record_name(&main_agent("s1"), Path::new("/work/one"));
        let path = scratch.0.join("s1").join(name);
        let text = fs::read_to_string(&path)
            .unwrap()
            .replace("/work/one", "/work/other");
        fs::write(&path, text).unwrap();
        assert_eq!(
            files
                .hold(&main_agent("s1"), &root("/work/one"))
                .unwrap()
                .recall(),
            DeliveryRecord::default()
        );
    }

    #[test]
    fn forgetting_the_main_agent_empties_its_records_of_every_repository_only() {
        let scratch = Scratch::new("forget");
        let files = SessionFiles::at(&scratch.0);
        let record = DeliveryRecord::recalled([id("D-0001"), id("D-0002")], false);
        let kept = [
            (main_agent("s1"), "/work/one"),
            (main_agent("s1"), "/work/two"),
            (subagent("s1", "agent-1"), "/work/one"),
            (main_agent("s2"), "/work/one"),
        ];
        for (recipient, repository) in &kept {
            files
                .hold(recipient, &root(repository))
                .unwrap()
                .keep(&record)
                .unwrap();
        }
        forget_deliveries(&files, &main_agent("s1")).unwrap();
        let recalled: Vec<bool> = kept
            .iter()
            .map(|(recipient, repository)| {
                files.hold(recipient, &root(repository)).unwrap().recall() == record
            })
            .collect();
        assert_eq!(recalled, [false, false, true, true]);
        forget_deliveries(&files, &main_agent("never-seen")).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_as_a_record_is_an_empty_record() {
        let scratch = Scratch::new("garbled");
        let files = SessionFiles::at(&scratch.0);
        files.hold(&main_agent("s1"), &root("/r")).unwrap();
        let path = scratch
            .0
            .join("s1")
            .join(record_name(&main_agent("s1"), Path::new("/r")));
        for garbled in [
            "",
            "D-0001\n",
            "soroe delivered decisions, version 2\nrepository: /r\nD-00\n",
            "soroe delivered decisions, version 2\nD-0001\n",
            "soroe delivered decisions, version 1\nD-0001\n",
        ] {
            fs::write(&path, garbled).unwrap();
            assert_eq!(
                files.hold(&main_agent("s1"), &root("/r")).unwrap().recall(),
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
                    let mut held = files.hold(&main_agent("shared"), &root("/r")).unwrap();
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
            .hold(&main_agent("shared"), &root("/r"))
            .unwrap()
            .recall();
        assert_eq!(recalled.given().count(), writers);
    }

    #[test]
    fn a_hold_gives_up_after_its_patience_and_says_why() {
        let scratch = Scratch::new("patience");
        let files = SessionFiles::at(&scratch.0);
        let _first = files.hold(&main_agent("s1"), &root("/r")).unwrap();
        let started = Instant::now();
        let refusal = files.hold(&main_agent("s1"), &root("/r")).err().unwrap();
        assert!(started.elapsed() >= PATIENCE);
        assert!(refusal.0.contains("more than 2 seconds"), "{}", refusal.0);
    }

    #[test]
    fn a_hostile_session_id_never_reaches_a_path() {
        let scratch = Scratch::new("hostile");
        for hostile in ["../escape", "..", "a/b", "/etc/passwd", "s1.delivered"] {
            assert!(SessionId::parse(hostile).is_err(), "{hostile}");
            assert!(AgentId::parse(hostile).is_err(), "{hostile}");
        }
        let files = SessionFiles::at(&scratch.0);
        files.hold(&main_agent("s1"), &root("/r/../..")).unwrap();
        assert_eq!(names_in(&scratch.0), ["s1"]);
        assert_eq!(names_in(&scratch.0.join("s1")).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_chosen_directory_and_its_files_are_created_private() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new("chosen");
        let chosen = scratch.0.join("deep/memory");
        let files = SessionFiles::at(&chosen);
        files.hold(&main_agent("s1"), &root("/r")).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&chosen), 0o700);
        assert_eq!(mode(&scratch.0.join("deep")), 0o700);
        assert_eq!(mode(&chosen.join("s1")), 0o700);
        let record = chosen
            .join("s1")
            .join(record_name(&main_agent("s1"), Path::new("/r")));
        assert_eq!(mode(&record), 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn the_system_directory_is_private_and_one_that_others_can_open_is_refused() {
        use std::os::unix::fs::PermissionsExt;

        let scratch = Scratch::new("private");
        fs::create_dir_all(&scratch.0).unwrap();
        let files = SessionFiles::in_system_directory(Some(scratch.0.clone()));
        files.hold(&main_agent("s1"), &root("/r")).unwrap();
        let mode = fs::metadata(&files.directory).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        fs::set_permissions(&files.directory, fs::Permissions::from_mode(0o777)).unwrap();
        let refusal = files.hold(&main_agent("s1"), &root("/r")).err().unwrap();
        assert!(refusal.0.contains("others can open it"), "{}", refusal.0);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_in_place_of_the_system_directory_or_a_session_is_refused() {
        let scratch = Scratch::new("link");
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, scratch.0.join(SYSTEM_DIRECTORY)).unwrap();
        let files = SessionFiles::in_system_directory(Some(scratch.0.clone()));
        assert!(files.hold(&main_agent("s1"), &root("/r")).is_err());
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        let chosen = scratch.0.join("chosen");
        fs::create_dir_all(&chosen).unwrap();
        std::os::unix::fs::symlink(&elsewhere, chosen.join("s1")).unwrap();
        let files = SessionFiles::at(&chosen);
        assert!(files.hold(&main_agent("s1"), &root("/r")).is_err());
        assert!(files.forget(&main_agent("s1")).is_err());
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    }

    #[test]
    fn forgetting_goes_on_past_a_record_it_cannot_take_and_reports_it() {
        let scratch = Scratch::new("forget-busy");
        let files = SessionFiles::at(&scratch.0);
        let record = DeliveryRecord::recalled([id("D-0001")], false);
        for repository in ["/work/one", "/work/two", "/work/three"] {
            files
                .hold(&main_agent("s1"), &root(repository))
                .unwrap()
                .keep(&record)
                .unwrap();
        }
        let busy = files.hold(&main_agent("s1"), &root("/work/two")).unwrap();
        let refusal = files.forget(&main_agent("s1")).err().unwrap();
        drop(busy);
        assert!(refusal.0.contains("more than 2 seconds"), "{}", refusal.0);
        let name = record_name(&main_agent("s1"), Path::new("/work/two"));
        assert!(refusal.0.contains(&name), "{}", refusal.0);
        let recalled: Vec<bool> = ["/work/one", "/work/two", "/work/three"]
            .iter()
            .map(|repository| {
                files
                    .hold(&main_agent("s1"), &root(repository))
                    .unwrap()
                    .recall()
                    == record
            })
            .collect();
        assert_eq!(recalled, [false, true, false]);
    }

    #[cfg(unix)]
    struct Planted {
        scratch: Scratch,
        files: SessionFiles,
        record: PathBuf,
        victim: PathBuf,
    }

    #[cfg(unix)]
    const VICTIM_TEXT: &str = "the victim's own bytes\n";

    #[cfg(unix)]
    impl Planted {
        fn new(name: &str) -> Self {
            let scratch = Scratch::new(name);
            let files = SessionFiles::at(scratch.0.join("memory"));
            files.hold(&main_agent("s1"), &root("/r")).unwrap();
            let record = scratch
                .0
                .join("memory/s1")
                .join(record_name(&main_agent("s1"), Path::new("/r")));
            fs::remove_file(&record).unwrap();
            let victim = scratch.0.join("victim");
            fs::write(&victim, VICTIM_TEXT).unwrap();
            Self {
                scratch,
                files,
                record,
                victim,
            }
        }

        fn assert_refused_and_untouched(&self) {
            let refusal = self.files.hold(&main_agent("s1"), &root("/r")).err();
            assert!(refusal.is_some(), "the hold was not refused");
            assert!(self.files.forget(&main_agent("s1")).is_err());
            assert_eq!(fs::read_to_string(&self.victim).unwrap(), VICTIM_TEXT);
        }
    }

    #[cfg(unix)]
    fn running_as_root(scratch: &Scratch) -> bool {
        use std::os::unix::fs::MetadataExt;

        fs::create_dir_all(&scratch.0).unwrap();
        let probe = scratch.0.join("whoami");
        fs::write(&probe, "").unwrap();
        let root = fs::metadata(&probe).unwrap().uid() == 0;
        fs::remove_file(&probe).unwrap();
        root
    }

    #[cfg(unix)]
    #[test]
    fn a_record_that_is_a_symbolic_link_is_never_followed() {
        let planted = Planted::new("record-link");
        std::os::unix::fs::symlink(&planted.victim, &planted.record).unwrap();
        planted.assert_refused_and_untouched();
        let dangling = planted.scratch.0.join("not-yet");
        fs::remove_file(&planted.record).unwrap();
        std::os::unix::fs::symlink(&dangling, &planted.record).unwrap();
        planted.assert_refused_and_untouched();
        assert!(fs::symlink_metadata(&dangling).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_record_with_a_second_name_is_never_written() {
        let planted = Planted::new("record-hard-link");
        fs::hard_link(&planted.victim, &planted.record).unwrap();
        planted.assert_refused_and_untouched();
    }

    #[cfg(unix)]
    #[test]
    fn a_record_that_is_not_a_regular_file_is_refused() {
        let planted = Planted::new("record-special");
        fs::create_dir(&planted.record).unwrap();
        planted.assert_refused_and_untouched();
        fs::remove_dir(&planted.record).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(&planted.record).unwrap();
        planted.assert_refused_and_untouched();
    }

    #[cfg(unix)]
    #[test]
    fn a_session_directory_that_others_can_open_is_refused() {
        use std::os::unix::fs::PermissionsExt;

        let planted = Planted::new("session-open");
        let session = planted.record.parent().unwrap().to_path_buf();
        fs::set_permissions(&session, fs::Permissions::from_mode(0o777)).unwrap();
        std::os::unix::fs::symlink(&planted.victim, &planted.record).unwrap();
        planted.assert_refused_and_untouched();
    }

    #[cfg(unix)]
    #[test]
    fn a_session_directory_that_is_a_symbolic_link_is_refused() {
        let planted = Planted::new("session-link");
        let session = planted.record.parent().unwrap().to_path_buf();
        let elsewhere = planted.scratch.0.join("elsewhere");
        fs::rename(&session, &elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &session).unwrap();
        std::os::unix::fs::symlink(
            &planted.victim,
            elsewhere.join(planted.record.file_name().unwrap()),
        )
        .unwrap();
        planted.assert_refused_and_untouched();
    }

    #[cfg(unix)]
    #[test]
    fn a_session_directory_or_system_directory_of_another_user_is_refused() {
        let planted = Planted::new("session-foreign");
        if !running_as_root(&planted.scratch) {
            return;
        }
        let session = planted.record.parent().unwrap().to_path_buf();
        std::os::unix::fs::symlink(&planted.victim, &planted.record).unwrap();
        std::os::unix::fs::chown(&session, Some(65_534), Some(65_534)).unwrap();
        let refusal = planted
            .files
            .hold(&main_agent("s1"), &root("/r"))
            .err()
            .unwrap();
        assert!(refusal.0.contains("another user owns it"), "{}", refusal.0);
        planted.assert_refused_and_untouched();
        assert_eq!(
            names_in(&session),
            [planted
                .record
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()]
        );
        let runtime = planted.scratch.0.join("runtime");
        let foreign = runtime.join(SYSTEM_DIRECTORY);
        fs::create_dir_all(&foreign).unwrap();
        std::os::unix::fs::chown(&foreign, Some(65_534), Some(65_534)).unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&foreign, fs::Permissions::from_mode(0o700)).unwrap();
        }
        let system = SessionFiles::in_system_directory(Some(runtime));
        let refusal = system.hold(&main_agent("s1"), &root("/r")).err().unwrap();
        assert!(refusal.0.contains("another user owns it"), "{}", refusal.0);
        assert!(names_in(&foreign).is_empty());
    }

    #[test]
    fn a_relative_runtime_directory_is_not_used() {
        let files = SessionFiles::in_system_directory(Some(PathBuf::from("relative")));
        assert_eq!(files.directory, std::env::temp_dir().join(SYSTEM_DIRECTORY));
    }
}
