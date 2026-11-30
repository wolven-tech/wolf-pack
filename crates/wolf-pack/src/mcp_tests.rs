//! The MCP router's JSON-RPC handling.

use std::cell::RefCell;

use serde_json::{Value, json};

use super::mcp::{Tools, handle};

#[derive(Default)]
struct Fake {
    calls: RefCell<Vec<String>>,
}

impl Tools for Fake {
    fn route(&self, request: &str, audience: &str) -> Result<String, String> {
        self.calls
            .borrow_mut()
            .push(format!("route {request} / {audience}"));
        Ok("use trail-notes from plugin trail-pack\t0.536".into())
    }

    fn get_skill(&self, skill: &str) -> Result<String, String> {
        self.calls.borrow_mut().push(format!("get {skill}"));
        Ok("# trail-notes".into())
    }

    fn record_use(&self, skill: &str) -> Result<String, String> {
        if skill.is_empty() {
            return Err("skill is required".into());
        }
        self.calls.borrow_mut().push(format!("use {skill}"));
        Ok(format!("recorded {skill}"))
    }
}

fn reply(line: &Value, tools: &Fake) -> Value {
    serde_json::from_str(&handle(&line.to_string(), "howl", tools).unwrap()).unwrap()
}

fn call(id: u64, name: &str, arguments: &Value, tools: &Fake) -> Value {
    reply(
        &json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
                 "params": { "name": name, "arguments": arguments } }),
        tools,
    )
}

#[test]
fn initialize_and_list_name_the_three_tools() {
    let tools = Fake::default();
    let init = reply(
        &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        &tools,
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "howl-router");
    assert!(init["result"]["capabilities"]["tools"].is_object());
    let list = reply(
        &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        &tools,
    );
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["route", "get_skill", "record_use"]);
}

#[test]
fn calls_reach_the_tools_with_the_default_audience() {
    let tools = Fake::default();
    let routed = call(
        3,
        "route",
        &json!({ "request": "write up the meeting" }),
        &tools,
    );
    assert_eq!(
        routed["result"]["content"][0]["text"],
        "use trail-notes from plugin trail-pack\t0.536"
    );
    let skill = call(4, "get_skill", &json!({ "skill": "trail-notes" }), &tools);
    assert_eq!(skill["result"]["content"][0]["text"], "# trail-notes");
    let used = call(5, "record_use", &json!({ "skill": "trail-notes" }), &tools);
    assert_eq!(used["result"]["content"][0]["text"], "recorded trail-notes");
    assert_eq!(
        *tools.calls.borrow(),
        [
            "route write up the meeting / everyone",
            "get trail-notes",
            "use trail-notes"
        ]
    );
}

#[test]
fn errors_come_back_as_errors_and_notifications_get_no_reply() {
    let tools = Fake::default();
    let failed = call(6, "record_use", &json!({}), &tools);
    assert_eq!(failed["result"]["isError"], true);
    let unknown = reply(
        &json!({ "jsonrpc": "2.0", "id": 7, "method": "resources/list" }),
        &tools,
    );
    assert_eq!(unknown["error"]["code"], -32601);
    assert_eq!(
        handle(
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
            "howl",
            &tools
        ),
        None
    );
    let garbled: Value =
        serde_json::from_str(&handle("{not json", "howl", &tools).unwrap()).unwrap();
    assert_eq!(garbled["error"]["code"], -32700);
}
