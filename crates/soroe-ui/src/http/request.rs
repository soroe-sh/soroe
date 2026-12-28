use std::io::{self, BufRead, BufReader, Read};

const LONGEST_HEAD: u64 = 16 * 1024;
const MOST_HEADER_LINES: usize = 64;
const VERSION_PREFIX: &str = "HTTP/1.";
const HOST: &str = "host";
const FETCH_SITE: &str = "sec-fetch-site";
const ANOTHER_SITE: &str = "cross-site";
const LOOPBACK_NAMES: [&str; 2] = ["127.0.0.1", "localhost"];
const PORT_WHEN_NONE_IS_NAMED: u16 = 80;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Method {
    Get,
    Head,
    Other(String),
}

impl Method {
    fn parse(text: &str) -> Self {
        match text {
            "GET" => Self::Get,
            "HEAD" => Self::Head,
            other => Self::Other(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: Method,
    pub target: String,
    pub host: Option<String>,
    pub from_another_site: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostCheck {
    Loopback,
    Missing,
    Foreign,
}

impl Request {
    pub fn path(&self) -> &str {
        self.target.split(['?', '#']).next().unwrap_or(&self.target)
    }

    pub fn host_check(&self, bound_port: u16) -> HostCheck {
        let Some(host) = &self.host else {
            return HostCheck::Missing;
        };
        let host = host.to_ascii_lowercase();
        let (name, port) = match host.rsplit_once(':') {
            Some((name, port)) => (name, port.parse::<u16>().ok()),
            None => (host.as_str(), Some(PORT_WHEN_NONE_IS_NAMED)),
        };
        let names_the_loopback = LOOPBACK_NAMES.contains(&name);
        if names_the_loopback && port == Some(bound_port) {
            HostCheck::Loopback
        } else {
            HostCheck::Foreign
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    NothingSent,
    TimedOut,
    TooLarge,
    Malformed,
}

pub fn read_request(stream: impl Read) -> Result<Request, Unreadable> {
    let mut reader = BufReader::new(stream.take(LONGEST_HEAD + 1));
    let mut head_length = 0;
    let request_line = match next_line(&mut reader, &mut head_length)? {
        Some(line) => line,
        None if head_length == 0 => return Err(Unreadable::NothingSent),
        None => return Err(Unreadable::Malformed),
    };
    let (method, target) = parse_request_line(&request_line)?;
    let mut host = None;
    let mut from_another_site = false;
    let mut header_lines = 0;
    loop {
        let Some(line) = next_line(&mut reader, &mut head_length)? else {
            return Err(Unreadable::Malformed);
        };
        if line.is_empty() {
            break;
        }
        header_lines += 1;
        if header_lines > MOST_HEADER_LINES {
            return Err(Unreadable::TooLarge);
        }
        let (name, value) = parse_header(&line)?;
        if name.eq_ignore_ascii_case(HOST) {
            if host.is_some() {
                return Err(Unreadable::Malformed);
            }
            host = Some(value.to_string());
        }
        if name.eq_ignore_ascii_case(FETCH_SITE) && value.eq_ignore_ascii_case(ANOTHER_SITE) {
            from_another_site = true;
        }
    }
    Ok(Request {
        method,
        target,
        host,
        from_another_site,
    })
}

fn next_line(
    reader: &mut impl BufRead,
    head_length: &mut u64,
) -> Result<Option<String>, Unreadable> {
    let mut bytes = Vec::new();
    let read = reader.read_until(b'\n', &mut bytes).map_err(|error| {
        if matches!(
            error.kind(),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
        ) {
            Unreadable::TimedOut
        } else {
            Unreadable::Malformed
        }
    });
    let read = match read {
        Err(Unreadable::TimedOut) if *head_length == 0 && bytes.is_empty() => {
            return Err(Unreadable::NothingSent);
        }
        other => other?,
    };
    *head_length += read as u64;
    if *head_length > LONGEST_HEAD {
        return Err(Unreadable::TooLarge);
    }
    if read == 0 {
        return Ok(None);
    }
    if bytes.pop() != Some(b'\n') {
        return Err(Unreadable::Malformed);
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| Unreadable::Malformed)
}

fn parse_request_line(line: &str) -> Result<(Method, String), Unreadable> {
    let parts: Vec<&str> = line.split(' ').collect();
    let [method, target, version] = parts.as_slice() else {
        return Err(Unreadable::Malformed);
    };
    let is_a_method = !method.is_empty() && method.bytes().all(|byte| byte.is_ascii_uppercase());
    let is_a_path = target.starts_with('/') && !target.bytes().any(|byte| byte.is_ascii_control());
    if !is_a_method || !is_a_path || !version.starts_with(VERSION_PREFIX) {
        return Err(Unreadable::Malformed);
    }
    Ok((Method::parse(method), (*target).to_string()))
}

fn parse_header(line: &str) -> Result<(&str, &str), Unreadable> {
    let (name, value) = line.split_once(':').ok_or(Unreadable::Malformed)?;
    let is_a_token = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte));
    if !is_a_token {
        return Err(Unreadable::Malformed);
    }
    Ok((name, value.trim_matches([' ', '\t'])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Request, Unreadable> {
        read_request(text.as_bytes())
    }

    struct Silent;

    impl Read for Silent {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::WouldBlock))
        }
    }

    struct StopsAfter(&'static [u8], bool);

    impl Read for StopsAfter {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.1 {
                return Err(io::Error::from(io::ErrorKind::TimedOut));
            }
            self.1 = true;
            let length = self.0.len().min(buffer.len());
            buffer[..length].copy_from_slice(&self.0[..length]);
            Ok(length)
        }
    }

    #[test]
    fn reads_the_method_the_target_and_the_host() {
        let request = read(
            "GET /decisions/D-0001?x=1 HTTP/1.1\r\nHost: 127.0.0.1:7313\r\nAccept: */*\r\n\r\n",
        )
        .unwrap();
        assert_eq!(request.method, Method::Get);
        assert_eq!(request.target, "/decisions/D-0001?x=1");
        assert_eq!(request.path(), "/decisions/D-0001");
        assert_eq!(request.host.as_deref(), Some("127.0.0.1:7313"));
    }

    #[test]
    fn accepts_bare_line_feeds_and_any_case_in_header_names() {
        let request = read("HEAD / HTTP/1.0\nhOsT:localhost:80\n\n").unwrap();
        assert_eq!(request.method, Method::Head);
        assert_eq!(request.host.as_deref(), Some("localhost:80"));
    }

    #[test]
    fn notes_a_request_that_a_browser_sent_from_another_site() {
        for header in ["Sec-Fetch-Site: cross-site", "sec-fetch-site: CROSS-SITE"] {
            let request = read(&format!(
                "GET / HTTP/1.1\r\nHost: localhost:1\r\n{header}\r\n\r\n"
            ))
            .unwrap();
            assert!(request.from_another_site, "{header}");
        }
        for header in [
            "Sec-Fetch-Site: same-origin",
            "Sec-Fetch-Site: same-site",
            "Sec-Fetch-Site: none",
            "X-Other: cross-site",
        ] {
            let request = read(&format!(
                "GET / HTTP/1.1\r\nHost: localhost:1\r\n{header}\r\n\r\n"
            ))
            .unwrap();
            assert!(!request.from_another_site, "{header}");
        }
        let both = read("GET / HTTP/1.1\r\nSec-Fetch-Site: none\r\nSec-Fetch-Site: cross-site\r\nHost: localhost:1\r\n\r\n").unwrap();
        assert!(both.from_another_site);
    }

    #[test]
    fn keeps_a_method_it_does_not_serve_so_that_it_can_be_refused() {
        let request = read("POST / HTTP/1.1\r\nHost: localhost:1\r\n\r\n").unwrap();
        assert_eq!(request.method, Method::Other("POST".to_string()));
    }

    #[test]
    fn refuses_what_is_not_a_request() {
        for text in [
            "GET /\r\n\r\n",
            "GET / HTTP/2\r\n\r\n",
            "GET http://example.com/ HTTP/1.1\r\n\r\n",
            "get / HTTP/1.1\r\n\r\n",
            "GET  / HTTP/1.1\r\n\r\n",
            "GET / HTTP/1.1\r\nno colon\r\n\r\n",
            "GET / HTTP/1.1\r\nBad Name: x\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n",
            "GET / HTTP/1.1\r\nHost: a\r\n",
            "GET /\u{1}x HTTP/1.1\r\n\r\n",
        ] {
            assert_eq!(read(text), Err(Unreadable::Malformed), "{text:?}");
        }
        assert_eq!(
            read_request(&b"GET /\xff HTTP/1.1\r\n\r\n"[..]),
            Err(Unreadable::Malformed)
        );
    }

    #[test]
    fn refuses_a_head_that_is_too_long() {
        let long_target = format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(20_000));
        assert_eq!(read(&long_target), Err(Unreadable::TooLarge));
        let many_headers = format!("GET / HTTP/1.1\r\n{}\r\n", "X-A: b\r\n".repeat(65));
        assert_eq!(read(&many_headers), Err(Unreadable::TooLarge));
        let endless = format!("GET / HTTP/1.1\r\nX-A: {}", "b".repeat(20_000));
        assert_eq!(read(&endless), Err(Unreadable::TooLarge));
    }

    #[test]
    fn tells_a_client_that_sent_nothing_from_one_that_stopped_halfway() {
        assert_eq!(read(""), Err(Unreadable::NothingSent));
        assert_eq!(read_request(Silent), Err(Unreadable::NothingSent));
        assert_eq!(
            read_request(StopsAfter(b"GET / HTTP/1.1\r\nHo", false)),
            Err(Unreadable::TimedOut)
        );
    }

    fn with_host(host: Option<&str>) -> Request {
        Request {
            method: Method::Get,
            target: "/".to_string(),
            host: host.map(str::to_string),
            from_another_site: false,
        }
    }

    #[test]
    fn the_host_must_name_the_loopback_and_the_bound_port() {
        for host in ["127.0.0.1:7313", "localhost:7313", "LocalHost:7313"] {
            assert_eq!(
                with_host(Some(host)).host_check(7313),
                HostCheck::Loopback,
                "{host}"
            );
        }
        for host in [
            "127.0.0.1:7314",
            "127.0.0.1",
            "evil.example:7313",
            "localhost.evil.example:7313",
            "127.0.0.1.nip.io:7313",
            "[::1]:7313",
            "localhost:",
            "",
        ] {
            assert_eq!(
                with_host(Some(host)).host_check(7313),
                HostCheck::Foreign,
                "{host}"
            );
        }
        assert_eq!(with_host(None).host_check(7313), HostCheck::Missing);
        assert_eq!(
            with_host(Some("localhost")).host_check(80),
            HostCheck::Loopback
        );
    }
}
