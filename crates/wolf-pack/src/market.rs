//! Generate a distribution's marketplaces, plugin manifests and install guide.
//!
//! A distribution folder holds `hub.json` (the marketplace's identity) and one folder
//! per plugin; which plugins exist, and their details, come from `hub.plugin.defined`
//! events (`events.rs`). From them this writes `.claude-plugin/marketplace.json` (every plugin), `.agents/plugins/
//! marketplace.json` (only plugins Codex can run), each plugin's
//! `.claude-plugin/plugin.json` and root `plugin.json` (the Codex display fields), and
//! `INSTALL.md`. Every one of them is generated, so the two marketplaces, the two
//! manifests of a plugin and the Codex sparse-add list cannot disagree.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::client::Client;

/// Distribution-relative path → file contents.
pub type Files = BTreeMap<String, String>;

/// What a plugin carries. Only Claude Code runs hooks and output styles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Content {
    Skills,
    Hooks,
    OutputStyle,
}

impl Content {
    #[must_use]
    pub fn parse(value: &str) -> Option<Content> {
        match value {
            "skills" => Some(Content::Skills),
            "hooks" => Some(Content::Hooks),
            "output-style" => Some(Content::OutputStyle),
            _ => None,
        }
    }

    /// Whether `client` can run this content.
    #[must_use]
    pub fn runs_in(self, client: Client) -> bool {
        match self {
            Content::Skills => true,
            Content::Hooks | Content::OutputStyle => client.runs_hooks(),
        }
    }
}

/// One plugin, as its latest `hub.plugin.defined` event describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plugin {
    pub name: String,
    pub display_name: String,
    pub version: String,
    pub description: String,
    pub category: String,
    pub audience: String,
    pub contains: Vec<Content>,
}

impl Plugin {
    /// Whether every part of the plugin runs in `client`.
    #[must_use]
    pub fn runs_in(&self, client: Client) -> bool {
        self.contains.iter().all(|c| c.runs_in(client))
    }
}

/// A distribution: one marketplace and its plugins.
#[derive(Debug, Clone)]
pub struct Hub {
    /// The marketplace id: the suffix in `<plugin>@<name>`, and Claude's heading.
    pub name: String,
    /// Codex's marketplace title.
    pub display_name: String,
    pub owner: String,
    /// The git URL people add the marketplace from.
    pub repository: String,
    pub brand_color: String,
    pub plugins: Vec<Plugin>,
    /// Plugin name → the skills its `bundle.json` lists, for plugins built from a source.
    pub bundled: BTreeMap<String, Vec<String>>,
    /// `"usage": true` in `hub.json`: the router plugin ships the hook that records
    /// each use of this hub's skills. Off unless the hub asks.
    pub usage: bool,
    /// Where the router's `pack` reads the catalogue, from `hub.json`'s `"store"` (a
    /// path) or `"core"` and `"tenant"`; empty means the default store in the folder
    /// the agent runs in.
    pub catalogue: Vec<String>,
}

impl Hub {
    /// The plugin `pack market` adds to every distribution: a skill that routes a
    /// request to the right entry. It holds only a skill, so every client gets it.
    #[must_use]
    pub fn router(&self) -> Plugin {
        Plugin {
            name: format!("{}-router", self.name),
            display_name: format!("{}: find a skill", self.display_name),
            version: env!("CARGO_PKG_VERSION").to_string(),
            description: format!(
                "Finds the {} skill that fits a request, for your app and role, and loads or installs it.",
                self.display_name
            ),
            category: "Productivity".into(),
            audience: "everyone".into(),
            contains: vec![Content::Skills],
        }
    }
}

/// Read the marketplace's identity from a distribution's `hub.json`, give it the
/// plugins the event history defines, and the skills each plugin bundles.
pub fn load(dist: &Path, plugins: Vec<Plugin>) -> Result<Hub, String> {
    let path = dist.join("hub.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|e| format!("{} is not JSON: {e}", path.display()))?;
    let at = |key: &str| -> Result<String, String> {
        json.get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| format!("{} has no \"{key}\"", path.display()))
    };
    if plugins.is_empty() {
        return Err("no plugin is defined: pack plugin define <name> ...".into());
    }
    let mut bundled = BTreeMap::new();
    for plugin in &plugins {
        let dir = dist.join(&plugin.name);
        if dir.join("bundle.json").is_file() {
            bundled.insert(plugin.name.clone(), crate::bundle::spec(&dir)?);
        }
    }
    Ok(Hub {
        name: at("name")?,
        display_name: at("display_name")?,
        owner: at("owner")?,
        repository: at("repository")?,
        brand_color: at("brand_color")?,
        plugins,
        bundled,
        usage: json.get("usage").and_then(Value::as_bool).unwrap_or(false),
        catalogue: catalogue_flags(&json),
    })
}

/// The `pack` flags naming where the catalogue lives, from `hub.json`.
fn catalogue_flags(json: &Value) -> Vec<String> {
    let text = |key: &str| json.get(key).and_then(Value::as_str).map(str::to_string);
    match (text("store"), text("core"), text("tenant")) {
        (Some(store), _, _) => vec!["--store".into(), store],
        (None, Some(core), tenant) => {
            let mut flags = vec!["--core".into(), core];
            flags.extend(tenant.into_iter().flat_map(|t| ["--tenant".to_string(), t]));
            flags
        }
        _ => Vec::new(),
    }
}

/// Every generated file for `hub`.
#[must_use]
pub fn generate(hub: &Hub) -> Files {
    let mut files = Files::new();
    let router = hub.router();
    let all: Vec<&Plugin> = std::iter::once(&router).chain(&hub.plugins).collect();
    let codex: Vec<&Plugin> = all
        .iter()
        .copied()
        .filter(|p| p.runs_in(Client::Codex))
        .collect();
    files.insert(
        format!("{}/skills/{}/SKILL.md", router.name, hub.name),
        router_skill(hub),
    );
    if hub.usage {
        files.insert(format!("{}/hooks/hooks.json", router.name), usage_hook(hub));
    }

    files.insert(
        ".claude-plugin/marketplace.json".into(),
        pretty(&json!({
            "name": hub.name,
            "owner": { "name": hub.owner },
            "description": format!("{}: every plugin this hub publishes.", hub.display_name),
            "plugins": all.iter().map(|p| json!({
                "name": p.name,
                "source": format!("./{}", p.name),
                "category": p.category,
            })).collect::<Vec<_>>(),
        })),
    );

    files.insert(
        ".agents/plugins/marketplace.json".into(),
        pretty(&json!({
            "name": hub.name,
            "interface": { "displayName": hub.display_name },
            "plugins": codex.iter().map(|p| json!({
                "name": p.name,
                "source": { "source": "local", "path": format!("./{}", p.name) },
                "policy": { "installation": "AVAILABLE", "authentication": "ON_INSTALL" },
                "category": p.category,
            })).collect::<Vec<_>>(),
        })),
    );

    for plugin in &all {
        files.insert(
            format!("{}/.claude-plugin/plugin.json", plugin.name),
            pretty(&json!({
                "name": plugin.name,
                "displayName": plugin.display_name,
                "version": plugin.version,
                "description": plugin.description,
                "author": { "name": hub.owner },
            })),
        );
        if plugin.runs_in(Client::Codex) {
            files.insert(
                format!("{}/plugin.json", plugin.name),
                pretty(&json!({
                    "name": plugin.name,
                    "version": plugin.version,
                    "description": plugin.description,
                    "extensions": { "com.openai": { "interface": {
                        "displayName": plugin.display_name,
                        "shortDescription": plugin.description,
                        "developerName": hub.owner,
                        "category": plugin.category,
                        "brandColor": hub.brand_color,
                    } } },
                })),
            );
        }
    }

    files.insert("INSTALL.md".into(), install_guide(hub, &all, &codex));
    files
}

/// The hook that records each use of one of this hub's plugin skills: a `Skill` call
/// in Claude Code, or a `Bash` read of the skill's `SKILL.md` in Codex. One file serves
/// both clients, so Codex trusts a single hash. `|| true` keeps a missing `pack` from
/// ever surfacing in a session.
fn usage_hook(hub: &Hub) -> String {
    let plugins: Vec<&str> = hub.plugins.iter().map(|p| p.name.as_str()).collect();
    let run = json!([ {
        "type": "command",
        "command": format!(
            "pack used --hook auto --hub {} --plugins {} || true",
            hub.name,
            plugins.join(",")
        ),
        "timeout": 5,
    } ]);
    pretty(&json!({
        "hooks": {
            "PostToolUse": [ { "matcher": "Skill|Bash", "hooks": run } ],
            "UserPromptSubmit": [ { "hooks": run } ],
        }
    }))
}

/// The router's instructions: name the client and audience, run `pack route`, act
/// on the answer. The plugin table lets it install, and lets a client without a
/// shell choose by description instead. The skill takes the hub's name, because a
/// client with two hubs' routers installed picks between them by name first.
fn router_skill(hub: &Hub) -> String {
    let mut lines = vec![
        "---".to_string(),
        format!("name: {}", hub.name),
        format!(
            "description: The {display} ({name}) router. Finds the {display} skill that fits a request and loads or installs it, for this app and the person's role. Use when the person names the {display} or {name}, or asks \"is there a skill for\", \"which skill\" or \"find a skill that\".",
            display = hub.display_name,
            name = hub.name
        ),
        "---".into(),
        String::new(),
        format!("# Find a {} skill", hub.display_name),
        String::new(),
        "Generated by `pack market`; do not edit by hand.".into(),
        String::new(),
        "1. Name your client: `claude-code` (a terminal, or the Claude Desktop Code tab), `codex`".into(),
        "   (Codex CLI, IDE or desktop app), or `claude-chat` (Claude Desktop Chat, Cowork, claude.ai).".into(),
        "2. Name the audience: `developers` when you can run `git rev-parse --is-inside-work-tree` and it".into(),
        "   prints `true`; a group the person names; otherwise `everyone`.".into(),
        format!(
            "3. With a shell, run `pack {}route \"<the request, in the person's words>\" --client <client>",
            hub.catalogue
                .iter()
                .map(|f| if f.contains(' ') { format!("'{f}' ") } else { format!("{f} ") })
                .collect::<String>()
        ),
        format!(
            "   --audience <audience>{}`. Without a shell (`claude-chat`), if the `{}-router` MCP tools are",
            if hub.usage { " --record" } else { "" },
            hub.name
        ),
        "   connected, call `route`, then `get_skill` for the skill it names and follow that, then".into(),
        "   `record_use`. Otherwise, or when `pack` or its Prime cannot be reached, choose from the table".into(),
        "   below by description, keeping to plugins for that audience, and say the hub's router was not".into(),
        "   used.".into(),
        "4. Act on the answer:".into(),
        "   - `use <skill>`: if the skill is already available, follow it. Otherwise find its plugin".into(),
        "     below, ask before installing, then install it the way the table gives for your client and".into(),
        "     say it takes effect in a new session.".into(),
        "   - `ask <a> or <b>`: ask the person which of the two they mean.".into(),
        "   - `no fit`: say no skill in the hub fits.".into(),
        String::new(),
        "| Plugin | Skills | For | Claude Code | Codex | Claude Desktop Chat |".into(),
        "|---|---|---|---|---|---|".into(),
    ];
    for plugin in &hub.plugins {
        let skills = hub
            .bundled
            .get(&plugin.name)
            .map_or("(hand-written)".to_string(), |s| s.join(", "));
        let codex = if plugin.runs_in(Client::Codex) {
            format!("`codex plugin add {}@{}`", plugin.name, hub.name)
        } else {
            "not offered".into()
        };
        let chat = if plugin.runs_in(Client::ClaudeChat) {
            format!("Customize → Plugins → {}", plugin.name)
        } else {
            "not offered".into()
        };
        lines.push(format!(
            "| `{}`: {} | {skills} | {} | `claude plugin install {}@{}` | {codex} | {chat} |",
            plugin.name, plugin.description, plugin.audience, plugin.name, hub.name
        ));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn install_guide(hub: &Hub, all: &[&Plugin], codex: &[&Plugin]) -> String {
    let mut lines = vec![
        format!("# Installing {}", hub.display_name),
        String::new(),
        "Generated by `pack market`; do not edit by hand.".into(),
        String::new(),
        "| Plugin | For | Claude Code | Codex |".into(),
        "|---|---|---|---|".into(),
    ];
    for plugin in all {
        let codex_cell = if plugin.runs_in(Client::Codex) {
            format!("`codex plugin add {}@{}`", plugin.name, hub.name)
        } else {
            "not offered: runs hooks or an output style".to_string()
        };
        lines.push(format!(
            "| {} | {} | `/plugin install {}@{}` | {codex_cell} |",
            plugin.display_name, plugin.audience, plugin.name, hub.name
        ));
    }
    lines.extend([
        String::new(),
        format!(
            "Claude Desktop Chat and Cowork: Customize → Plugins → {}.",
            hub.name
        ),
        String::new(),
        "Add the marketplace to Claude Code once:".into(),
        String::new(),
        "```sh".into(),
        format!("claude plugin marketplace add {}", hub.repository),
        "```".into(),
        String::new(),
        "Codex clones a marketplace with a 30-second limit, so add it with only the folders it needs:"
            .into(),
        String::new(),
        "```sh".into(),
    ]);
    let mut sparse = format!(
        "codex plugin marketplace add {} --sparse .agents/plugins",
        hub.repository
    );
    for plugin in codex {
        sparse = format!("{sparse} \\\n  --sparse {}", plugin.name);
    }
    lines.extend([sparse, "```".into(), String::new()]);
    lines.join("\n")
}

/// Write `files` under `dist`.
pub fn write(dist: &Path, hub: &Hub, files: &Files) -> Result<(), String> {
    let owned = dist.join(hub.router().name);
    if owned.exists() {
        std::fs::remove_dir_all(&owned)
            .map_err(|e| format!("cannot clear {}: {e}", owned.display()))?;
    }
    for (relative, text) in files {
        let path = dist.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Each generated file that is missing under `dist` or differs from `files`, and
/// each file in the router plugin, which `pack market` owns whole, that it did not
/// generate.
#[must_use]
pub fn check(dist: &Path, hub: &Hub, files: &Files) -> Vec<String> {
    let mut problems: Vec<String> = files
        .iter()
        .filter_map(
            |(relative, text)| match std::fs::read_to_string(dist.join(relative)) {
                Err(_) => Some(format!("missing: {relative}")),
                Ok(found) if &found != text => Some(format!("stale: {relative}")),
                Ok(_) => None,
            },
        )
        .collect();
    let router = hub.router().name;
    if let Ok(found) = crate::bundle::walk(&dist.join(&router)) {
        for path in found {
            let relative = format!("{router}/{}", path.to_string_lossy());
            if !files.contains_key(&relative) {
                problems.push(format!("not generated: {relative}"));
            }
        }
    }
    problems
}

fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}
