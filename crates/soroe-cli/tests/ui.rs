#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

struct Repo {
    root: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("soroe-ui-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let repo = Self { root };
        repo.write(
            "docs/scopes/cross-cutting.md",
            "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n",
        );
        repo.write(
            "docs/decisions/D-0001-amounts-in-cents.md",
            "---\nid: D-0001\ntitle: \"Amounts in cents <script>alert('x')</script> & co\"\nstatus: accepted\nscope: cross-cutting\norigin: stated\ndate: 2026-12-21\n---\n\n# D-0001\n\n## Decision\n\nAmounts are integers. <script>alert(\"body\")</script> & more.\n\n## Why\n\nFloats round.\n\n## Check\n\nNone yet.\n",
        );
        repo.write(
            "docs/gates/no-float-money.md",
            "---\nid: no-float-money\ntitle: No float for money\nenforces: [D-0001]\ncommand: cargo test\nproven: never\n---\n\n# no-float-money\n\n## What it checks\n\nIt.\n\n## Proof\n\nNone.\n",
        );
        repo.write(
            "docs/tickets/T-0001-refunds.md",
            "---\nid: T-0001\ntitle: Refunds\nstatus: todo\nscope: cross-cutting\ndate: 2026-12-21\ndecisions: [D-0001]\n---\n\n# T-0001: Refunds\n\n## Goal\n\nRefund a payment.\n\n## Done when\n\n- A refund is written.\n",
        );
        repo
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Served {
    child: Child,
    address: SocketAddr,
}

impl Served {
    fn start(root: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(["ui", "--port", "0", "--root", root.to_str().unwrap()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(stdout).read_line(&mut line);
            let _ = sender.send(line);
        });
        let mut served = Self {
            child,
            address: SocketAddr::from(([127, 0, 0, 1], 0)),
        };
        let line = receiver
            .recv_timeout(PATIENCE)
            .expect("soroe ui printed no address in time");
        let address = line
            .trim()
            .strip_prefix("http://")
            .and_then(|rest| rest.strip_suffix('/'))
            .unwrap_or_else(|| panic!("not an address: {line:?}"));
        served.address = address.parse().unwrap();
        served
    }

    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.address.port())
    }

    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect_timeout(&self.address, PATIENCE).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.set_write_timeout(Some(PATIENCE)).unwrap();
        stream
    }

    fn send(&self, request: &str) -> Answer {
        let mut stream = self.connect();
        stream.write_all(request.as_bytes()).unwrap();
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        Answer::from(String::from_utf8(bytes).unwrap())
    }

    fn get(&self, path: &str) -> Answer {
        self.send(&format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            self.host()
        ))
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Answer {
    status: u16,
    head: String,
    body: String,
}

impl From<String> for Answer {
    fn from(text: String) -> Self {
        let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
        let status = head
            .split(' ')
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or_else(|| panic!("no status in {head:?}"));
        Self {
            status,
            head: head.to_string(),
            body: body.to_string(),
        }
    }
}

impl Answer {
    fn has_header(&self, line: &str) -> bool {
        self.head.lines().any(|header| header == line)
    }
}

#[test]
fn serves_every_page_on_the_loopback_interface_read_only_and_always_fresh() {
    let repo = Repo::new("pages");
    let served = Served::start(repo.path());
    assert!(served.address.ip().is_loopback());

    for (path, heading) in [
        ("/", "<h1>Board</h1>"),
        ("/tickets/T-0001", "<h1>T-0001: Refunds</h1>"),
        ("/decisions", "<h1>Decisions</h1>"),
        (
            "/decisions/D-0001",
            "<h1>D-0001: Amounts in cents &lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt; &amp; co</h1>",
        ),
        ("/gates", "<h1>Gates</h1>"),
        ("/scopes", "<h1>Scopes</h1>"),
        ("/problems", "<h1>Problems</h1>"),
    ] {
        let answer = served.get(path);
        assert_eq!(answer.status, 200, "{path}: {}", answer.head);
        assert!(answer.body.contains(heading), "{path}: {}", answer.body);
        assert!(
            answer.body.contains("<nav aria-label=\"Sections\">"),
            "{path}"
        );
        assert!(!answer.body.contains("<script>"), "{path}");
        for header in [
            "Content-Type: text/html; charset=utf-8",
            "X-Content-Type-Options: nosniff",
            "Referrer-Policy: no-referrer",
            "Cache-Control: no-store",
            "Cross-Origin-Resource-Policy: same-origin",
            "Content-Security-Policy: default-src 'none'; style-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
        ] {
            assert!(
                answer.has_header(header),
                "{path} lacks {header}: {}",
                answer.head
            );
        }
    }
    let decision = served.get("/decisions/D-0001");
    assert!(decision.body.contains(
        "Amounts are integers. &lt;script&gt;alert(&quot;body&quot;)&lt;/script&gt; &amp; more."
    ));
    assert!(served.get("/gates").body.contains("Never proven"));

    let stylesheet = served.get("/style.css");
    assert_eq!(stylesheet.status, 200);
    assert!(stylesheet.has_header("Content-Type: text/css; charset=utf-8"));
    assert!(stylesheet.body.contains("prefers-color-scheme: dark"));

    let unknown = served.get("/nowhere");
    assert_eq!(unknown.status, 404);
    assert!(unknown.body.contains("<nav aria-label=\"Sections\">"));

    let post = served.send(&format!(
        "POST / HTTP/1.1\r\nHost: {}\r\nContent-Length: 4\r\n\r\nbody",
        served.host()
    ));
    assert_eq!(post.status, 405);
    assert!(post.has_header("Allow: GET, HEAD"), "{}", post.head);

    let head = served.send(&format!(
        "HEAD / HTTP/1.1\r\nHost: {}\r\n\r\n",
        served.host()
    ));
    assert_eq!(head.status, 200);
    assert!(head.body.is_empty());

    let foreign = served.send(&format!(
        "GET / HTTP/1.1\r\nHost: attacker.example:{}\r\n\r\n",
        served.address.port()
    ));
    assert_eq!(foreign.status, 421);
    assert!(!foreign.body.contains("Refunds"));
    let missing_host = served.send("GET / HTTP/1.1\r\n\r\n");
    assert_eq!(missing_host.status, 400);

    let from_another_site = served.send(&format!(
        "GET / HTTP/1.1\r\nHost: {}\r\nSec-Fetch-Site: cross-site\r\n\r\n",
        served.host()
    ));
    assert_eq!(from_another_site.status, 403);
    assert!(!from_another_site.body.contains("Refunds"));
    assert!(
        from_another_site.has_header("Cross-Origin-Resource-Policy: same-origin"),
        "{}",
        from_another_site.head
    );
    assert!(from_another_site.has_header("X-Content-Type-Options: nosniff"));
    let from_the_page_itself = served.send(&format!(
        "GET / HTTP/1.1\r\nHost: {}\r\nSec-Fetch-Site: same-origin\r\n\r\n",
        served.host()
    ));
    assert_eq!(from_the_page_itself.status, 200);

    repo.write(
        "docs/tickets/T-0001-refunds.md",
        "---\nid: T-0001\ntitle: Refunds in cents\nstatus: done\nscope: cross-cutting\ndate: 2026-12-21\n---\n\n# T-0001: Refunds\n\n## Goal\n\nRefund a payment.\n\n## Done when\n\n- A refund is written.\n",
    );
    let changed = served.get("/tickets/T-0001");
    assert!(changed.body.contains("<h1>T-0001: Refunds in cents</h1>"));
    assert!(changed.body.contains("Done"));

    repo.write("docs/decisions/notes.txt", "not knowledge");
    let broken = served.get("/decisions");
    assert_eq!(broken.status, 200);
    assert!(broken.body.contains("The knowledge has 1 problem."));
    assert!(
        served
            .get("/problems")
            .body
            .contains("docs/decisions/notes.txt:1")
    );
}

#[test]
fn a_client_that_sends_nothing_does_not_stop_the_others_and_is_let_go() {
    let repo = Repo::new("silent");
    let served = Served::start(repo.path());
    let started = Instant::now();
    let mut silent = served.connect();

    let answer = served.get("/gates");
    assert_eq!(answer.status, 200);

    let mut bytes = Vec::new();
    let read = silent.read_to_end(&mut bytes);
    assert!(read.is_ok(), "{read:?}");
    assert!(bytes.is_empty(), "{}", String::from_utf8_lossy(&bytes));
    assert!(started.elapsed() < PATIENCE);

    let mut halfway = served.connect();
    halfway.write_all(b"GET / HTTP/1.1\r\nHo").unwrap();
    let mut bytes = Vec::new();
    halfway.read_to_end(&mut bytes).unwrap();
    assert!(String::from_utf8_lossy(&bytes).starts_with("HTTP/1.1 408 "));
    let _ = halfway.shutdown(Shutdown::Both);

    let too_long = served.send(&format!(
        "GET /{} HTTP/1.1\r\nHost: {}\r\n\r\n",
        "a".repeat(20_000),
        served.host()
    ));
    assert_eq!(too_long.status, 431);
    let garbage = served.send("\u{1}\u{2} nonsense\r\n\r\n");
    assert_eq!(garbage.status, 400);

    assert_eq!(served.get("/").status, 200);
}

const MOST_CONNECTIONS_AT_ONCE: usize = 32;
const TIME_TO_SEND_THE_HEAD: Duration = Duration::from_secs(5);
const LET_GO_WITHIN: Duration = Duration::from_secs(7);
const ONE_BYTE_EVERY: Duration = Duration::from_secs(1);
const MOST_BYTES_A_SLOW_CLIENT_TRIES: usize = 15;

fn trickle_until_let_go(
    mut stream: TcpStream,
    request: Vec<u8>,
    started: Instant,
) -> (Duration, TcpStream) {
    stream.set_read_timeout(Some(ONE_BYTE_EVERY)).unwrap();
    stream.set_write_timeout(Some(ONE_BYTE_EVERY)).unwrap();
    let mut answer = [0; 512];
    for byte in request.iter().take(MOST_BYTES_A_SLOW_CLIENT_TRIES) {
        if stream.write_all(&[*byte]).is_err() {
            return (started.elapsed(), stream);
        }
        loop {
            match stream.read(&mut answer) {
                Ok(0) => return (started.elapsed(), stream),
                Ok(_) => continue,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(_) => return (started.elapsed(), stream),
            }
        }
    }
    panic!(
        "the server still held a client that sent one byte a second after {:?}",
        started.elapsed()
    );
}

#[test]
fn a_client_that_sends_one_byte_a_second_is_let_go_and_does_not_block_the_others() {
    let repo = Repo::new("trickle");
    let served = Served::start(repo.path());
    let request = format!(
        "GET / HTTP/1.1\r\nHost: {}\r\nX-Padding: {}\r\n\r\n",
        served.host(),
        "p".repeat(64)
    )
    .into_bytes();
    let started = Instant::now();
    let slow_clients: Vec<_> = (0..MOST_CONNECTIONS_AT_ONCE)
        .map(|_| {
            let stream = served.connect();
            let request = request.clone();
            thread::spawn(move || trickle_until_let_go(stream, request, started))
        })
        .collect();
    let let_go: Vec<(Duration, TcpStream)> = slow_clients
        .into_iter()
        .map(|client| client.join().unwrap())
        .collect();
    for (elapsed, _) in &let_go {
        assert!(
            *elapsed >= TIME_TO_SEND_THE_HEAD - Duration::from_millis(500),
            "{elapsed:?}"
        );
        assert!(*elapsed < LET_GO_WITHIN, "{elapsed:?}");
    }
    if let Some(wait) = LET_GO_WITHIN.checked_sub(started.elapsed()) {
        thread::sleep(wait);
    }
    let answer = served.get("/gates");
    assert_eq!(answer.status, 200, "{}", answer.head);
    assert!(answer.body.contains("<h1>Gates</h1>"));
    drop(let_go);
}

#[test]
fn refuses_a_port_that_is_not_a_number() {
    let output = Command::new(env!("CARGO_BIN_EXE_soroe"))
        .args(["ui", "--port", "http"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("`http` is not a port"));
}
