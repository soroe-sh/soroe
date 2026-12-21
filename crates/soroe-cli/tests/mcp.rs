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

fn the_files_are_the_same_unless_midnight_came_between(era: Era, name: &str) {
    let (by_tools, by_the_command_line) = an_agent_works_on_a_ticket(era, name);
    if by_tools == by_the_command_line {
        return;
    }
    let (by_tools, by_the_command_line) = an_agent_works_on_a_ticket(era, name);
    assert_eq!(by_tools, by_the_command_line);
}

#[test]
fn a_modern_agent_opens_and_moves_a_ticket_and_writes_what_the_command_line_writes() {
    the_files_are_the_same_unless_midnight_came_between(Era::Modern, "writes-modern");
}

#[test]
fn a_legacy_agent_opens_and_moves_a_ticket_and_writes_what_the_command_line_writes() {
    the_files_are_the_same_unless_midnight_came_between(Era::Legacy, "writes-legacy");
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
