//! The context-hygiene report over recorded use: which installed hub plugins earn their
//! place (personal view) and which catalogue entries nobody uses (curator view). Both
//! are read-only; each row names the exact change and nothing is applied.
//! Design: `docs/plans/2026-11-30-usage-stream-design.md`.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::catalogue::Entry;
use crate::client::Client;
use crate::store::Recorded;
use crate::usage::{self, USED};

/// One of this hub's plugins as a client lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub plugin: String,
    pub client: Client,
    pub enabled: bool,
}

/// This hub's plugins in `claude plugin list --json` (an array of `{ id, enabled }`).
#[must_use]
pub fn installed_in_claude(list: &Value, hub: &str) -> Vec<Installed> {
    let suffix = format!("@{hub}");
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let plugin = p.get("id")?.as_str()?.strip_suffix(&suffix)?;
            Some(Installed {
                plugin: plugin.to_string(),
                client: Client::ClaudeCode,
                enabled: p.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// This hub's plugins in `codex plugin list --json` (`{ "installed": [ .. ] }`).
#[must_use]
pub fn installed_in_codex(list: &Value, hub: &str) -> Vec<Installed> {
    list.get("installed")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|p| p.get("marketplaceName").and_then(Value::as_str) == Some(hub))
        .filter_map(|p| {
            Some(Installed {
                plugin: p.get("name")?.as_str()?.to_string(),
                client: Client::Codex,
                enabled: p.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

/// Uses per (plugin, client) since `since`, and the last use of each.
fn per_plugin(history: &[Recorded], since: u64) -> BTreeMap<(String, String), (usize, u64)> {
    let mut out: BTreeMap<(String, String), (usize, u64)> = BTreeMap::new();
    for r in history.iter().filter(|r| r.event_type == USED) {
        let text = |k: &str| {
            r.payload
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let at = r.payload.get("at").and_then(Value::as_u64).unwrap_or(0);
        let slot = out.entry((text("plugin"), text("client"))).or_default();
        if at >= since {
            slot.0 += 1;
        }
        slot.1 = slot.1.max(at);
    }
    out
}

/// The personal view: one row per installed plugin of this hub, as Markdown.
#[must_use]
pub fn personal(
    installed: &[Installed],
    history: &[Recorded],
    hub: &str,
    since: u64,
    days: u64,
) -> String {
    let uses = per_plugin(history, since);
    // With no recorded use of any of the hub's plugins in a client, that client may not
    // record usage at all (no hook, no imported sessions), and zero uses would say nothing.
    let recording = |client: Client| {
        installed.iter().any(|i| {
            uses.keys()
                .any(|(plugin, c)| plugin == &i.plugin && c == client.name())
        })
    };
    let mut rows = vec![
        format!("| Plugin | Client | Uses in {days} days | Last used | Verdict | Change |"),
        "|---|---|---:|---|---|---|".to_string(),
    ];
    for item in installed
        .iter()
        .filter(|i| i.plugin != format!("{hub}-router"))
    {
        let (recent, last) = uses
            .get(&(item.plugin.clone(), item.client.name().to_string()))
            .copied()
            .unwrap_or_default();
        let last = if last == 0 {
            "never".into()
        } else {
            usage::date(last)
        };
        let id = format!("{}@{hub}", item.plugin);
        let uninstall = match item.client {
            Client::Codex => format!("`codex plugin remove {id}`"),
            _ => format!("`claude plugin uninstall {id}`"),
        };
        let (verdict, change) = match (item.client, recent) {
            (_, n) if n > 0 => ("keep", "none".to_string()),
            (Client::Codex, _) if !recording(Client::Codex) => (
                "no signal",
                format!(
                    "no Codex use of this hub is recorded here; run `pack usage import-codex --hub {hub} --plugins …` first"
                ),
            ),
            (client, _) if !recording(client) => (
                "no signal",
                "no use of this hub's plugins is recorded here; the hub may not record usage"
                    .into(),
            ),
            _ if !item.enabled => ("disabled", uninstall),
            _ => ("uninstall", uninstall),
        };
        rows.push(format!(
            "| `{}` | {} | {recent} | {last} | {verdict} | {change} |",
            item.plugin,
            item.client.name()
        ));
    }
    rows.join("\n")
}

/// The curator view: one row per catalogue entry, as Markdown.
#[must_use]
pub fn curator(catalogue: &[Entry], history: &[Recorded], since: u64, days: u64) -> String {
    let summary = usage::summarise(history, since);
    let mut rows = vec![
        format!("| Entry | Uses in {days} days | All uses | Installs | Last used | Verdict |"),
        "|---|---:|---:|---:|---|---|".to_string(),
    ];
    for entry in catalogue {
        let s = summary.get(&entry.name).cloned().unwrap_or_default();
        let last = if s.last == 0 {
            "never".into()
        } else {
            usage::date(s.last)
        };
        let verdict = if s.recent > 0 {
            "keep"
        } else if entry.works_with.contains(&Client::ClaudeChat) {
            "unknown: Desktop Chat use is not recorded"
        } else {
            "deprecate candidate"
        };
        rows.push(format!(
            "| `{}` | {} | {} | {} | {last} | {verdict} |",
            entry.name, s.recent, s.total, s.installs
        ));
    }
    rows.join("\n")
}
