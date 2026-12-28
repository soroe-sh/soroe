use std::io;
use std::io::BufRead;
use std::io::Write;

use serde_json::Map;
use serde_json::Value;

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;

const JSONRPC_VERSION: &str = "2.0";
const LINE_FEED: u8 = b'\n';
const CARRIAGE_RETURN: u8 = b'\r';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestId(Value);

impl RequestId {
    fn read(value: &Value) -> Option<Self> {
        let is_an_id = match value {
            Value::String(_) => true,
            Value::Number(number) => number.is_i64() || number.is_u64(),
            _ => false,
        };
        is_an_id.then(|| Self(value.clone()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: RequestId,
    pub method: String,
    pub params: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Notification {
    pub method: String,
    pub params: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Request(Request),
    Notification(Notification),
    Response,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Unreadable {
    pub id: Option<RequestId>,
    pub error: RpcError,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outgoing {
    Result {
        id: RequestId,
        result: Value,
    },
    Error {
        id: Option<RequestId>,
        error: RpcError,
    },
}

impl Outgoing {
    pub fn answering(id: RequestId, answer: Result<Value, RpcError>) -> Self {
        match answer {
            Ok(result) => Self::Result { id, result },
            Err(error) => Self::Error {
                id: Some(id),
                error,
            },
        }
    }

    pub fn to_json(&self) -> Value {
        let mut message = Map::new();
        message.insert("jsonrpc".into(), Value::from(JSONRPC_VERSION));
        match self {
            Self::Result { id, result } => {
                message.insert("id".into(), id.0.clone());
                message.insert("result".into(), result.clone());
            }
            Self::Error { id, error } => {
                if let Some(id) = id {
                    message.insert("id".into(), id.0.clone());
                }
                let mut body = Map::new();
                body.insert("code".into(), Value::from(error.code));
                body.insert("message".into(), Value::from(error.message.clone()));
                if let Some(data) = &error.data {
                    body.insert("data".into(), data.clone());
                }
                message.insert("error".into(), Value::Object(body));
            }
        }
        Value::Object(message)
    }
}

impl From<Unreadable> for Outgoing {
    fn from(unreadable: Unreadable) -> Self {
        Self::Error {
            id: unreadable.id,
            error: unreadable.error,
        }
    }
}

pub fn read_message(line: &[u8]) -> Result<Incoming, Unreadable> {
    let value: Value = serde_json::from_slice(line).map_err(|error| Unreadable {
        id: None,
        error: RpcError::new(PARSE_ERROR, format!("Parse error: {error}")),
    })?;
    let Value::Object(message) = value else {
        return Err(invalid_request(
            None,
            "a message is one JSON object: batches and other values are not read",
        ));
    };
    let id = message.get("id");
    let readable_id = id.and_then(RequestId::read);
    if message.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC_VERSION) {
        return Err(invalid_request(readable_id, "`jsonrpc` must be \"2.0\""));
    }
    let Some(method) = message.get("method") else {
        if message.contains_key("result") || message.contains_key("error") {
            return Ok(Incoming::Response);
        }
        return Err(invalid_request(readable_id, "the message has no `method`"));
    };
    let Some(method) = method.as_str().map(str::to_string) else {
        return Err(invalid_request(readable_id, "`method` must be a string"));
    };
    let params = message.get("params").cloned();
    if params
        .as_ref()
        .is_some_and(|params| !params.is_object() && !params.is_array())
    {
        return Err(invalid_request(
            readable_id,
            "`params` must be an object or an array",
        ));
    }
    match (id, readable_id) {
        (None, _) => Ok(Incoming::Notification(Notification { method, params })),
        (Some(_), Some(id)) => Ok(Incoming::Request(Request { id, method, params })),
        (Some(_), None) => Err(invalid_request(
            None,
            "the `id` of a request must be a string or an integer",
        )),
    }
}

fn invalid_request(id: Option<RequestId>, reason: &str) -> Unreadable {
    Unreadable {
        id,
        error: RpcError::new(INVALID_REQUEST, format!("Invalid Request: {reason}")),
    }
}

pub fn write_message(output: &mut impl Write, message: &Outgoing) -> io::Result<()> {
    let line = serde_json::to_string(&message.to_json()).map_err(io::Error::other)?;
    output.write_all(line.as_bytes())?;
    output.write_all(&[LINE_FEED])?;
    output.flush()
}

pub struct Lines<R> {
    input: R,
}

impl<R: BufRead> Lines<R> {
    pub fn new(input: R) -> Self {
        Self { input }
    }

    pub fn next_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        let mut line = Vec::new();
        if self.input.read_until(LINE_FEED, &mut line)? == 0 {
            return Ok(None);
        }
        if line.last() == Some(&LINE_FEED) {
            line.pop();
        }
        if line.last() == Some(&CARRIAGE_RETURN) {
            line.pop();
        }
        Ok(Some(line))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(text: &str) -> Result<Incoming, Unreadable> {
        read_message(text.as_bytes())
    }

    fn code_of(text: &str) -> (Option<Value>, i64) {
        let unreadable = read(text).unwrap_err();
        (unreadable.id.map(|id| id.0), unreadable.error.code)
    }

    #[test]
    fn reads_a_request_with_its_id_method_and_params() {
        assert_eq!(
            read(r#"{"jsonrpc":"2.0","id":7,"method":"tools/list","params":{"a":1}}"#),
            Ok(Incoming::Request(Request {
                id: RequestId(json!(7)),
                method: "tools/list".to_string(),
                params: Some(json!({"a": 1})),
            }))
        );
    }

    #[test]
    fn a_message_without_an_id_is_a_notification() {
        assert_eq!(
            read(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            Ok(Incoming::Notification(Notification {
                method: "notifications/initialized".to_string(),
                params: None,
            }))
        );
    }

    #[test]
    fn a_response_from_the_client_is_recognised() {
        assert_eq!(
            read(r#"{"jsonrpc":"2.0","id":1,"result":{}}"#),
            Ok(Incoming::Response)
        );
    }

    #[test]
    fn text_that_is_not_json_is_a_parse_error_without_an_id() {
        assert_eq!(code_of("{not json"), (None, PARSE_ERROR));
        assert_eq!(code_of("\u{0}"), (None, PARSE_ERROR));
        assert_eq!(
            read_message(&[0xff, 0xfe]).unwrap_err().error.code,
            PARSE_ERROR
        );
    }

    #[test]
    fn json_that_is_not_a_request_is_an_invalid_request() {
        assert_eq!(code_of("[]"), (None, INVALID_REQUEST));
        assert_eq!(code_of("3"), (None, INVALID_REQUEST));
        assert_eq!(
            code_of(r#"{"jsonrpc":"1.0","id":"a","method":"x"}"#),
            (Some(json!("a")), INVALID_REQUEST)
        );
        assert_eq!(
            code_of(r#"{"jsonrpc":"2.0","id":2,"method":3}"#),
            (Some(json!(2)), INVALID_REQUEST)
        );
        assert_eq!(
            code_of(r#"{"jsonrpc":"2.0","id":2}"#),
            (Some(json!(2)), INVALID_REQUEST)
        );
        assert_eq!(
            code_of(r#"{"jsonrpc":"2.0","id":2,"method":"x","params":"p"}"#),
            (Some(json!(2)), INVALID_REQUEST)
        );
    }

    #[test]
    fn an_id_must_be_a_string_or_an_integer() {
        for id in ["null", "1.5", "true", "{}"] {
            let text = format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"x"}}"#);
            assert_eq!(code_of(&text), (None, INVALID_REQUEST), "{id}");
        }
    }

    #[test]
    fn an_answer_is_written_as_one_line_with_the_id_of_its_request() {
        let mut written = Vec::new();
        let answer = Outgoing::answering(RequestId(json!("a")), Ok(json!({"text": "two\nlines"})));
        write_message(&mut written, &answer).unwrap();
        assert_eq!(
            String::from_utf8(written).unwrap(),
            "{\"id\":\"a\",\"jsonrpc\":\"2.0\",\"result\":{\"text\":\"two\\nlines\"}}\n"
        );
    }

    #[test]
    fn an_error_without_a_readable_id_is_written_without_one() {
        let error = Outgoing::Error {
            id: None,
            error: RpcError::new(PARSE_ERROR, "Parse error").with_data(json!({"line": 3})),
        };
        assert_eq!(
            error.to_json(),
            json!({"jsonrpc": "2.0", "error": {"code": -32700, "message": "Parse error", "data": {"line": 3}}})
        );
    }

    #[test]
    fn lines_are_split_on_line_feeds_and_lose_a_carriage_return() {
        let mut lines = Lines::new("one\r\ntwo\nthree".as_bytes());
        assert_eq!(lines.next_line().unwrap(), Some(b"one".to_vec()));
        assert_eq!(lines.next_line().unwrap(), Some(b"two".to_vec()));
        assert_eq!(lines.next_line().unwrap(), Some(b"three".to_vec()));
        assert_eq!(lines.next_line().unwrap(), None);
    }
}
