use std::io::{self, Read};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use soroe_core::application::KnowledgeSource;

use crate::http::{
    BoundedStream, Deadline, HostCheck, Method, Request, Response, Status, Unreadable, read_request,
};
use crate::site::Site;

pub const DEFAULT_PORT: u16 = 7313;
const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
const TIME_TO_SEND_THE_HEAD: Duration = Duration::from_secs(5);
const TIME_TO_TAKE_THE_ANSWER: Duration = Duration::from_secs(10);
const TIME_TO_DRAIN: Duration = Duration::from_millis(500);
const LONGEST_DRAIN: u64 = 64 * 1024;
const MOST_CONNECTIONS_AT_ONCE: usize = 32;
const PAUSE_AFTER_A_FAILED_ACCEPT: Duration = Duration::from_millis(50);
const ALLOWED_METHODS: &str = "GET, HEAD";

pub struct LocalServer {
    listener: TcpListener,
    address: SocketAddr,
}

impl LocalServer {
    pub fn bind(port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind((LOOPBACK, port))?;
        let address = listener.local_addr()?;
        Ok(Self { listener, address })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn url(&self) -> String {
        format!("http://{}/", self.address)
    }

    pub fn serve<S: KnowledgeSource + Sync>(&self, source: &S) -> ! {
        let site = Site::over(source);
        let open = AtomicUsize::new(0);
        thread::scope(|scope| {
            loop {
                let (stream, accepted) = match self.listener.accept() {
                    Ok((stream, _)) => (stream, Instant::now()),
                    Err(error) => {
                        eprintln!("soroe ui: cannot accept a connection: {error}");
                        thread::sleep(PAUSE_AFTER_A_FAILED_ACCEPT);
                        continue;
                    }
                };
                let Some(slot) = Slot::take(&open) else {
                    let _ = stream.shutdown(Shutdown::Both);
                    continue;
                };
                let site = &site;
                let port = self.address.port();
                let spawned = thread::Builder::new()
                    .name("soroe-ui-connection".to_string())
                    .spawn_scoped(scope, move || {
                        let _slot = slot;
                        exchange(stream, accepted, site, port);
                    });
                if let Err(error) = spawned {
                    eprintln!("soroe ui: cannot start a thread for a connection: {error}");
                }
            }
        })
    }
}

struct Slot<'a>(&'a AtomicUsize);

impl<'a> Slot<'a> {
    fn take(open: &'a AtomicUsize) -> Option<Self> {
        let previous = open.fetch_add(1, Ordering::SeqCst);
        if previous >= MOST_CONNECTIONS_AT_ONCE {
            open.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        Some(Self(open))
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn exchange<S: KnowledgeSource>(
    stream: TcpStream,
    accepted: Instant,
    site: &Site<'_, S>,
    port: u16,
) {
    let head_deadline = Deadline::after(accepted, TIME_TO_SEND_THE_HEAD);
    let (response, with_body) = match read_request(BoundedStream::until(&stream, head_deadline)) {
        Ok(request) => answer(&request, site, port),
        Err(Unreadable::NothingSent) => {
            let _ = stream.shutdown(Shutdown::Both);
            return;
        }
        Err(unreadable) => (refusal(unreadable), true),
    };
    let answer_deadline = Deadline::from_now(TIME_TO_TAKE_THE_ANSWER);
    if response
        .write_to(BoundedStream::until(&stream, answer_deadline), with_body)
        .is_ok()
    {
        let _ = stream.shutdown(Shutdown::Write);
        drain(&stream);
    }
}

pub fn answer<S: KnowledgeSource>(
    request: &Request,
    site: &Site<'_, S>,
    port: u16,
) -> (Response, bool) {
    let with_body = request.method != Method::Head;
    match request.host_check(port) {
        HostCheck::Loopback => {}
        HostCheck::Missing => {
            return (
                Response::plain(Status::BadRequest, "A request must name its host."),
                with_body,
            );
        }
        HostCheck::Foreign => {
            return (
                Response::plain(
                    Status::MisdirectedRequest,
                    "This server answers only requests addressed to 127.0.0.1 or localhost with its own port.",
                ),
                with_body,
            );
        }
    }
    if request.from_another_site {
        return (
            Response::plain(
                Status::Forbidden,
                "This page does not answer a request that a browser sent from another website. Reloading repeats the refusal: type the address in the address bar or open it from a bookmark.",
            ),
            with_body,
        );
    }
    match &request.method {
        Method::Get | Method::Head => (site.answer(request.path()), with_body),
        Method::Other(_) => (
            Response::plain(
                Status::MethodNotAllowed,
                "This page is read-only: it answers GET and HEAD only.",
            )
            .with_header("Allow", ALLOWED_METHODS),
            with_body,
        ),
    }
}

fn refusal(unreadable: Unreadable) -> Response {
    match unreadable {
        Unreadable::TimedOut => Response::plain(
            Status::RequestTimeout,
            "The request did not arrive in time.",
        ),
        Unreadable::TooLarge => Response::plain(
            Status::HeadersTooLarge,
            "The request is longer than this server reads.",
        ),
        Unreadable::NothingSent | Unreadable::Malformed => {
            Response::plain(Status::BadRequest, "The request cannot be read.")
        }
    }
}

fn drain(stream: &TcpStream) {
    let bounded = BoundedStream::until(stream, Deadline::from_now(TIME_TO_DRAIN));
    let _ = io::copy(&mut bounded.take(LONGEST_DRAIN), &mut io::sink());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::in_memory::{InMemory, sound_reading};

    fn request(method: Method, host: Option<&str>) -> Request {
        Request {
            method,
            target: "/gates?x".to_string(),
            host: host.map(str::to_string),
            from_another_site: false,
        }
    }

    #[test]
    fn binds_the_loopback_interface_only() {
        let server = LocalServer::bind(0).unwrap();
        assert!(server.address().ip().is_loopback());
        assert_ne!(server.address().port(), 0);
        assert_eq!(
            server.url(),
            format!("http://127.0.0.1:{}/", server.address().port())
        );
    }

    #[test]
    fn get_and_head_are_served_and_head_without_a_body() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        let (got, with_body) = answer(&request(Method::Get, Some("localhost:9")), &site, 9);
        assert_eq!(got.status, Status::Ok);
        assert!(with_body);
        let (headed, with_body) = answer(&request(Method::Head, Some("127.0.0.1:9")), &site, 9);
        assert_eq!(headed, got);
        assert!(!with_body);
    }

    #[test]
    fn any_other_method_is_refused_with_the_methods_allowed() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        for method in ["POST", "PUT", "DELETE", "OPTIONS", "PATCH"] {
            let (response, _) = answer(
                &request(Method::Other(method.to_string()), Some("localhost:9")),
                &site,
                9,
            );
            assert_eq!(response.status, Status::MethodNotAllowed, "{method}");
            assert_eq!(response.extra_headers, [("Allow", "GET, HEAD")]);
        }
    }

    #[test]
    fn a_foreign_or_missing_host_is_refused_before_anything_is_read() {
        let site = Site::over(&crate::views::in_memory::Unplugged);
        let (foreign, _) = answer(&request(Method::Get, Some("evil.example:9")), &site, 9);
        assert_eq!(foreign.status, Status::MisdirectedRequest);
        let (wrong_port, _) = answer(&request(Method::Get, Some("localhost:10")), &site, 9);
        assert_eq!(wrong_port.status, Status::MisdirectedRequest);
        let (missing, _) = answer(&request(Method::Get, None), &site, 9);
        assert_eq!(missing.status, Status::BadRequest);
        let (post, _) = answer(
            &request(Method::Other("POST".to_string()), Some("evil.example:9")),
            &site,
            9,
        );
        assert_eq!(post.status, Status::MisdirectedRequest);
    }

    #[test]
    fn a_request_sent_from_another_site_is_refused() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        let mut from_elsewhere = request(Method::Get, Some("localhost:9"));
        from_elsewhere.from_another_site = true;
        let (refused, with_body) = answer(&from_elsewhere, &site, 9);
        assert_eq!(refused.status, Status::Forbidden);
        assert!(with_body);
        assert!(!String::from_utf8_lossy(&refused.body).contains("Board"));
        let mut posted = request(Method::Other("POST".to_string()), Some("localhost:9"));
        posted.from_another_site = true;
        assert_eq!(answer(&posted, &site, 9).0.status, Status::Forbidden);
    }

    #[test]
    fn a_refusal_that_answers_head_carries_no_body() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        let mut cross_site = request(Method::Head, Some("localhost:9"));
        cross_site.from_another_site = true;
        let cases = [
            (
                request(Method::Head, Some("evil.example:9")),
                Status::MisdirectedRequest,
            ),
            (request(Method::Head, None), Status::BadRequest),
            (cross_site, Status::Forbidden),
        ];
        for (head, status) in cases {
            let (response, with_body) = answer(&head, &site, 9);
            assert_eq!(response.status, status);
            assert!(!with_body, "{status:?}");
        }
        let (refused, with_body) = answer(&request(Method::Get, None), &site, 9);
        assert_eq!(refused.status, Status::BadRequest);
        assert!(with_body);
        let (_, with_body) = answer(
            &request(Method::Other("POST".to_string()), Some("localhost:9")),
            &site,
            9,
        );
        assert!(with_body);
    }

    #[test]
    fn a_cross_site_refusal_says_how_to_recover() {
        let source = InMemory(sound_reading());
        let site = Site::over(&source);
        let mut from_elsewhere = request(Method::Get, Some("localhost:9"));
        from_elsewhere.from_another_site = true;
        let (refused, _) = answer(&from_elsewhere, &site, 9);
        let body = String::from_utf8_lossy(&refused.body).into_owned();
        assert!(body.contains("type the address"));
        assert!(body.contains("bookmark"));
    }

    #[test]
    fn a_request_that_cannot_be_read_gets_the_status_that_says_why() {
        assert_eq!(refusal(Unreadable::TimedOut).status, Status::RequestTimeout);
        assert_eq!(
            refusal(Unreadable::TooLarge).status,
            Status::HeadersTooLarge
        );
        assert_eq!(refusal(Unreadable::Malformed).status, Status::BadRequest);
    }
}
