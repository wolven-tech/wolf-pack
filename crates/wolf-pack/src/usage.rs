//! Skill use, recorded as `hub.entry.used` events on this machine.
//!
//! The capture hook runs on every skill load, so recording is one append of one JSON
//! line to `<home>/usage.jsonl`, in the format `pack import` reads; nothing opens a
//! store or the network on that path. `<home>` is `$WOLF_PACK_HOME`, else
//! `~/.wolf-pack`, and also holds `id`: a random install id written once, the only
//! identity an event carries. Design: `docs/plans/2026-11-30-usage-stream-design.md`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::client::Client;
use crate::events::entry_id;
use crate::store::Recorded;

pub const USED: &str = "hub.entry.used";

/// `$WOLF_PACK_HOME`, else `~/.wolf-pack`.
pub fn home() -> Result<PathBuf, String> {
    if let Ok(dir) = std::env::var("WOLF_PACK_HOME") {
        return Ok(PathBuf::from(dir));
    }
    std::env::var("HOME")
        .map(|h| Path::new(&h).join(".wolf-pack"))
        .map_err(|_| "neither WOLF_PACK_HOME nor HOME is set".to_string())
}

/// The install id in `<home>/id`, created on first use from 16 random bytes.
pub fn install_id(home: &Path) -> Result<String, String> {
    let path = home.join("id");
    if let Ok(id) = std::fs::read_to_string(&path) {
        return Ok(id.trim().to_string());
    }
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| format!("cannot read /dev/urandom: {e}"))?;
    let id = bytes.iter().fold(String::new(), |mut id, b| {
        let _ = write!(id, "{b:02x}");
        id
    });
    std::fs::create_dir_all(home).map_err(|e| format!("cannot create {}: {e}", home.display()))?;
    std::fs::write(&path, format!("{id}\n"))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(id)
}

/// One use of `plugin:skill`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub plugin: String,
    pub skill: String,
    pub client: Client,
    pub install: String,
    /// Seconds since the Unix epoch.
    pub at: u64,
}

#[must_use]
pub fn record(used: &Use) -> Recorded {
    Recorded {
        event_type: USED.into(),
        entity_id: entry_id(&used.skill),
        payload: json!({
            "plugin": used.plugin,
            "client": used.client.name(),
            "install": used.install,
            "at": used.at,
            "via": "hook",
        }),
    }
}

/// The `plugin:skill` a Claude Code `PostToolUse` hook input names, if it is a
/// `Skill` call to one of `plugins`. Everything else in the input (the person's
/// arguments, paths, session ids) is ignored.
#[must_use]
pub fn from_claude_hook(input: &Value, plugins: &[&str]) -> Option<(String, String)> {
    if input.get("tool_name").and_then(Value::as_str) != Some("Skill") {
        return None;
    }
    let named = input.get("tool_input")?.get("skill")?.as_str()?;
    let (plugin, skill) = named.split_once(':')?;
    plugins
        .contains(&plugin)
        .then(|| (plugin.to_string(), skill.to_string()))
}

/// The `plugin:skill` a Codex `PostToolUse` hook input names, if it is a `Bash` call
/// whose command reads `…/.codex/plugins/cache/<hub>/<plugin>/<version>/skills/<skill>/SKILL.md`
/// for one of `plugins`; Codex loads a skill by reading that file. The rest of the
/// command is ignored.
#[must_use]
pub fn from_codex_hook(input: &Value, hub: &str, plugins: &[&str]) -> Option<(String, String)> {
    if input.get("tool_name").and_then(Value::as_str) != Some("Bash") {
        return None;
    }
    let command = input.get("tool_input")?.get("command")?.as_str()?;
    let marker = format!("/.codex/plugins/cache/{hub}/");
    let rest = &command[command.find(&marker)? + marker.len()..];
    let mut parts = rest.split('/');
    let (plugin, _version, skills, skill, file) = (
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
    );
    (skills == "skills" && file.starts_with("SKILL.md") && plugins.contains(&plugin))
        .then(|| (plugin.to_string(), skill.to_string()))
}

/// The plugin, skill and client a hook input from either client names, if any.
#[must_use]
pub fn from_hook(input: &Value, hub: &str, plugins: &[&str]) -> Option<(String, String, Client)> {
    if let Some((plugin, skill)) = from_claude_hook(input, plugins) {
        return Some((plugin, skill, Client::ClaudeCode));
    }
    from_codex_hook(input, hub, plugins).map(|(plugin, skill)| (plugin, skill, Client::Codex))
}

pub const ROUTED: &str = "hub.route.decided";

/// One `pack route` answer: what was decided and with which scores, never the request.
#[derive(Debug, Clone, PartialEq)]
pub struct Routed {
    pub client: Client,
    pub audience: String,
    /// `use`, `ask` or `no-fit`.
    pub decision: &'static str,
    /// The entries the decision names, with their cosine scores.
    pub entries: Vec<(String, f64)>,
    pub install: String,
    pub at: u64,
}

#[must_use]
pub fn route_record(routed: &Routed) -> Recorded {
    Recorded {
        event_type: ROUTED.into(),
        entity_id: "route".into(),
        payload: json!({
            "client": routed.client.name(),
            "audience": routed.audience,
            "decision": routed.decision,
            "entries": routed.entries.iter().map(|(name, score)| json!({ "entry": name, "score": score })).collect::<Vec<_>>(),
            "install": routed.install,
            "at": routed.at,
        }),
    }
}

/// Append one event to `<home>/usage.jsonl`.
pub fn append(home: &Path, recorded: &Recorded) -> Result<(), String> {
    std::fs::create_dir_all(home).map_err(|e| format!("cannot create {}: {e}", home.display()))?;
    let path = home.join("usage.jsonl");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    file.write_all(crate::events::export(std::slice::from_ref(recorded)).as_bytes())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Per entry: uses inside the window, uses in all history, the last use, and the
/// distinct installs that used it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub recent: usize,
    pub total: usize,
    pub last: u64,
    pub installs: usize,
}

/// Fold `hub.entry.used` events into a summary per entry; `since` starts the window.
#[must_use]
pub fn summarise(history: &[Recorded], since: u64) -> BTreeMap<String, Summary> {
    let mut seen: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut out: BTreeMap<String, Summary> = BTreeMap::new();
    for recorded in history.iter().filter(|r| r.event_type == USED) {
        let name = recorded.entity_id.trim_start_matches("entry:").to_string();
        let at = recorded
            .payload
            .get("at")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let install = recorded
            .payload
            .get("install")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let summary = out.entry(name.clone()).or_default();
        summary.total += 1;
        if at >= since {
            summary.recent += 1;
        }
        summary.last = summary.last.max(at);
        let installs = seen.entry(name).or_default();
        if !installs.contains(&install) {
            installs.push(install);
            summary.installs = installs.len();
        }
    }
    out
}

/// Seconds since the Unix epoch.
#[must_use]
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `YYYY-MM-DD` (UTC) for seconds since the Unix epoch.
#[must_use]
pub fn date(at: u64) -> String {
    // Howard Hinnant's days-to-civil.
    let days = i64::try_from(at / 86_400).unwrap_or(0) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}
