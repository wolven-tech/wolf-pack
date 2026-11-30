//! `pack mcp`: the hub's router as an MCP server over stdio, for clients with no shell
//! and no hooks (Claude Desktop Chat, claude.ai). Three tools: `route` answers like
//! `pack route` and names the skill's plugin, `get_skill` returns the skill's
//! instructions from the distribution (the person may not have its plugin installed),
//! and `record_use` records that the model followed one, the only way such a client
//! can report use. One JSON-RPC message per line.

use serde_json::{Value, json};

const PROTOCOL: &str = "2025-06-18";

/// What the tools do, supplied by the caller so this module stays free of I/O.
pub trait Tools {
    /// The `pack route` answer for `request` and `audience`.
    fn route(&self, request: &str, audience: &str) -> Result<String, String>;
    /// The instructions of one of the hub's skills.
    fn get_skill(&self, skill: &str) -> Result<String, String>;
    /// Record one use of one of the hub's skills.
    fn record_use(&self, skill: &str) -> Result<String, String>;
}

/// The reply to one JSON-RPC line, or `None` for a notification.
#[must_use]
pub fn handle(line: &str, hub: &str, tools: &dyn Tools) -> Option<String> {
    let Ok(message) = serde_json::from_str::<Value>(line) else {
        return Some(error(&Value::Null, -32700, "parse error"));
    };
    let id = message.get("id").cloned()?;
    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => json!({
            "protocolVersion": PROTOCOL,
            "capabilities": { "tools": {} },
            "serverInfo": { "name": format!("{hub}-router"), "version": env!("CARGO_PKG_VERSION") },
            "instructions": format!(
                "For a request a {hub} skill might cover: call `route` with the request in the person's words; on `use <skill>`, call `get_skill` and follow what it returns, then call `record_use` once with the skill."
            ),
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tool_list(hub) }),
        "tools/call" => call(&params, tools),
        _ => return Some(error(&id, -32601, &format!("unknown method {method}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string())
}

fn tool_list(hub: &str) -> Value {
    let skill = json!({ "type": "object", "properties": { "skill": { "type": "string" } }, "required": ["skill"] });
    json!([
        {
            "name": "route",
            "description": format!("Find the {hub} hub skill that fits a request. Answers `use <skill>` with its plugin, `ask <a> or <b>`, or `no fit`."),
            "inputSchema": {
                "type": "object",
                "properties": {
                    "request": { "type": "string", "description": "The request, in the person's words." },
                    "audience": { "type": "string", "description": "`everyone`, `developers`, or a group the person names. Default `everyone`." }
                },
                "required": ["request"]
            }
        },
        {
            "name": "get_skill",
            "description": format!("The instructions of a {hub} hub skill, to follow without installing its plugin."),
            "inputSchema": skill
        },
        {
            "name": "record_use",
            "description": format!("Record that you followed a {hub} hub skill. Records the skill, its plugin and the time, nothing else."),
            "inputSchema": skill
        }
    ])
}

fn call(params: &Value, tools: &dyn Tools) -> Value {
    let args = params.get("arguments").cloned().unwrap_or(Value::Null);
    let text = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or("");
    let outcome = match params.get("name").and_then(Value::as_str) {
        Some("route") => tools.route(
            text("request"),
            if text("audience").is_empty() {
                "everyone"
            } else {
                text("audience")
            },
        ),
        Some("get_skill") => tools.get_skill(text("skill")),
        Some("record_use") => tools.record_use(text("skill")),
        other => Err(format!("unknown tool {}", other.unwrap_or(""))),
    };
    match outcome {
        Ok(answer) => json!({ "content": [ { "type": "text", "text": answer } ] }),
        Err(message) => {
            json!({ "content": [ { "type": "text", "text": message } ], "isError": true })
        }
    }
}

fn error(id: &Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}
