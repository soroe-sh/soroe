mod revision;

use serde_json::Map;
use serde_json::Value;
use serde_json::json;

use crate::framing::{INVALID_PARAMS, METHOD_NOT_FOUND, Outgoing, Request, RpcError};
use crate::tools::{Effect, ToolDefinition, ToolResult, Toolbox};

pub use revision::{Era, Revision};

pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;

const SERVER_NAME: &str = "soroe";
const SERVER_TITLE: &str = "soroe";
const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
const LIST_TIME_TO_LIVE_IN_MILLISECONDS: u64 = 3_600_000;
const CACHE_SCOPE: &str = "public";
const RESULT_COMPLETE: &str = "complete";

const PROTOCOL_VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CLIENT_CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_INFO_KEY: &str = "io.modelcontextprotocol/serverInfo";

const INITIALIZE: &str = "initialize";
const PING: &str = "ping";
const DISCOVER: &str = "server/discover";
const LIST_TOOLS: &str = "tools/list";
const CALL_TOOL: &str = "tools/call";
const KNOWN_METHODS: [&str; 5] = [INITIALIZE, PING, DISCOVER, LIST_TOOLS, CALL_TOOL];

const INSTRUCTIONS: &str = "soroe holds the decisions of this repository, the scopes they apply to, the gates that check them and the tickets of the work to do. Before you create or change files, call `context_of_paths` with the paths you will touch: a decision it lists is in force there and binds you. Read one in full with `read_decision`. Call `check_knowledge` after you change a file under `docs/`, and `list_tickets` to find the work to do.";

const TICKET_WRITING_INSTRUCTIONS: &str = " Open a ticket with `open_ticket` and change its status with `change_ticket_status`: never create a ticket file or edit its front matter yourself. Each tool writes nothing, and says why, when a rule refuses.";

pub struct Protocol<'t, 'a> {
    toolbox: &'t Toolbox<'a>,
    handshake: Option<Revision>,
}

impl<'t, 'a> Protocol<'t, 'a> {
    pub fn serving(toolbox: &'t Toolbox<'a>) -> Self {
        Self {
            toolbox,
            handshake: None,
        }
    }

    pub fn answer(&mut self, request: Request) -> Outgoing {
        let answer = self.result_of(&request.method, request.params.as_ref());
        Outgoing::answering(request.id, answer)
    }

    fn result_of(&mut self, method: &str, params: Option<&Value>) -> Result<Value, RpcError> {
        if !KNOWN_METHODS.contains(&method) {
            return Err(method_not_found(method));
        }
        let params = params_of(params)?;
        if method == INITIALIZE {
            return self.initialize(&params);
        }
        let revision = match revision_asked_in(&params)? {
            Some(revision) => Some(revision),
            None => self.handshake,
        };
        match (method, revision) {
            (PING, None) => Ok(json!({})),
            (_, None) => Err(RpcError::new(
                INVALID_PARAMS,
                format!(
                    "Invalid params: `_meta` carries no `{PROTOCOL_VERSION_KEY}`; send it on every request, or open a session with `initialize` first"
                ),
            )),
            (_, Some(revision)) => self.serve(method, &params, revision),
        }
    }

    fn serve(
        &self,
        method: &str,
        params: &Map<String, Value>,
        revision: Revision,
    ) -> Result<Value, RpcError> {
        match (method, revision.era()) {
            (DISCOVER, Era::Stateless) => Ok(discovery(self.toolbox, revision)),
            (PING, Era::Handshake) => Ok(json!({})),
            (LIST_TOOLS, _) => self.list_tools(params, revision),
            (CALL_TOOL, _) => self.call_tool(params, revision),
            _ => Err(RpcError::new(
                METHOD_NOT_FOUND,
                format!(
                    "Method not found: `{method}` is not part of protocol version {}",
                    revision.as_str()
                ),
            )),
        }
    }

    fn initialize(&mut self, params: &Map<String, Value>) -> Result<Value, RpcError> {
        let Some(asked) = params.get("protocolVersion").and_then(Value::as_str) else {
            return Err(RpcError::new(
                INVALID_PARAMS,
                "Invalid params: `initialize` needs a `protocolVersion` string",
            )
            .with_data(json!({ "supported": Revision::supported() })));
        };
        let agreed = Revision::agreed_for_a_handshake(asked);
        self.handshake = Some(agreed);
        Ok(json!({
            "protocolVersion": agreed.as_str(),
            "capabilities": { "tools": {} },
            "serverInfo": server_info(),
            "instructions": instructions(self.toolbox),
        }))
    }

    fn list_tools(
        &self,
        params: &Map<String, Value>,
        revision: Revision,
    ) -> Result<Value, RpcError> {
        if let Some(cursor) = params.get("cursor") {
            return Err(RpcError::new(
                INVALID_PARAMS,
                "Invalid params: this server never gives a cursor, so none can be read",
            )
            .with_data(json!({ "cursor": cursor })));
        }
        let tools: Vec<Value> = self
            .toolbox
            .definitions()
            .iter()
            .map(definition_as_json)
            .collect();
        let mut result = Map::new();
        result.insert("tools".into(), Value::Array(tools));
        Ok(finished(cacheable(result, revision), revision))
    }

    fn call_tool(
        &self,
        params: &Map<String, Value>,
        revision: Revision,
    ) -> Result<Value, RpcError> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err(RpcError::new(
                INVALID_PARAMS,
                "Invalid params: `tools/call` needs the `name` of a tool as a string",
            ));
        };
        let empty = Map::new();
        let arguments = match params.get("arguments") {
            None => &empty,
            Some(Value::Object(arguments)) => arguments,
            Some(_) => {
                return Err(RpcError::new(
                    INVALID_PARAMS,
                    "Invalid params: `arguments` must be an object",
                ));
            }
        };
        let Some(tool) = self.toolbox.find(name) else {
            return Err(RpcError::new(
                INVALID_PARAMS,
                format!("Unknown tool: {name}"),
            ));
        };
        Ok(finished(result_as_json(tool.call(arguments)), revision))
    }
}

fn params_of(params: Option<&Value>) -> Result<Map<String, Value>, RpcError> {
    match params {
        None => Ok(Map::new()),
        Some(Value::Object(params)) => Ok(params.clone()),
        Some(_) => Err(RpcError::new(
            INVALID_PARAMS,
            "Invalid params: `params` must be an object",
        )),
    }
}

fn revision_asked_in(params: &Map<String, Value>) -> Result<Option<Revision>, RpcError> {
    let meta = match params.get("_meta") {
        None => return Ok(None),
        Some(Value::Object(meta)) => meta,
        Some(_) => {
            return Err(RpcError::new(
                INVALID_PARAMS,
                "Invalid params: `_meta` must be an object",
            ));
        }
    };
    let asked = match meta.get(PROTOCOL_VERSION_KEY) {
        None => return Ok(None),
        Some(Value::String(asked)) => asked,
        Some(_) => {
            return Err(RpcError::new(
                INVALID_PARAMS,
                format!("Invalid params: `{PROTOCOL_VERSION_KEY}` must be a string"),
            ));
        }
    };
    let Some(revision) = Revision::parse(asked) else {
        return Err(
            RpcError::new(UNSUPPORTED_PROTOCOL_VERSION, "Unsupported protocol version")
                .with_data(json!({ "supported": Revision::supported(), "requested": asked })),
        );
    };
    if !meta
        .get(CLIENT_CAPABILITIES_KEY)
        .is_some_and(Value::is_object)
    {
        return Err(RpcError::new(
            INVALID_PARAMS,
            format!("Invalid params: `_meta` needs `{CLIENT_CAPABILITIES_KEY}` as an object"),
        ));
    }
    Ok(Some(revision))
}

fn method_not_found(method: &str) -> RpcError {
    RpcError::new(METHOD_NOT_FOUND, format!("Method not found: {method}"))
}

fn server_info() -> Value {
    json!({ "name": SERVER_NAME, "title": SERVER_TITLE, "version": SERVER_VERSION })
}

fn instructions(toolbox: &Toolbox<'_>) -> String {
    if toolbox.writes_tickets() {
        format!("{INSTRUCTIONS}{TICKET_WRITING_INSTRUCTIONS}")
    } else {
        INSTRUCTIONS.to_string()
    }
}

fn discovery(toolbox: &Toolbox<'_>, revision: Revision) -> Value {
    let mut result = Map::new();
    result.insert("supportedVersions".into(), json!(Revision::supported()));
    result.insert("capabilities".into(), json!({ "tools": {} }));
    result.insert("instructions".into(), Value::from(instructions(toolbox)));
    finished(cacheable(result, revision), revision)
}

fn cacheable(mut result: Map<String, Value>, revision: Revision) -> Map<String, Value> {
    if revision.era() == Era::Stateless {
        result.insert(
            "ttlMs".into(),
            Value::from(LIST_TIME_TO_LIVE_IN_MILLISECONDS),
        );
        result.insert("cacheScope".into(), Value::from(CACHE_SCOPE));
    }
    result
}

fn finished(mut result: Map<String, Value>, revision: Revision) -> Value {
    if revision.era() == Era::Stateless {
        result.insert("resultType".into(), Value::from(RESULT_COMPLETE));
        result.insert("_meta".into(), json!({ SERVER_INFO_KEY: server_info() }));
    }
    Value::Object(result)
}

fn definition_as_json(definition: &ToolDefinition) -> Value {
    let mut annotations = json!({
        "title": definition.title,
        "readOnlyHint": definition.effect == Effect::Reads,
        "openWorldHint": false,
    });
    if let Effect::Writes {
        destructive,
        idempotent,
    } = definition.effect
    {
        annotations["destructiveHint"] = Value::from(destructive);
        annotations["idempotentHint"] = Value::from(idempotent);
    }
    json!({
        "name": definition.name,
        "title": definition.title,
        "description": definition.description,
        "inputSchema": definition.input_schema,
        "annotations": annotations,
    })
}

fn result_as_json(result: ToolResult) -> Map<String, Value> {
    let mut json = Map::new();
    json.insert(
        "content".into(),
        json!([{ "type": "text", "text": result.text }]),
    );
    if let Some(structured) = result.structured {
        json.insert("structuredContent".into(), structured);
    }
    json.insert("isError".into(), Value::from(result.is_error));
    json
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::{Incoming, read_message};
    use crate::tools::{Tool, Toolbox};

    struct Echo;

    impl Tool for Echo {
        fn definition(&self) -> ToolDefinition {
            ToolDefinition {
                name: "echo",
                title: "Echo",
                description: "Says what it is given.",
                input_schema: json!({ "type": "object" }),
                effect: Effect::Reads,
            }
        }

        fn call(&self, arguments: &Map<String, Value>) -> ToolResult {
            ToolResult::answer(
                format!("{}", Value::Object(arguments.clone())),
                json!({ "given": arguments }),
            )
        }
    }

    #[test]
    fn a_tool_that_writes_says_so_with_every_hint() {
        let definition = ToolDefinition {
            name: "note",
            title: "Note",
            description: "Writes a note.",
            input_schema: json!({ "type": "object" }),
            effect: Effect::Writes {
                destructive: true,
                idempotent: false,
            },
        };
        assert_eq!(
            definition_as_json(&definition)["annotations"],
            json!({
                "title": "Note",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": false
            })
        );
    }

    #[test]
    fn the_instructions_name_the_tools_that_write_only_when_the_server_has_them() {
        use crate::tools::in_memory::{FixedDay, InMemory, Recorder};

        let source = InMemory::sound();
        let writer = Recorder::default();
        let store = writer.over(&source);
        let reading = Toolbox::reading(&source);
        let working = Toolbox::working(&source, &FixedDay, &store);
        let instructions_of = |toolbox: &Toolbox<'_>| {
            let mut protocol = Protocol::serving(toolbox);
            let discovered = send(&mut protocol, &modern(1, DISCOVER, json!({})));
            let initialized = send(
                &mut protocol,
                &legacy(
                    2,
                    INITIALIZE,
                    json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": { "name": "c", "version": "1" } }),
                ),
            );
            assert_eq!(
                discovered["result"]["instructions"],
                initialized["result"]["instructions"]
            );
            discovered["result"]["instructions"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        };

        let read_only = instructions_of(&reading);
        assert_eq!(read_only, INSTRUCTIONS);
        assert!(!read_only.contains("open_ticket"));
        let writing = instructions_of(&working);
        assert!(writing.starts_with(INSTRUCTIONS));
        assert!(writing.contains("Open a ticket with `open_ticket` and change its status with `change_ticket_status`: never create a ticket file or edit its front matter yourself."));
    }

    fn toolbox() -> Toolbox<'static> {
        Toolbox::empty().with(Echo)
    }

    fn send(protocol: &mut Protocol<'_, '_>, line: &str) -> Value {
        match read_message(line.as_bytes()) {
            Ok(Incoming::Request(request)) => protocol.answer(request).to_json(),
            other => panic!("not a request: {other:?}"),
        }
    }

    fn modern(id: u32, method: &str, extra: Value) -> String {
        let mut params = json!({
            "_meta": {
                PROTOCOL_VERSION_KEY: "2026-07-28",
                CLIENT_CAPABILITIES_KEY: {},
            }
        });
        if let (Value::Object(params), Value::Object(extra)) = (&mut params, extra) {
            params.extend(extra);
        }
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string()
    }

    fn legacy(id: u32, method: &str, params: Value) -> String {
        json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }).to_string()
    }

    fn error_code(answer: &Value) -> i64 {
        answer["error"]["code"].as_i64().unwrap_or_default()
    }

    #[test]
    fn discover_names_every_supported_version_and_only_the_tools_capability() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let answer = send(&mut protocol, &modern(1, DISCOVER, json!({})));
        let result = &answer["result"];
        assert_eq!(answer["id"], json!(1));
        assert_eq!(result["resultType"], "complete");
        assert_eq!(
            result["supportedVersions"],
            json!(["2026-07-28", "2025-11-25", "2025-06-18"])
        );
        assert_eq!(result["capabilities"], json!({ "tools": {} }));
        assert_eq!(result["ttlMs"], json!(3_600_000));
        assert_eq!(result["cacheScope"], "public");
        assert_eq!(result["_meta"][SERVER_INFO_KEY]["name"], "soroe");
        assert!(result["instructions"].is_string());
    }

    #[test]
    fn a_modern_list_is_cacheable_and_complete() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let result = send(&mut protocol, &modern(2, LIST_TOOLS, json!({})))["result"].clone();
        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["cacheScope"], "public");
        assert_eq!(
            result["tools"],
            json!([{
                "name": "echo",
                "title": "Echo",
                "description": "Says what it is given.",
                "inputSchema": { "type": "object" },
                "annotations": { "title": "Echo", "readOnlyHint": true, "openWorldHint": false },
            }])
        );
    }

    #[test]
    fn a_modern_call_carries_text_structured_content_and_the_error_flag() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let result = send(
            &mut protocol,
            &modern(
                3,
                CALL_TOOL,
                json!({ "name": "echo", "arguments": { "a": 1 } }),
            ),
        )["result"]
            .clone();
        assert_eq!(result["resultType"], "complete");
        assert_eq!(
            result["content"],
            json!([{ "type": "text", "text": "{\"a\":1}" }])
        );
        assert_eq!(result["structuredContent"], json!({ "given": { "a": 1 } }));
        assert_eq!(result["isError"], json!(false));
        assert_eq!(result["_meta"][SERVER_INFO_KEY]["version"], SERVER_VERSION);
    }

    #[test]
    fn an_unsupported_version_names_the_supported_ones() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let line = modern(4, LIST_TOOLS, json!({})).replace("2026-07-28", "1900-01-01");
        let answer = send(&mut protocol, &line);
        assert_eq!(answer["id"], json!(4));
        assert_eq!(
            answer["error"],
            json!({
                "code": -32022,
                "message": "Unsupported protocol version",
                "data": { "supported": ["2026-07-28", "2025-11-25", "2025-06-18"], "requested": "1900-01-01" }
            })
        );
    }

    #[test]
    fn a_request_without_a_version_and_without_a_handshake_is_invalid() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let answer = send(&mut protocol, &legacy(5, LIST_TOOLS, json!({})));
        assert_eq!(error_code(&answer), INVALID_PARAMS);
    }

    #[test]
    fn a_version_without_client_capabilities_is_invalid() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let line = legacy(
            6,
            LIST_TOOLS,
            json!({ "_meta": { PROTOCOL_VERSION_KEY: "2026-07-28" } }),
        );
        assert_eq!(error_code(&send(&mut protocol, &line)), INVALID_PARAMS);
    }

    #[test]
    fn an_unknown_method_or_one_removed_from_the_version_is_not_found() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        for method in ["resources/list", "prompts/list", "logging/setLevel", PING] {
            let answer = send(&mut protocol, &modern(7, method, json!({})));
            assert_eq!(error_code(&answer), METHOD_NOT_FOUND, "{method}");
        }
    }

    #[test]
    fn an_unknown_tool_and_a_malformed_call_are_invalid_params() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let unknown = send(
            &mut protocol,
            &modern(8, CALL_TOOL, json!({ "name": "rm" })),
        );
        assert_eq!(unknown["error"]["message"], "Unknown tool: rm");
        assert_eq!(error_code(&unknown), INVALID_PARAMS);
        for params in [
            json!({}),
            json!({ "name": 3 }),
            json!({ "name": "echo", "arguments": [] }),
        ] {
            let answer = send(&mut protocol, &modern(9, CALL_TOOL, params.clone()));
            assert_eq!(error_code(&answer), INVALID_PARAMS, "{params}");
        }
        let cursor = send(
            &mut protocol,
            &modern(10, LIST_TOOLS, json!({ "cursor": "x" })),
        );
        assert_eq!(error_code(&cursor), INVALID_PARAMS);
    }

    #[test]
    fn a_handshake_agrees_on_a_legacy_version_and_serves_legacy_shapes() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let initialized = send(
            &mut protocol,
            &legacy(
                1,
                INITIALIZE,
                json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "c", "version": "1" } }),
            ),
        );
        assert_eq!(
            initialized["result"],
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "soroe", "title": "soroe", "version": SERVER_VERSION },
                "instructions": INSTRUCTIONS,
            })
        );
        assert_eq!(
            send(&mut protocol, &legacy(2, PING, json!({})))["result"],
            json!({})
        );
        let list = send(&mut protocol, &legacy(3, LIST_TOOLS, json!({})))["result"].clone();
        assert_eq!(list.as_object().map(Map::len), Some(1));
        let call = send(
            &mut protocol,
            &legacy(4, CALL_TOOL, json!({ "name": "echo" })),
        )["result"]
            .clone();
        assert_eq!(call.get("resultType"), None);
        assert_eq!(call["isError"], json!(false));
        let discover = send(&mut protocol, &legacy(5, DISCOVER, json!({})));
        assert_eq!(error_code(&discover), METHOD_NOT_FOUND);
    }

    #[test]
    fn a_handshake_on_an_unknown_version_offers_the_newest_legacy_one() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        let answer = send(
            &mut protocol,
            &legacy(1, INITIALIZE, json!({ "protocolVersion": "2024-11-05" })),
        );
        assert_eq!(answer["result"]["protocolVersion"], "2025-11-25");
        let refused = send(&mut protocol, &legacy(2, INITIALIZE, json!({})));
        assert_eq!(error_code(&refused), INVALID_PARAMS);
    }

    #[test]
    fn a_modern_request_is_served_statelessly_beside_a_legacy_session() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        send(
            &mut protocol,
            &legacy(1, INITIALIZE, json!({ "protocolVersion": "2025-11-25" })),
        );
        let modern_list = send(&mut protocol, &modern(2, LIST_TOOLS, json!({})));
        assert_eq!(modern_list["result"]["resultType"], "complete");
    }

    #[test]
    fn ping_is_answered_before_a_handshake() {
        let toolbox = toolbox();
        let mut protocol = Protocol::serving(&toolbox);
        assert_eq!(
            send(&mut protocol, &legacy(1, PING, json!({})))["result"],
            json!({})
        );
    }
}
