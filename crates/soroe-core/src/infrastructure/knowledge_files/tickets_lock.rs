use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

pub(super) const PATIENCE: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_millis(5);

pub(super) struct TicketsLock {
    _held: File,
}

impl TicketsLock {
    pub(super) fn exclusive(tickets: &Path) -> io::Result<Self> {
        Self::exclusive_within(tickets, PATIENCE)
    }

    pub(super) fn shared(tickets: &Path) -> io::Result<Option<Self>> {
        Self::shared_within(tickets, PATIENCE)
    }

    fn exclusive_within(tickets: &Path, patience: Duration) -> io::Result<Self> {
        match fs::create_dir(tickets) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
        let handle = handle_for(tickets)?;
        held(
            handle,
            File::try_lock,
            patience,
            &busy_for_a_writer(patience),
        )
    }

    fn shared_within(tickets: &Path, patience: Duration) -> io::Result<Option<Self>> {
        let handle = match handle_for(tickets) {
            Ok(handle) => handle,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        held(
            handle,
            File::try_lock_shared,
            patience,
            &busy_for_a_reader(patience),
        )
        .map(Some)
    }
}

fn held(
    handle: File,
    attempt: fn(&File) -> Result<(), TryLockError>,
    patience: Duration,
    busy: &str,
) -> io::Result<TicketsLock> {
    let deadline = Instant::now() + patience;
    loop {
        match attempt(&handle) {
            Ok(()) => return Ok(TicketsLock { _held: handle }),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) if Instant::now() >= deadline => {
                return Err(io::Error::new(io::ErrorKind::TimedOut, busy));
            }
            Err(TryLockError::WouldBlock) => thread::sleep(PAUSE),
        }
    }
}

fn busy_for_a_writer(patience: Duration) -> String {
    format!(
        "another soroe process has been writing or reading the tickets for more than {}: try again",
        seconds(patience)
    )
}

fn busy_for_a_reader(patience: Duration) -> String {
    format!(
        "another soroe process has been writing the tickets for more than {}: try again",
        seconds(patience)
    )
}

fn seconds(patience: Duration) -> String {
    match patience.as_secs() {
        1 => "1 second".to_string(),
        count => format!("{count} seconds"),
    }
}

#[cfg(unix)]
fn handle_for(tickets: &Path) -> io::Result<File> {
    File::open(tickets)
}

#[cfg(not(unix))]
fn handle_for(tickets: &Path) -> io::Result<File> {
    if !tickets.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not a directory", tickets.display()),
        ));
    }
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("soroe-lock-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Self(root)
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

    #[test]
    fn a_missing_directory_has_no_shared_lock_and_is_not_created_by_a_reader() {
        let scratch = Scratch::new("missing");

        let shared = TicketsLock::shared_within(&scratch.tickets(), Duration::ZERO).unwrap();

        assert!(shared.is_none());
        assert!(!scratch.tickets().exists());
    }

    #[test]
    fn the_exclusive_lock_creates_the_directory_it_locks() {
        let scratch = Scratch::new("created");
        fs::create_dir_all(scratch.0.join("docs")).unwrap();

        let exclusive = TicketsLock::exclusive_within(&scratch.tickets(), Duration::ZERO);

        assert!(exclusive.is_ok());
        assert!(scratch.tickets().is_dir());
    }

    #[test]
    fn the_exclusive_lock_creates_no_directory_but_the_last() {
        let scratch = Scratch::new("no-docs");

        let exclusive = TicketsLock::exclusive_within(&scratch.tickets(), Duration::ZERO);

        assert_eq!(
            exclusive.err().map(|error| error.kind()),
            Some(io::ErrorKind::NotFound)
        );
        assert!(!scratch.0.join("docs").exists());
    }

    #[test]
    fn readers_share_and_a_writer_waits_for_them_no_longer_than_its_patience() {
        let scratch = Scratch::new("readers");
        fs::create_dir_all(scratch.tickets()).unwrap();
        let first = TicketsLock::shared_within(&scratch.tickets(), Duration::ZERO).unwrap();
        let second = TicketsLock::shared_within(&scratch.tickets(), Duration::ZERO).unwrap();
        assert!(first.is_some() && second.is_some());

        let started = Instant::now();
        let writer =
            TicketsLock::exclusive_within(&scratch.tickets(), Duration::from_millis(50)).err();

        assert!(started.elapsed() >= Duration::from_millis(50));
        assert!(started.elapsed() < PATIENCE);
        assert_eq!(
            writer.as_ref().map(io::Error::kind),
            Some(io::ErrorKind::TimedOut)
        );
        assert_eq!(
            writer.map(|error| error.to_string()),
            Some(
                "another soroe process has been writing or reading the tickets for more than 0 seconds: try again"
                    .to_string()
            )
        );
        drop((first, second));
        assert!(TicketsLock::exclusive_within(&scratch.tickets(), Duration::ZERO).is_ok());
    }

    #[test]
    fn a_reader_waits_for_a_writer_no_longer_than_its_patience() {
        let scratch = Scratch::new("writer");
        fs::create_dir_all(scratch.0.join("docs")).unwrap();
        let writer = TicketsLock::exclusive_within(&scratch.tickets(), Duration::ZERO).unwrap();

        let reader = TicketsLock::shared_within(&scratch.tickets(), Duration::from_secs(1)).err();

        assert_eq!(
            reader.map(|error| error.to_string()),
            Some(
                "another soroe process has been writing the tickets for more than 1 second: try again"
                    .to_string()
            )
        );
        drop(writer);
        assert!(matches!(
            TicketsLock::shared_within(&scratch.tickets(), Duration::ZERO),
            Ok(Some(_))
        ));
    }

    #[test]
    fn the_patience_is_a_few_seconds() {
        assert_eq!(seconds(PATIENCE), "5 seconds");
    }
}
