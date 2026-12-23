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
            "check_knowledge",
            "open_ticket",
            "change_ticket_status"
        ]
    );
    for tool in list["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object");
        assert!(!tool["description"].as_str().unwrap().is_empty());
        let writes = matches!(
            tool["name"].as_str().unwrap(),
            "open_ticket" | "change_ticket_status"
        );
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(!writes));
        assert_eq!(tool["annotations"]["openWorldHint"], json!(false));
        assert_eq!(tool["annotations"].get("destructiveHint").is_some(), writes);
        assert_eq!(tool["annotations"].get("idempotentHint").is_some(), writes);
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
    assert_eq!(list["tools"].as_array().unwrap().len(), 6);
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

#[derive(Clone, Copy)]
enum Era {
    Modern,
    Legacy,
}

struct Client {
    session: OpenSession,
    era: Era,
    next_id: u64,
}

impl Client {
    fn connect(scratch: &Scratch, era: Era) -> Self {
        let mut client = Self {
            session: OpenSession::start(scratch),
            era,
            next_id: 1,
        };
        if let Era::Legacy = era {
            let initialized = client.session.ask(
                &json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1" }
                }})
                .to_string(),
            );
            assert_eq!(initialized["result"]["protocolVersion"], "2025-11-25");
            writeln!(
                client.session.input,
                "{}",
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
            )
            .unwrap();
        }
        client
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let line = match self.era {
            Era::Modern => call(id, name, arguments),
            Era::Legacy => json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
                "name": name, "arguments": arguments
            }})
            .to_string(),
        };
        let answer = self.session.ask(&line);
        assert_eq!(answer["id"], json!(id));
        answer["result"].clone()
    }
}

const NEW_TICKET: [(&str, &str); 4] = [
    ("--title", "Export the ledger"),
    ("--scope", "billing"),
    ("--goal", "Export it every night."),
    ("--done-when", "The export runs."),
];

fn new_ticket_arguments() -> Value {
    json!({
        "title": "Export the ledger",
        "scope": "billing",
        "goal": "Export it every night.",
        "done_when": ["The export runs.", "It is checked."],
        "decisions": ["D-0002"],
        "after": ["T-0001"]
    })
}

fn the_command_line(scratch: &Scratch, words: &[&str]) {
    let output = Command::new(env!("CARGO_BIN_EXE_soroe"))
        .args(words)
        .args(["--root", scratch.root.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn tickets_on_disk(scratch: &Scratch) -> Files {
    let mut files: Files = fs::read_dir(scratch.root.join("docs/tickets"))
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (
                path.file_name().unwrap().to_string_lossy().to_string(),
                fs::read_to_string(&path).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

type Files = Vec<(String, String)>;

fn an_agent_works_on_a_ticket(era: Era, name: &str) -> (Files, Files) {
    let scratch = Scratch::new(name);
    let mut client = Client::connect(&scratch, era);

    let opened = client.tool("open_ticket", new_ticket_arguments());
    assert_eq!(opened["isError"], json!(false), "{opened}");
    assert!(text_of(&opened).starts_with("T-0002 created in "));
    assert_eq!(opened["structuredContent"]["id"], "T-0002");
    assert_eq!(opened["structuredContent"]["status"], "todo");

    let check = client.tool("check_knowledge", json!({}));
    assert_eq!(check["isError"], json!(false), "{}", text_of(&check));
    assert!(text_of(&check).starts_with("No problem: 2 decisions, 2 scopes, 0 gates, 2 tickets."));

    let listed = client.tool("list_tickets", json!({ "status": "todo" }));
    assert!(text_of(&listed).contains("T-0002  Export the ledger"));

    let started = client.tool(
        "change_ticket_status",
        json!({ "ticket": "T-0002", "status": "in-progress" }),
    );
    assert_eq!(started["isError"], json!(false), "{started}");
    assert!(text_of(&started).starts_with("T-0002 is now in-progress in "));
    assert_eq!(started["structuredContent"]["changed"], json!(true));

    let again = client.tool(
        "change_ticket_status",
        json!({ "ticket": "T-0002", "status": "in-progress" }),
    );
    assert_eq!(again["isError"], json!(false));
    assert_eq!(
        text_of(&again),
        "T-0002 is already in-progress, nothing was written"
    );

    let before = tickets_on_disk(&scratch);
    let refused = client.tool(
        "change_ticket_status",
        json!({ "ticket": "T-0002", "status": "abandoned" }),
    );
    assert_eq!(refused["isError"], json!(true));
    assert_eq!(
        text_of(&refused),
        "Refused, nothing was written: a ticket is abandoned with its reason, so that the discarded option is kept"
    );
    assert_eq!(tickets_on_disk(&scratch), before);

    let abandoned = client.tool(
        "change_ticket_status",
        json!({ "ticket": "T-0002", "status": "abandoned", "reason": "The export is not needed." }),
    );
    assert_eq!(abandoned["isError"], json!(false), "{abandoned}");
    let after_abandoning = tickets_on_disk(&scratch);
    assert!(
        after_abandoning
            .iter()
            .any(|(_, text)| text.contains("## Why abandoned\n\nThe export is not needed."))
    );

    let check = client.tool("check_knowledge", json!({}));
    assert_eq!(check["isError"], json!(false), "{}", text_of(&check));
    assert!(text_of(&check).starts_with("No problem: 2 decisions, 2 scopes, 0 gates, 2 tickets."));

    let leaving = client.tool(
        "change_ticket_status",
        json!({ "ticket": "T-0002", "status": "todo" }),
    );
    assert_eq!(leaving["isError"], json!(true));
    assert!(text_of(&leaving).contains("an abandoned ticket stays abandoned"));
    assert_eq!(tickets_on_disk(&scratch), after_abandoning);

    let refusals = [
        (
            "open_ticket",
            json!({ "title": "T", "scope": "billing", "goal": "# Heading", "done_when": ["C."] }),
            "starts with `#`",
        ),
        (
            "open_ticket",
            json!({ "title": "T", "scope": "billing", "goal": "```rust", "done_when": ["C."] }),
            "starts with a code fence",
        ),
        (
            "open_ticket",
            json!({ "title": "T", "scope": "billing", "goal": "G.", "done_when": ["<!-- x"] }),
            "holds `<!--`",
        ),
        (
            "open_ticket",
            json!({ "title": "Storage: \"one\" repository", "scope": "billing", "goal": "G.", "done_when": ["C."] }),
            "Refused, nothing was written: ",
        ),
        (
            "open_ticket",
            json!({ "title": "T", "scope": "nowhere", "goal": "G.", "done_when": ["C."] }),
            "`nowhere` is not a scope",
        ),
        (
            "open_ticket",
            json!({ "title": "T", "scope": "billing", "goal": "G.", "done_when": ["C."], "decisions": ["D-0404"] }),
            "D-0404",
        ),
        (
            "open_ticket",
            json!({ "title": "T", "scope": "billing", "goal": "G.", "done_when": ["C."], "after": ["T-0404"] }),
            "T-0404",
        ),
        (
            "change_ticket_status",
            json!({ "ticket": "T-0404", "status": "done" }),
            "there is no ticket T-0404",
        ),
        (
            "change_ticket_status",
            json!({ "ticket": "T-0001", "status": "done", "reason": "Because." }),
            "a reason is kept only when a ticket is abandoned, not when it is done",
        ),
        (
            "change_ticket_status",
            json!({ "ticket": "T-0001", "status": "doing" }),
            "unknown status `doing`: use todo, in-progress, needs-human, done or abandoned",
        ),
        (
            "change_ticket_status",
            json!({ "ticket": "1", "status": "done" }),
            "`1` is not a ticket id: write `T-0000`",
        ),
        (
            "change_ticket_status",
            json!({ "ticket": "T-0001" }),
            "The argument `status` is missing.",
        ),
        (
            "open_ticket",
            json!({ "title": 4, "scope": "billing", "goal": "G.", "done_when": ["C."] }),
            "The argument `title` must be a string.",
        ),
        (
            "open_ticket",
            json!({ "title": "T", "scope": "billing", "goal": "G.", "done_when": [] }),
            "The argument `done_when` must be a list of at least one string.",
        ),
    ];
    for (tool, arguments, expected) in refusals {
        let result = client.tool(tool, arguments);
        assert_eq!(result["isError"], json!(true), "{tool}: {result}");
        assert!(
            text_of(&result).contains(expected),
            "{expected} not in {}",
            text_of(&result)
        );
        assert_eq!(tickets_on_disk(&scratch), after_abandoning, "{expected}");
    }

    let other = Scratch::new(&format!("{name}-command-line"));
    let mut new = vec!["ticket", "new"];
    for (option, value) in NEW_TICKET {
        new.extend([option, value]);
    }
    new.extend([
        "--done-when",
        "It is checked.",
        "--decisions",
        "D-0002",
        "--after",
        "T-0001",
    ]);
    the_command_line(&other, &new);
    the_command_line(&other, &["ticket", "status", "T-0002", "in-progress"]);
    the_command_line(
        &other,
        &[
            "ticket",
            "status",
            "T-0002",
            "abandoned",
            "--reason",
            "The export is not needed.",
        ],
    );
    (after_abandoning, tickets_on_disk(&other))
}

fn without_the_date(text: &str) -> (Vec<&str>, Vec<&str>) {
    let dates: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("date: "))
        .collect();
    let rest: Vec<&str> = text
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("date: "))
        .collect();
    (dates, rest)
}

fn the_files_are_the_same_but_for_the_day_each_wrote(era: Era, name: &str) {
    let (by_tools, by_the_command_line) = an_agent_works_on_a_ticket(era, name);
    let names =
        |files: &Files| -> Vec<String> { files.iter().map(|(name, _)| name.clone()).collect() };
    assert_eq!(names(&by_tools), names(&by_the_command_line));
    for ((name, by_tool), (_, by_command)) in by_tools.iter().zip(&by_the_command_line) {
        let (tool_dates, tool_rest) = without_the_date(by_tool);
        let (command_dates, command_rest) = without_the_date(by_command);
        assert_eq!(tool_dates.len(), 1, "{name}");
        assert_eq!(command_dates.len(), 1, "{name}");
        for date in tool_dates.iter().chain(&command_dates) {
            let day = date.trim_start_matches("date: ");
            assert!(
                day.len() == 10 && day.starts_with("20") && day.as_bytes()[4] == b'-',
                "{name}: {date}"
            );
        }
        assert_eq!(tool_rest, command_rest, "{name}");
    }
}

#[test]
fn a_modern_agent_opens_and_moves_a_ticket_and_writes_what_the_command_line_writes() {
    the_files_are_the_same_but_for_the_day_each_wrote(Era::Modern, "writes-modern");
}

#[test]
fn a_legacy_agent_opens_and_moves_a_ticket_and_writes_what_the_command_line_writes() {
    the_files_are_the_same_but_for_the_day_each_wrote(Era::Legacy, "writes-legacy");
}

#[test]
fn a_broken_repository_stops_the_tools_that_write_and_nothing_is_written() {
    let scratch = Scratch::new("writes-broken");
    scratch.write("docs/decisions/notes.txt", "not a decision\n");
    let before = tickets_on_disk(&scratch);
    let mut client = Client::connect(&scratch, Era::Modern);
    let opened = client.tool("open_ticket", new_ticket_arguments());
    assert_eq!(opened["isError"], json!(true));
    assert!(text_of(&opened).starts_with(
        "Refused: nothing was written, because soroe writes only into knowledge that holds together."
    ));
    assert!(text_of(&opened).contains("docs/decisions/notes.txt:1:"));
    let moved = client.tool(
        "change_ticket_status",
        json!({ "ticket": "T-0001", "status": "done" }),
    );
    assert_eq!(moved["isError"], json!(true));
    assert_eq!(tickets_on_disk(&scratch), before);
}

macro_rules! spaces {
    () => {
        r"\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000"
    };
}

const ONE_LINE: &str = concat!(
    "^[",
    spaces!(),
    "]*[^",
    spaces!(),
    "]([^\\r\\n]*[^",
    spaces!(),
    "])?[",
    spaces!(),
    "]*$"
);
const ONE_LINE_NOT_A_HEADING: &str = concat!(
    "^[",
    spaces!(),
    "]*[^",
    spaces!(),
    "#]([^\\r\\n]*[^",
    spaces!(),
    "])?[",
    spaces!(),
    "]*$"
);
const A_CODE_FENCE_AT_THE_START: &str = concat!("^[", spaces!(), "]*(`{3,}[^`]*$|~{3})");
const A_COMMENT_OPENING: &str = "<!--";
const WRITTEN_IN_DOUBLE_QUOTES: &str = concat!(
    "^[",
    spaces!(),
    "]*([\\[\\]{}\"'&*!|>%@`#]|[-?] )|: | #|,|:[",
    spaces!(),
    "]*$"
);
const LEADING_CHARACTERS_THAT_NEED_QUOTES: &str = "[]{}\"'&*!|>%@`#";

fn one_line(text: &str) -> bool {
    let kept = text.trim_matches(char::is_whitespace);
    !kept.is_empty() && !kept.contains(['\r', '\n'])
}

fn matches_pattern(pattern: &str, text: &str) -> bool {
    let numbered = |prefix: &str| {
        text.strip_prefix(prefix)
            .is_some_and(|digits| digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()))
    };
    match pattern {
        "^D-[0-9]{4}$" => numbered("D-"),
        "^T-[0-9]{4}$" => numbered("T-"),
        "^[a-z]([a-z0-9-]*[a-z0-9])?$" => {
            text.starts_with(|c: char| c.is_ascii_lowercase())
                && text
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                && !text.ends_with('-')
        }
        "[A-Za-z0-9]" => text.chars().any(|c| c.is_ascii_alphanumeric()),
        "[\"\\\\]" => text.contains(['"', '\\']),
        _ if pattern == ONE_LINE => one_line(text),
        _ if pattern == ONE_LINE_NOT_A_HEADING => {
            one_line(text)
                && !text
                    .trim_start_matches(char::is_whitespace)
                    .starts_with('#')
        }
        _ if pattern == A_CODE_FENCE_AT_THE_START => {
            let start = text.trim_start_matches(char::is_whitespace);
            let backticks = start.chars().take_while(|c| *c == '`').count();
            (backticks >= 3 && !start[backticks..].contains('`')) || start.starts_with("~~~")
        }
        _ if pattern == A_COMMENT_OPENING => text.contains("<!--"),
        _ if pattern == WRITTEN_IN_DOUBLE_QUOTES => {
            let start = text.trim_start_matches(char::is_whitespace);
            start.starts_with(|c: char| LEADING_CHARACTERS_THAT_NEED_QUOTES.contains(c))
                || start.starts_with("- ")
                || start.starts_with("? ")
                || text.contains(": ")
                || text.contains(" #")
                || text.contains(',')
                || text.trim_end_matches(char::is_whitespace).ends_with(':')
        }
        _ => panic!("the test does not know the pattern {pattern:?}"),
    }
}

fn schema_accepts(schema: &Value, value: &Value) -> bool {
    let schema = schema.as_object().unwrap();
    schema.iter().all(|(keyword, rule)| match keyword.as_str() {
        "description" => true,
        "type" => match rule.as_str().unwrap() {
            "object" => value.is_object(),
            "string" => value.is_string(),
            "array" => value.is_array(),
            other => panic!("unknown type {other}"),
        },
        "properties" => rule.as_object().unwrap().iter().all(|(name, property)| {
            value
                .get(name)
                .is_none_or(|given| schema_accepts(property, given))
        }),
        "required" => rule
            .as_array()
            .unwrap()
            .iter()
            .all(|name| value.get(name.as_str().unwrap()).is_some()),
        "additionalProperties" => {
            assert_eq!(rule, &json!(false));
            let known = schema["properties"].as_object().unwrap();
            value
                .as_object()
                .is_none_or(|given| given.keys().all(|name| known.contains_key(name)))
        }
        "items" => value
            .as_array()
            .is_none_or(|items| items.iter().all(|item| schema_accepts(rule, item))),
        "minItems" => value
            .as_array()
            .is_none_or(|items| items.len() as u64 >= rule.as_u64().unwrap()),
        "enum" => rule.as_array().unwrap().contains(value),
        "const" => rule == value,
        "pattern" => value
            .as_str()
            .is_none_or(|text| matches_pattern(rule.as_str().unwrap(), text)),
        "allOf" => rule
            .as_array()
            .unwrap()
            .iter()
            .all(|part| schema_accepts(part, value)),
        "not" => !schema_accepts(rule, value),
        "if" => {
            let branch = if schema_accepts(rule, value) {
                "then"
            } else {
                "else"
            };
            schema
                .get(branch)
                .is_none_or(|then| schema_accepts(then, value))
        }
        "then" | "else" => true,
        other => panic!("the test does not know the keyword {other}"),
    })
}

fn schema_of(client: &mut Client, tool: &str) -> Value {
    let line = modern(1000, "tools/list", json!({}));
    let list = client.session.ask(&line);
    list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|definition| definition["name"] == tool)
        .unwrap()["inputSchema"]
        .clone()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    BothAccept,
    BothRefuse,
    OnlyTheToolRefuses,
}

fn judged(client: &mut Client, tool: &str, schema: &Value, table: Vec<(Value, Verdict)>) {
    for (arguments, expected) in table {
        let by_schema = schema_accepts(schema, &arguments);
        let result = client.tool(tool, arguments.clone());
        let by_tool = result["isError"] == json!(false);
        assert!(
            by_schema || !by_tool,
            "the schema refuses what the tool accepts: {arguments}"
        );
        let verdict = match (by_schema, by_tool) {
            (true, true) => Verdict::BothAccept,
            (false, false) => Verdict::BothRefuse,
            (true, false) => Verdict::OnlyTheToolRefuses,
            (false, true) => unreachable!(),
        };
        assert_eq!(verdict, expected, "{arguments}: {}", text_of(&result));
    }
}

#[test]
fn the_schema_of_open_ticket_refuses_only_what_the_tool_refuses() {
    use Verdict::{BothAccept, BothRefuse, OnlyTheToolRefuses};

    let scratch = Scratch::new("schema-open");
    let mut client = Client::connect(&scratch, Era::Modern);
    let schema = schema_of(&mut client, "open_ticket");
    let valid = json!({ "title": "Export", "scope": "billing", "goal": "G.", "done_when": ["C."] });
    let with = |field: &str, value: Value| {
        let mut given = valid.clone();
        given[field] = value;
        given
    };
    let mut without_title = valid.clone();
    without_title.as_object_mut().unwrap().remove("title");
    let table = vec![
        (valid.clone(), BothAccept),
        (with("title", json!("  Export  ")), BothAccept),
        (with("title", json!("\nExport\n")), BothAccept),
        (with("title", json!("# A heading is a title")), BothAccept),
        (with("title", json!("Say \"hi\"")), BothAccept),
        (with("title", json!("a\\b")), BothAccept),
        (with("title", json!("Storage: one repository")), BothAccept),
        (with("title", json!("Café")), BothAccept),
        (with("title", json!(" ")), BothRefuse),
        (with("title", json!("")), BothRefuse),
        (with("title", json!("a\nb")), BothRefuse),
        (with("title", json!("Storage: \"one\"")), BothRefuse),
        (with("title", json!("\"quoted\" first")), BothRefuse),
        (with("title", json!("Path: a\\b")), BothRefuse),
        (with("title", json!("- a \"b\"")), BothRefuse),
        (with("title", json!("x, \"y\"")), BothRefuse),
        (with("title", json!("Ends with \"q\":")), BothRefuse),
        (with("title", json!("!!!")), BothRefuse),
        (with("title", json!("é")), BothRefuse),
        (with("title", json!(4)), BothRefuse),
        (with("goal", json!("\u{3000}G.\u{3000}")), BothAccept),
        (with("goal", json!("Not # a heading.")), BothAccept),
        (with("goal", json!("# Heading")), BothRefuse),
        (with("goal", json!(" # Heading")), BothRefuse),
        (with("goal", json!("```rust")), BothRefuse),
        (with("goal", json!("  ````")), BothRefuse),
        (with("goal", json!("~~~")), BothRefuse),
        (with("goal", json!(" ~~~~ text")), BothRefuse),
        (with("goal", json!("```soroe check``` passes.")), BothAccept),
        (with("goal", json!("Run `soroe check`.")), BothAccept),
        (with("goal", json!("~~ struck ~~")), BothAccept),
        (with("goal", json!("<!-- hidden")), BothRefuse),
        (
            with("goal", json!("Shown <!-- hidden --> shown")),
            BothRefuse,
        ),
        (with("goal", json!("a < b -> c")), BothAccept),
        (with("goal", json!("")), BothRefuse),
        (with("goal", json!("a\rb")), BothRefuse),
        (with("done_when", json!(["One.", "Two."])), BothAccept),
        (with("done_when", json!([])), BothRefuse),
        (with("done_when", json!(["# x"])), BothRefuse),
        (with("done_when", json!(["One.", "```"])), BothRefuse),
        (with("done_when", json!(["<!-- x"])), BothRefuse),
        (with("done_when", json!(["ok", " "])), BothRefuse),
        (with("done_when", json!("ok")), BothRefuse),
        (with("scope", json!(" billing")), BothRefuse),
        (with("scope", json!("Billing")), BothRefuse),
        (with("scope", json!("nowhere")), OnlyTheToolRefuses),
        (with("decisions", json!(["D-0002"])), BothAccept),
        (with("decisions", json!([" D-0002"])), BothRefuse),
        (with("decisions", json!("D-0002")), BothRefuse),
        (with("decisions", json!(["D-0404"])), OnlyTheToolRefuses),
        (with("after", json!(["T-0001"])), BothAccept),
        (with("after", json!(["T-1"])), BothRefuse),
        (with("after", json!(["T-0404"])), OnlyTheToolRefuses),
        (with("colour", json!("red")), BothRefuse),
        (without_title, BothRefuse),
    ];
    judged(&mut client, "open_ticket", &schema, table);
    let check = client.tool("check_knowledge", json!({}));
    assert_eq!(check["isError"], json!(false), "{}", text_of(&check));
}

#[test]
fn the_schema_of_change_ticket_status_refuses_only_what_the_tool_refuses() {
    use Verdict::{BothAccept, BothRefuse, OnlyTheToolRefuses};

    let scratch = Scratch::new("schema-status");
    let mut client = Client::connect(&scratch, Era::Modern);
    let schema = schema_of(&mut client, "change_ticket_status");
    let table = vec![
        (
            json!({ "ticket": "T-0001", "status": "in-progress" }),
            BothAccept,
        ),
        (
            json!({ "ticket": "T-0001", "status": "in-progress" }),
            BothAccept,
        ),
        (
            json!({ "ticket": "T-0001", "status": "done", "reason": "x" }),
            BothRefuse,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned" }),
            BothRefuse,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned", "reason": "# x" }),
            BothRefuse,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned", "reason": " " }),
            BothRefuse,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned", "reason": "~~~" }),
            BothRefuse,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned", "reason": "x <!-- y" }),
            BothRefuse,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned", "reason": "a\nb" }),
            BothRefuse,
        ),
        (json!({ "ticket": "T-0001", "status": "doing" }), BothRefuse),
        (json!({ "ticket": "T-0001", "status": 3 }), BothRefuse),
        (json!({ "ticket": "T-0001" }), BothRefuse),
        (json!({ "ticket": " T-0001", "status": "done" }), BothRefuse),
        (
            json!({ "ticket": "T-0001", "status": "done", "fast": true }),
            BothRefuse,
        ),
        (
            json!({ "ticket": "T-0404", "status": "done" }),
            OnlyTheToolRefuses,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned", "reason": "\nGone.\n" }),
            BothAccept,
        ),
        (
            json!({ "ticket": "T-0001", "status": "abandoned", "reason": "Gone." }),
            BothAccept,
        ),
        (
            json!({ "ticket": "T-0001", "status": "todo" }),
            OnlyTheToolRefuses,
        ),
    ];
    judged(&mut client, "change_ticket_status", &schema, table);
    let check = client.tool("check_knowledge", json!({}));
    assert_eq!(check["isError"], json!(false), "{}", text_of(&check));
}

#[test]
fn the_descriptions_say_the_limits_the_tools_hold() {
    let scratch = Scratch::new("descriptions");
    let mut client = Client::connect(&scratch, Era::Modern);
    let list = client.session.ask(&modern(1000, "tools/list", json!({})));
    let description = |tool: &str| {
        list["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|definition| definition["name"] == tool)
            .unwrap()["description"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let open = description("open_ticket");
    assert!(open.contains("The title holds at least one ASCII letter or digit"));
    assert!(open.contains("The goal and each condition do not start with `#`"));
    assert!(!open.contains("Each text is one line that does not start with `#`"));
    let change = description("change_ticket_status");
    assert!(change.contains("`abandoned` needs a `reason`"));
    assert!(change.contains("no other status takes one"));
    assert!(change.contains("it does not start with `#`"));
}
