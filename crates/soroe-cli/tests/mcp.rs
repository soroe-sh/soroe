#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

const MODERN: &str = "2026-07-28";
const PATIENCE: Duration = Duration::from_secs(20);

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("soroe-mcp-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let scratch = Self { root };
        scratch.write(
            "docs/scopes/cross-cutting.md",
            "---\nid: cross-cutting\ntitle: Cross-cutting\nowners: [ana]\npaths: [\"**\"]\n---\n",
        );
        scratch.write(
            "docs/scopes/billing.md",
            "---\nid: billing\ntitle: Billing\nowners: [karim]\npaths: [\"billing/**\"]\ninherits: cross-cutting\n---\n",
        );
        scratch.write(
            "docs/decisions/D-0001-one-write-path.md",
            "---\nid: D-0001\ntitle: One write path\nstatus: accepted\nscope: cross-cutting\norigin: stated\ndate: 2026-12-20\n---\n\n# D-0001: One write path\n\n## Decision\n\nEvery surface goes through the core.\n\n## Why\n\nThe rules live in one place.\n\n## Check\n\nThe gate `layering`.\n",
        );
        scratch.write(
            "docs/decisions/D-0002-amounts-in-cents.md",
            "---\nid: D-0002\ntitle: Amounts in cents\nstatus: proposed\nscope: billing\norigin: inferred\ndate: 2026-12-21\n---\n\n## Decision\n\nAmounts are integers of cents.\n\n## Why\n\nFloats round.\n\n## Check\n\nNone yet.\n",
        );
        fs::create_dir_all(scratch.root.join("docs/gates")).unwrap();
        scratch.write(
            "docs/tickets/T-0001-refund-in-cents.md",
            "---\nid: T-0001\ntitle: Refund in cents\nstatus: todo\nscope: billing\ndate: 2026-12-21\ndecisions: [D-0002]\n---\n\n## Goal\n\nText.\n\n## Done when\n\n- Text.\n",
        );
        scratch
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn serve(&self, lines: &[String]) -> Session {
        let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(["mcp", "--root", self.root.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        let writer = thread::spawn(move || input.write_all(text.as_bytes()).unwrap());
        let output = child.wait_with_output().unwrap();
        writer.join().unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        Session {
            exit_code: output.status.code(),
            answers: stdout
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect(),
            diagnostics: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Session {
    exit_code: Option<i32>,
    answers: Vec<Value>,
    diagnostics: String,
}

impl Session {
    fn answer_to(&self, id: u64) -> &Value {
        self.answers
            .iter()
            .find(|answer| answer["id"] == json!(id))
            .unwrap_or_else(|| panic!("no answer to {id} in {:#?}", self.answers))
    }
}

fn modern_meta(version: &str) -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" }
    })
}

fn modern(id: u64, method: &str, params: Value) -> String {
    let mut params = params;
    params["_meta"] = modern_meta(MODERN);
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string()
}

fn call(id: u64, tool: &str, arguments: Value) -> String {
    modern(
        id,
        "tools/call",
        json!({ "name": tool, "arguments": arguments }),
    )
}

fn text_of(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

#[test]
fn a_modern_session_is_answered_request_by_request() {
    let scratch = Scratch::new("modern");
    let mut unsupported = modern(9, "tools/list", json!({}));
    unsupported = unsupported.replace(MODERN, "1900-01-01");
    let session = scratch.serve(&[
        modern(1, "server/discover", json!({})),
        modern(2, "tools/list", json!({})),
        call(
            3,
            "context_of_paths",
            json!({ "paths": ["billing/refund.rs"] }),
        ),
        call(4, "read_decision", json!({ "id": "D-0002" })),
        call(5, "list_tickets", json!({ "status": "todo" })),
        call(6, "check_knowledge", json!({})),
        call(7, "context_of_paths", json!({ "paths": ["../outside"] })),
        call(8, "delete_everything", json!({})),
        unsupported,
        "{\"jsonrpc\":\"2.0\",\"id\":10,".to_string(),
        modern(11, "ping", json!({})),
        call(12, "read_decision", json!({ "id": "D-0404" })),
    ]);

    assert_eq!(session.exit_code, Some(0), "{}", session.diagnostics);
    assert_eq!(session.answers.len(), 12);
    for answer in &session.answers {
        assert_eq!(answer["jsonrpc"], "2.0");
    }

    let discover = &session.answer_to(1)["result"];
    assert_eq!(discover["resultType"], "complete");
    assert_eq!(
        discover["supportedVersions"],
        json!(["2026-07-28", "2025-11-25", "2025-06-18"])
    );
    assert_eq!(discover["capabilities"], json!({ "tools": {} }));
    assert_eq!(discover["cacheScope"], "public");
    assert!(discover["ttlMs"].as_u64().is_some());
    assert_eq!(
        discover["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "soroe"
    );

    let list = &session.answer_to(2)["result"];
    assert_eq!(list["resultType"], "complete");
    assert!(list["ttlMs"].as_u64().is_some());
    let names: Vec<&str> = list["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "context_of_paths",
            "read_decision",
            "list_tickets",
            "check_knowledge"
        ]
    );
    for tool in list["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert!(!tool["description"].as_str().unwrap().is_empty());
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(true));
    }

    let context = &session.answer_to(3)["result"];
    assert_eq!(context["isError"], json!(false));
    assert_eq!(
        text_of(context),
        "billing/refund.rs\n  scope billing  Billing\n    D-0002  proposed  Amounts in cents\n  scope cross-cutting  Cross-cutting\n    D-0001  accepted  One write path\n\nA decision listed here is in force: follow it. Read one in full with `read_decision`."
    );
    assert_eq!(
        context["structuredContent"]["contexts"][0]["scopes"][1]["id"],
        "cross-cutting"
    );

    let decision = &session.answer_to(4)["result"];
    assert_eq!(decision["isError"], json!(false));
    assert!(
        text_of(decision).starts_with(
            "D-0002: Amounts in cents\nStatus: proposed (in force). Scope: billing. Origin: inferred. Date: 2026-12-21.\n"
        ),
        "{}",
        text_of(decision)
    );
    assert_eq!(
        decision["structuredContent"]["decision"],
        "Amounts are integers of cents."
    );
    assert_eq!(decision["structuredContent"]["why"], "Floats round.");

    let tickets = &session.answer_to(5)["result"];
    assert_eq!(
        text_of(tickets),
        "To do (todo, 1)\n  T-0001  Refund in cents\n"
    );
    assert_eq!(
        tickets["structuredContent"]["statuses"][0]["tickets"][0]["decisions"],
        json!(["D-0002"])
    );

    let check = &session.answer_to(6)["result"];
    assert_eq!(check["isError"], json!(false));
    assert!(text_of(check).starts_with("No problem: 2 decisions, 2 scopes, 0 gates, 1 ticket."));

    let outside = &session.answer_to(7)["result"];
    assert_eq!(outside["isError"], json!(true));
    assert!(text_of(outside).contains("it leaves the repository through `..`"));

    let unknown_tool = &session.answer_to(8)["error"];
    assert_eq!(unknown_tool["code"], json!(-32602));
    assert_eq!(unknown_tool["message"], "Unknown tool: delete_everything");

    let version = &session.answer_to(9)["error"];
    assert_eq!(version["code"], json!(-32022));
    assert_eq!(version["data"]["requested"], "1900-01-01");
    assert_eq!(version["data"]["supported"][0], MODERN);

    let malformed = session
        .answers
        .iter()
        .find(|answer| answer.get("id").is_none())
        .unwrap();
    assert_eq!(malformed["error"]["code"], json!(-32700));

    assert_eq!(session.answer_to(11)["error"]["code"], json!(-32601));

    let missing = &session.answer_to(12)["result"];
    assert_eq!(missing["isError"], json!(true));
    assert!(text_of(missing).starts_with("There is no decision D-0404"));

    assert!(
        session.diagnostics.contains("line 10: Parse error"),
        "{}",
        session.diagnostics
    );
}

#[test]
fn a_legacy_session_opens_with_a_handshake() {
    let scratch = Scratch::new("legacy");
    let session = scratch.serve(&[
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "test", "version": "1" }
        }})
        .to_string(),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {
            "name": "read_decision", "arguments": { "id": "D-0001" }
        }})
        .to_string(),
    ]);

    assert_eq!(session.exit_code, Some(0), "{}", session.diagnostics);
    assert_eq!(session.answers.len(), 4, "the notification gets no answer");

    let initialized = &session.answer_to(1)["result"];
    assert_eq!(initialized["protocolVersion"], "2025-11-25");
    assert_eq!(initialized["capabilities"], json!({ "tools": {} }));
    assert_eq!(initialized["serverInfo"]["name"], "soroe");
    assert!(initialized["instructions"].is_string());

    assert_eq!(session.answer_to(2)["result"], json!({}));

    let list = &session.answer_to(3)["result"];
    assert_eq!(list["tools"].as_array().unwrap().len(), 4);
    assert_eq!(list.get("resultType"), None);
    assert_eq!(list.get("ttlMs"), None);

    let decision = &session.answer_to(4)["result"];
    assert_eq!(decision.get("resultType"), None);
    assert_eq!(decision["isError"], json!(false));
    assert!(text_of(decision).contains("## Why\n\nThe rules live in one place.\n"));
    assert_eq!(decision["structuredContent"]["id"], "D-0001");
}

#[test]
fn a_broken_repository_reaches_the_agent_as_a_tool_error() {
    let scratch = Scratch::new("broken");
    scratch.write("docs/decisions/notes.txt", "not a decision\n");
    let session = scratch.serve(&[
        call(1, "context_of_paths", json!({ "paths": ["README.md"] })),
        call(2, "check_knowledge", json!({})),
    ]);
    for id in [1, 2] {
        let result = &session.answer_to(id)["result"];
        assert_eq!(result["isError"], json!(true));
        assert!(
            text_of(result).contains(
                "docs/decisions/notes.txt:1: only Markdown knowledge files belong in this directory"
            ),
            "{}",
            text_of(result)
        );
    }
}

#[test]
fn nothing_but_protocol_messages_reaches_standard_output() {
    let scratch = Scratch::new("quiet");
    let session = scratch.serve(&["".to_string(), "garbage".to_string()]);
    assert_eq!(session.exit_code, Some(0));
    assert_eq!(session.answers.len(), 1);
    assert_eq!(session.answers[0]["error"]["code"], json!(-32700));
}

struct OpenSession {
    child: Child,
    input: ChildStdin,
    lines: Receiver<String>,
}

impl OpenSession {
    fn start(scratch: &Scratch) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_soroe"))
            .args(["mcp", "--root", scratch.root.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = child.stdout.take().unwrap();
        let (sender, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            input,
            lines,
        }
    }

    fn ask(&mut self, line: &str) -> Value {
        writeln!(self.input, "{line}").unwrap();
        self.input.flush().unwrap();
        match self.lines.recv_timeout(PATIENCE) {
            Ok(answer) => serde_json::from_str(&answer).unwrap(),
            Err(RecvTimeoutError::Timeout) => {
                panic!("no answer within {PATIENCE:?} while standard input was open")
            }
            Err(RecvTimeoutError::Disconnected) => {
                panic!("the server closed standard output without an answer")
            }
        }
    }
}

impl Drop for OpenSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn an_answer_arrives_before_standard_input_closes_and_each_call_reads_the_files_again() {
    let scratch = Scratch::new("open");
    let mut session = OpenSession::start(&scratch);

    let first = session.ask(&call(1, "read_decision", json!({ "id": "D-0001" })));
    assert_eq!(first["id"], json!(1));
    assert_eq!(first["result"]["isError"], json!(false));
    assert!(text_of(&first["result"]).contains("Every surface goes through the core."));

    scratch.write(
        "docs/decisions/D-0001-one-write-path.md",
        "---\nid: D-0001\ntitle: One write path\nstatus: accepted\nscope: cross-cutting\norigin: stated\ndate: 2026-12-20\n---\n\n# D-0001: One write path\n\n## Decision\n\nEvery surface goes through the changed core.\n\n## Why\n\nThe rules live in one place.\n\n## Check\n\nThe gate `layering`.\n",
    );

    let second = session.ask(&call(2, "read_decision", json!({ "id": "D-0001" })));
    assert_eq!(second["id"], json!(2));
    assert_eq!(second["result"]["isError"], json!(false));
    assert!(text_of(&second["result"]).contains("Every surface goes through the changed core."));
}
