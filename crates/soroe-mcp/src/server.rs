use std::io;
use std::io::BufRead;
use std::io::Write;

use crate::framing::{Incoming, Lines, Outgoing, read_message, write_message};
use crate::protocol::Protocol;
use crate::tools::Toolbox;

pub fn serve(
    toolbox: &Toolbox<'_>,
    input: impl BufRead,
    mut output: impl Write,
    mut diagnostics: impl Write,
) -> io::Result<()> {
    let mut protocol = Protocol::serving(toolbox);
    let mut lines = Lines::new(input);
    let mut number = 0;
    while let Some(line) = lines.next_line()? {
        number += 1;
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match read_message(&line) {
            Ok(Incoming::Request(request)) => {
                write_message(&mut output, &protocol.answer(request))?;
            }
            Ok(Incoming::Notification(_)) => {}
            Ok(Incoming::Response) => {
                let _ = writeln!(
                    diagnostics,
                    "soroe mcp: line {number}: a response from the client was ignored, since this server sends no request"
                );
            }
            Err(unreadable) => {
                let _ = writeln!(
                    diagnostics,
                    "soroe mcp: line {number}: {}",
                    unreadable.error.message
                );
                write_message(&mut output, &Outgoing::from(unreadable))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use serde_json::json;

    use super::*;
    use crate::tools::in_memory::InMemory;

    fn session(input: &str) -> (Vec<Value>, String) {
        let source = InMemory::sound();
        let toolbox = Toolbox::reading(&source);
        let mut output = Vec::new();
        let mut diagnostics = Vec::new();
        serve(&toolbox, input.as_bytes(), &mut output, &mut diagnostics).unwrap();
        let answers = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        (answers, String::from_utf8(diagnostics).unwrap())
    }

    #[test]
    fn a_malformed_line_is_answered_and_the_server_goes_on() {
        let (answers, diagnostics) =
            session("not json\n\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n");
        assert_eq!(answers.len(), 2);
        assert_eq!(answers[0]["error"]["code"], json!(-32700));
        assert_eq!(answers[0].get("id"), None);
        assert_eq!(answers[1], json!({"jsonrpc": "2.0", "id": 1, "result": {}}));
        assert!(diagnostics.starts_with("soroe mcp: line 1: Parse error"));
    }

    #[test]
    fn a_notification_and_a_response_get_no_answer() {
        let (answers, diagnostics) = session(
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":9,\"result\":{}}\n",
        );
        assert!(answers.is_empty());
        assert!(diagnostics.contains("line 2: a response from the client was ignored"));
    }

    #[test]
    fn the_end_of_input_ends_the_server_without_error() {
        let (answers, diagnostics) = session("");
        assert!(answers.is_empty());
        assert!(diagnostics.is_empty());
    }

    #[test]
    fn every_answer_is_one_line_of_json() {
        let source = InMemory::sound();
        let toolbox = Toolbox::reading(&source);
        let mut output = Vec::new();
        serve(
            &toolbox,
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"_meta\":{\"io.modelcontextprotocol/protocolVersion\":\"2026-07-28\",\"io.modelcontextprotocol/clientCapabilities\":{}},\"name\":\"list_tickets\"}}\n".as_bytes(),
            &mut output,
            io::sink(),
        )
        .unwrap();
        let text = String::from_utf8(output).unwrap();
        assert_eq!(text.matches('\n').count(), 1);
        assert!(text.ends_with('\n'));
        let answer: Value = serde_json::from_str(&text).unwrap();
        assert!(
            answer["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("T-0002  Export the ledger")
        );
    }
}
