//! The hub's events as `AllSource` stores them, and the folds that read them back.
//!
//! | Event type | Entity | Payload |
//! |---|---|---|
//! | `hub.entry.submitted` | `entry:<name>` | `{ "entry": Entry, "submitter": .. }` |
//! | `hub.entry.reviewed` | `entry:<name>` | `{ "verdict": accepted\|changes-asked\|declined, "reviewer": .. }` |
//! | `hub.entry.deprecated` | `entry:<name>` | `{ "reason": .. }` |
//! | `hub.plugin.defined` | `plugin:<name>` | a `Plugin`; the latest definition wins |
//!
//! A history exported as JSON lines (one event per line, oldest first) imports into
//! any store and folds to the same catalogue.

use serde_json::{Value, json};

use crate::catalogue::{self, Entry, Event, Verdict};
use crate::market::Plugin;
use crate::store::Recorded;

pub const SUBMITTED: &str = "hub.entry.submitted";
pub const REVIEWED: &str = "hub.entry.reviewed";
pub const DEPRECATED: &str = "hub.entry.deprecated";
pub const PLUGIN_DEFINED: &str = "hub.plugin.defined";

#[must_use]
pub fn entry_id(name: &str) -> String {
    format!("entry:{name}")
}

#[must_use]
pub fn plugin_id(name: &str) -> String {
    format!("plugin:{name}")
}

/// A catalogue event as the store records it.
#[must_use]
pub fn record(event: &Event) -> Recorded {
    match event {
        Event::Submitted { entry, submitter } => Recorded {
            event_type: SUBMITTED.into(),
            entity_id: entry_id(&entry.name),
            payload: json!({ "entry": entry, "submitter": submitter }),
        },
        Event::Reviewed {
            name,
            verdict,
            reviewer,
        } => Recorded {
            event_type: REVIEWED.into(),
            entity_id: entry_id(name),
            payload: json!({ "verdict": verdict, "reviewer": reviewer }),
        },
        Event::Deprecated { name, reason } => Recorded {
            event_type: DEPRECATED.into(),
            entity_id: entry_id(name),
            payload: json!({ "reason": reason }),
        },
    }
}

/// A plugin definition as the store records it.
#[must_use]
pub fn define(plugin: &Plugin) -> Recorded {
    Recorded {
        event_type: PLUGIN_DEFINED.into(),
        entity_id: plugin_id(&plugin.name),
        payload: json!(plugin),
    }
}

/// The current catalogue: the fold of every entry event in the history.
pub fn catalogue(history: &[Recorded]) -> Result<Vec<Entry>, String> {
    let mut events = Vec::new();
    for recorded in history {
        let name = || {
            recorded
                .entity_id
                .strip_prefix("entry:")
                .map(str::to_string)
                .ok_or_else(|| {
                    format!(
                        "{} on {}: not an entry",
                        recorded.event_type, recorded.entity_id
                    )
                })
        };
        match recorded.event_type.as_str() {
            SUBMITTED => events.push(Event::Submitted {
                entry: field(recorded, "entry")?,
                submitter: field(recorded, "submitter")?,
            }),
            REVIEWED => events.push(Event::Reviewed {
                name: name()?,
                verdict: field::<Verdict>(recorded, "verdict")?,
                reviewer: field(recorded, "reviewer")?,
            }),
            DEPRECATED => events.push(Event::Deprecated {
                name: name()?,
                reason: field(recorded, "reason")?,
            }),
            _ => {}
        }
    }
    Ok(catalogue::fold(&events))
}

/// Every submitted entry, accepted or not, latest submission per name, with the
/// latest verdict. This is what a curator reviews.
pub fn review_queue(history: &[Recorded]) -> Result<Vec<(Entry, Option<Verdict>)>, String> {
    let mut queue: Vec<(Entry, Option<Verdict>)> = Vec::new();
    for recorded in history {
        match recorded.event_type.as_str() {
            SUBMITTED => {
                let entry: Entry = field(recorded, "entry")?;
                queue.retain(|(e, _)| e.name != entry.name);
                queue.push((entry, None));
            }
            REVIEWED => {
                let verdict: Verdict = field(recorded, "verdict")?;
                let name = recorded.entity_id.trim_start_matches("entry:");
                if let Some(slot) = queue.iter_mut().find(|(e, _)| e.name == name) {
                    slot.1 = Some(verdict);
                }
            }
            _ => {}
        }
    }
    Ok(queue)
}

/// Every defined plugin, in the order first defined, each at its latest definition.
pub fn plugins(history: &[Recorded]) -> Result<Vec<Plugin>, String> {
    let mut plugins: Vec<Plugin> = Vec::new();
    for recorded in history.iter().filter(|r| r.event_type == PLUGIN_DEFINED) {
        let plugin: Plugin = serde_json::from_value(recorded.payload.clone())
            .map_err(|e| format!("{} on {}: {e}", recorded.event_type, recorded.entity_id))?;
        match plugins.iter_mut().find(|p| p.name == plugin.name) {
            Some(slot) => *slot = plugin,
            None => plugins.push(plugin),
        }
    }
    Ok(plugins)
}

/// One JSON object per line, oldest first.
#[must_use]
pub fn export(history: &[Recorded]) -> String {
    history
        .iter()
        .map(|r| {
            json!({ "event_type": r.event_type, "entity_id": r.entity_id, "payload": r.payload })
                .to_string()
                + "\n"
        })
        .collect()
}

/// Parse an export back into events, refusing anything that is not a hub event.
pub fn import(text: &str) -> Result<Vec<Recorded>, String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| {
            let at = format!("line {}", index + 1);
            let json: Value = serde_json::from_str(line).map_err(|e| format!("{at}: {e}"))?;
            let text = |key: &str| {
                json.get(key)
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .ok_or_else(|| format!("{at}: no \"{key}\""))
            };
            let recorded = Recorded {
                event_type: text("event_type")?,
                entity_id: text("entity_id")?,
                payload: json.get("payload").cloned().unwrap_or(Value::Null),
            };
            if recorded.event_type.starts_with(crate::store::PREFIX) {
                Ok(recorded)
            } else {
                Err(format!("{at}: {} is not a hub event", recorded.event_type))
            }
        })
        .collect()
}

fn field<T: serde::de::DeserializeOwned>(recorded: &Recorded, key: &str) -> Result<T, String> {
    let value = recorded.payload.get(key).cloned().ok_or_else(|| {
        format!(
            "{} on {}: no \"{key}\"",
            recorded.event_type, recorded.entity_id
        )
    })?;
    serde_json::from_value(value).map_err(|e| {
        format!(
            "{} on {}: \"{key}\": {e}",
            recorded.event_type, recorded.entity_id
        )
    })
}
