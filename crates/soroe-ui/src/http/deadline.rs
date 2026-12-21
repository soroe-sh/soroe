use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadline(Instant);

impl Deadline {
    pub fn after(start: Instant, budget: Duration) -> Self {
        Self(start.checked_add(budget).unwrap_or(start))
    }

    pub fn from_now(budget: Duration) -> Self {
        Self::after(Instant::now(), budget)
    }

    pub fn time_left(self) -> Option<Duration> {
        self.0
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
    }

    fn time_left_or_timed_out(self) -> io::Result<Duration> {
        self.time_left()
            .ok_or_else(|| io::Error::from(io::ErrorKind::TimedOut))
    }
}

pub struct BoundedStream<'a> {
    stream: &'a TcpStream,
    deadline: Deadline,
}

impl<'a> BoundedStream<'a> {
    pub fn until(stream: &'a TcpStream, deadline: Deadline) -> Self {
        Self { stream, deadline }
    }
}

impl Read for BoundedStream<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let left = self.deadline.time_left_or_timed_out()?;
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buffer)
    }
}

impl Write for BoundedStream<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let left = self.deadline.time_left_or_timed_out()?;
        self.stream.set_write_timeout(Some(left))?;
        self.stream.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, TcpListener};
    use std::thread;

    fn connected_pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        (client, server)
    }

    #[test]
    fn a_deadline_has_time_left_until_it_passes() {
        let start = Instant::now();
        let left = Deadline::after(start, Duration::from_secs(60))
            .time_left()
            .unwrap();
        assert!(left <= Duration::from_secs(60));
        assert!(left > Duration::from_secs(50));
        assert_eq!(Deadline::after(start, Duration::ZERO).time_left(), None);
    }

    #[test]
    fn a_deadline_that_cannot_be_counted_has_already_passed() {
        assert_eq!(
            Deadline::after(Instant::now(), Duration::MAX).time_left(),
            None
        );
    }

    #[test]
    fn reading_stops_at_the_deadline_however_the_bytes_trickle_in() {
        let (mut client, server) = connected_pair();
        let trickle = thread::spawn(move || {
            for _ in 0..30 {
                if client.write_all(b"x").is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        });
        let started = Instant::now();
        let mut bounded =
            BoundedStream::until(&server, Deadline::from_now(Duration::from_millis(500)));
        let mut bytes = Vec::new();
        let outcome = bounded.read_to_end(&mut bytes);
        let elapsed = started.elapsed();
        assert!(outcome.is_err(), "{outcome:?}");
        assert!(!bytes.is_empty());
        assert!(elapsed < Duration::from_millis(1500), "{elapsed:?}");
        drop(server);
        trickle.join().unwrap();
    }

    #[test]
    fn nothing_is_read_or_written_once_the_deadline_has_passed() {
        let (_client, server) = connected_pair();
        let passed = Deadline::after(Instant::now(), Duration::ZERO);
        let mut bounded = BoundedStream::until(&server, passed);
        let read = bounded.read(&mut [0; 4]).unwrap_err();
        assert_eq!(read.kind(), io::ErrorKind::TimedOut);
        let written = bounded.write(b"late").unwrap_err();
        assert_eq!(written.kind(), io::ErrorKind::TimedOut);
    }
}
