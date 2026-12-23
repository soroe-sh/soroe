use std::fs::{File, TryLockError};
use std::io;
use std::thread;
use std::time::{Duration, Instant};

const PAUSE: Duration = Duration::from_millis(5);

pub(crate) fn lock_within(
    handle: &File,
    attempt: fn(&File) -> Result<(), TryLockError>,
    patience: Duration,
    busy: &str,
) -> io::Result<()> {
    let deadline = Instant::now() + patience;
    loop {
        match attempt(handle) {
            Ok(()) => return Ok(()),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) if Instant::now() >= deadline => {
                return Err(io::Error::new(io::ErrorKind::TimedOut, busy));
            }
            Err(TryLockError::WouldBlock) => thread::sleep(PAUSE),
        }
    }
}
