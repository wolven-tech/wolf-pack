//! pack — build a skill hub from a source of skills, catalogued in `AllSource`.
//!
//! Usage: pack [--store <dir> | --core <url> [--tenant <id>]] <command>
//!
//! Catalogue (events in `AllSource`; `--store` is an embedded store, default
//! `.wolf-pack`; `--core` a running Core, e.g. `http://localhost:3900`, tenant
//! `default` unless `--tenant` names one):
//!   pack submit <source-dir> [--as <who>]        a source's skills as hub.entry.submitted
//!   pack review <name> accept|changes|decline [--as <who>]
//!   pack queue                                   every submission and its latest verdict
//!   pack catalogue [--client <c> --audience <a>] accepted entries, optionally filtered
//!   pack plugin define <name> --display-name <..> --version <..> --description <..>
//!        --category <..> --audience <..> --contains skills[,hooks,output-style]
//!   pack market [--check] <dist-dir>             marketplaces from hub.json and the plugins defined
//!   pack import <events.jsonl> | pack export [<events.jsonl>]   move a history between stores
//!
//! Routing (Prime in `--mode http`; `--prime`, default `http://localhost:3905`):
//!   pack index                                   embed every accepted entry in Prime
//!   pack route "<request>" --client <c> --audience <a> [--record | --scores]
//!        the entry that fits, ask, or none; --record appends hub.route.decided
//!        (decision and scores, never the request) to this machine's usage
//!
//! Usage (this machine; `$WOLF_PACK_HOME`, default `~/.wolf-pack`):
//!   pack used <plugin>:<skill> --client <c>     record one use as hub.entry.used
//!   pack used --hook auto --hub <hub> --plugins <a,b>   the same, from a Claude Code or
//!        Codex `PostToolUse` hook on stdin (`--hook claude-code --plugins <a,b>` still works)
//!   pack usage [--days <n>]                      uses per entry in the last n days (30)
//!   pack usage sync                              send uses not yet sent to the store or --core
//!   pack usage import-codex --hub <hub> --plugins <a,b> [--sessions <dir>]
//!        record the reads of the hub's SKILL.md files in Codex's session files
//!        (`$CODEX_HOME/sessions`, default `~/.codex/sessions`); Codex runs no plugin hooks
//!   pack hygiene --hub <name> [--days <n>]       this machine's installed hub plugins against their use
//!   pack hygiene --curator [--days <n>]          every catalogue entry against the uses in the store
//!
//! For clients with no shell (Claude Desktop Chat):
//!   pack mcp <dist-dir>                          an MCP server on stdio for that distribution:
//!        `route` (recorded as claude-chat), `get_skill` (the bundled SKILL.md) and
//!        `record_use`; give it an absolute --store and dist-dir
//!
//! Without a store:
//!   pack --version | pack clients | pack install <client> <plugin> <marketplace>
//!   pack scan <source-dir> [--client <c> --audience <a>]
//!   pack bundle [--check] <source-dir> <plugin-dir>

use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

use wolf_pack::catalogue::{Audience, Entry, Event, Verdict};
use wolf_pack::client::{Client, Install};
use wolf_pack::market::{Content, Plugin};
use wolf_pack::prime::Prime;
use wolf_pack::router::{self, Decision};
use wolf_pack::store::{EmbeddedStore, HttpStore, Store};
use wolf_pack::{bundle, events, hygiene, market, source_git, usage};

const USAGE: &str = "usage: pack [--store <dir> | --core <url>] <submit|review|queue|catalogue|plugin define|market|import|export|scan|bundle|clients|install|--version> ... (see pack --help)";

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let (target, args) = split_store_flags(&raw);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&target, &args) {
        Ok(text) => {
            if !text.is_empty() {
                println!("{text}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

enum Target {
    Embedded(String),
    Core { url: String, tenant: String },
}

/// The Prime the routing commands use; set by `--prime`.
static PRIME: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn prime() -> Prime {
    Prime::new(PRIME.get().map_or("http://localhost:3905", String::as_str))
}

fn split_store_flags(raw: &[String]) -> (Target, Vec<String>) {
    let mut store = ".wolf-pack".to_string();
    let mut core: Option<String> = None;
    let mut tenant = "default".to_string();
    let mut rest = Vec::new();
    let mut iter = raw.iter();
    while let Some(arg) = iter.next() {
        match (arg.as_str(), iter.clone().next()) {
            ("--store", Some(dir)) => {
                store.clone_from(dir);
                iter.next();
            }
            ("--prime", Some(url)) => {
                let _ = PRIME.set(url.clone());
                iter.next();
            }
            ("--core", Some(url)) => {
                core = Some(url.clone());
                iter.next();
            }
            ("--tenant", Some(id)) => {
                tenant.clone_from(id);
                iter.next();
            }
            _ => rest.push(arg.clone()),
        }
    }
    let target = match core {
        Some(url) => Target::Core { url, tenant },
        None => Target::Embedded(store),
    };
    (target, rest)
}

fn open(target: &Target) -> Result<Box<dyn Store>, String> {
    Ok(match target {
        Target::Embedded(dir) => Box::new(EmbeddedStore::open(Path::new(dir))?),
        Target::Core { url, tenant } => Box::new(HttpStore::new(url, tenant)),
    })
}

fn run(target: &Target, args: &[&str]) -> Result<String, String> {
    match args {
        ["--version" | "-V"] => Ok(format!("pack {}", env!("CARGO_PKG_VERSION"))),
        ["--help" | "-h"] => Ok(include_str!("main.rs")
            .lines()
            .take_while(|l| l.starts_with("//!"))
            .map(|l| l.trim_start_matches("//!").trim_start_matches(' '))
            .collect::<Vec<_>>()
            .join("\n")),
        ["clients"] => Ok(clients()),
        ["install", name, plugin, marketplace] => {
            client(name).map(|c| match c.install(plugin, marketplace) {
                Install::Command(text) | Install::Ui(text) => text,
            })
        }
        ["scan", dir, rest @ ..] => {
            let entries = source_git::scan(Path::new(dir))?;
            Ok(table(&entries, session(rest)?.as_ref()))
        }
        ["bundle", source, plugin] => run_bundle(source, plugin, false),
        ["bundle", "--check", source, plugin] => run_bundle(source, plugin, true),
        ["used" | "usage" | "hygiene", ..] => run_usage(target, args),
        ["mcp", dist] => serve_mcp(target, dist),
        ["submit", dir, rest @ ..] => with_store(target, |store| submit(store, dir, &who(rest))),
        ["review", name, verdict, rest @ ..] => {
            with_store(target, |store| review(store, name, verdict, &who(rest)))
        }
        ["queue"] => with_store(target, |store| queue(store.as_ref())),
        ["index"] => with_store(target, |store| index(store.as_ref())),
        [
            "route",
            request,
            "--client",
            name,
            "--audience",
            audience,
            rest @ ..,
        ] => {
            let session = (client(name)?, Audience::parse(audience));
            if rest == ["--scores"] {
                return with_store(target, |store| {
                    route_scores(store.as_ref(), request, &session)
                });
            }
            let record = match rest {
                [] => false,
                ["--record"] => true,
                _ => return Err(USAGE.to_string()),
            };
            with_store(target, |store| {
                route(store.as_ref(), request, &session, record)
            })
        }
        ["catalogue", rest @ ..] => {
            let filter = session(rest)?;
            with_store(target, |store| {
                Ok(table(
                    &events::catalogue(&store.history()?)?,
                    filter.as_ref(),
                ))
            })
        }
        ["plugin", "define", name, rest @ ..] => {
            let plugin = plugin_from_flags(name, rest)?;
            with_store(target, |store| {
                store.append(&events::define(&plugin))?;
                Ok(format!("defined plugin {name} {}", plugin.version))
            })
        }
        ["market", dist] => with_store(target, |store| run_market(store.as_ref(), dist, false)),
        ["market", "--check", dist] => {
            with_store(target, |store| run_market(store.as_ref(), dist, true))
        }
        ["import", file] => {
            let text =
                std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
            let history = events::import(&text)?;
            with_store(target, |store| {
                for event in &history {
                    store.append(event)?;
                }
                Ok(format!("imported {} events", history.len()))
            })
        }
        ["export"] => with_store(target, |store| {
            Ok(events::export(&store.history()?).trim_end().to_string())
        }),
        ["export", file] => with_store(target, |store| {
            let history = store.history()?;
            std::fs::write(file, events::export(&history))
                .map_err(|e| format!("cannot write {file}: {e}"))?;
            Ok(format!("exported {} events to {file}", history.len()))
        }),
        _ => Err(USAGE.to_string()),
    }
}

/// The MCP tools for a client with no shell, recorded as `claude-chat`: routing over
/// the store's catalogue, and the skills a distribution's plugins bundle.
struct ChatTools<'a> {
    target: &'a Target,
    dist: &'a Path,
    hub: market::Hub,
}

impl ChatTools<'_> {
    /// The plugin that bundles `skill`.
    fn plugin_of(&self, skill: &str) -> Option<&str> {
        self.hub
            .bundled
            .iter()
            .find(|(_, skills)| skills.iter().any(|s| s == skill))
            .map(|(plugin, _)| plugin.as_str())
    }
}

impl wolf_pack::mcp::Tools for ChatTools<'_> {
    fn route(&self, request: &str, audience: &str) -> Result<String, String> {
        let session = (Client::ClaudeChat, Audience::parse(audience));
        let answer = with_store(self.target, |store| {
            route(store.as_ref(), request, &session, true)
        })?;
        let named = answer
            .strip_prefix("use ")
            .and_then(|rest| rest.split('\t').next());
        Ok(
            match named.and_then(|skill| Some((skill, self.plugin_of(skill)?))) {
                Some((skill, plugin)) => format!(
                    "{answer}\nplugin: {plugin}; call get_skill with \"{skill}\" for its instructions"
                ),
                None => answer,
            },
        )
    }

    fn get_skill(&self, skill: &str) -> Result<String, String> {
        let plugin = self
            .plugin_of(skill)
            .ok_or_else(|| format!("{skill} is not a skill of this hub's plugins"))?;
        let path = self
            .dist
            .join(plugin)
            .join("skills")
            .join(skill)
            .join("SKILL.md");
        std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    }

    fn record_use(&self, skill: &str) -> Result<String, String> {
        let plugin = self
            .plugin_of(skill)
            .ok_or_else(|| format!("{skill} is not a skill of this hub's plugins"))?;
        used(plugin, skill, Client::ClaudeChat, "mcp")
    }
}

/// Serve the MCP router for the distribution in `dist` on stdin and stdout until
/// stdin closes.
fn serve_mcp(target: &Target, dist: &str) -> Result<String, String> {
    use std::io::{BufRead, Write};
    let dist = Path::new(dist);
    let store = open(target)?;
    let hub = market::load(dist, events::plugins(&store.history()?)?);
    store.close()?;
    let tools = ChatTools {
        target,
        dist,
        hub: hub?,
    };
    let hub = tools.hub.name.clone();
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|e| format!("cannot read stdin: {e}"))?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = wolf_pack::mcp::handle(&line, &hub, &tools) {
            writeln!(out, "{reply}")
                .and_then(|()| out.flush())
                .map_err(|e| format!("cannot write stdout: {e}"))?;
        }
    }
    Ok(String::new())
}

/// `pack used`, `pack usage` and `pack hygiene`.
fn run_usage(target: &Target, args: &[&str]) -> Result<String, String> {
    match args {
        ["used", "--hook", "claude-code", "--plugins", plugins] => {
            // A hook must never fail the tool call it follows.
            if let Err(message) = used_from_hook("", plugins) {
                eprintln!("pack used: {message}");
            }
            Ok(String::new())
        }
        ["used", "--hook", "auto", "--hub", hub, "--plugins", plugins] => {
            if let Err(message) = used_from_hook(hub, plugins) {
                eprintln!("pack used: {message}");
            }
            Ok(String::new())
        }
        ["used", named, "--client", name] => {
            let (plugin, skill) = named
                .split_once(':')
                .ok_or_else(|| format!("expected <plugin>:<skill>, got {named}"))?;
            used(plugin, skill, client(name)?, "manual")
        }
        [
            "usage",
            "import-codex",
            "--hub",
            hub,
            "--plugins",
            plugins,
            rest @ ..,
        ] => {
            let sessions = match rest {
                [] => codex_sessions_dir()?,
                ["--sessions", dir] => std::path::PathBuf::from(dir),
                _ => return Err(USAGE.to_string()),
            };
            import_codex(&sessions, hub, plugins)
        }
        ["usage"] => usage_table(30),
        ["usage", "--days", days] => usage_table(number(days)?),
        ["usage", "sync"] => with_store(target, |store| usage_sync(store, target)),
        ["hygiene", "--hub", hub] => hygiene_personal(hub, 30),
        ["hygiene", "--hub", hub, "--days", days] => hygiene_personal(hub, number(days)?),
        ["hygiene", "--curator"] => with_store(target, |store| hygiene_curator(store.as_ref(), 30)),
        ["hygiene", "--curator", "--days", days] => {
            let days = number(days)?;
            with_store(target, |store| hygiene_curator(store.as_ref(), days))
        }
        _ => Err(USAGE.to_string()),
    }
}

/// Run `action` against the store, then close it so every write is durable.
fn with_store(
    target: &Target,
    action: impl FnOnce(&mut Box<dyn Store>) -> Result<String, String>,
) -> Result<String, String> {
    let mut store = open(target)?;
    let result = action(&mut store);
    store.close()?;
    result
}

fn submit(store: &mut Box<dyn Store>, dir: &str, submitter: &str) -> Result<String, String> {
    let known = events::review_queue(&store.history()?)?;
    let mut added = Vec::new();
    for entry in source_git::scan(Path::new(dir))? {
        if known.iter().any(|(e, _)| e == &entry) {
            continue;
        }
        added.push(entry.name.clone());
        store.append(&events::record(&Event::Submitted {
            entry,
            submitter: submitter.to_string(),
        }))?;
    }
    Ok(if added.is_empty() {
        "nothing new to submit".into()
    } else {
        format!("submitted: {}", added.join(", "))
    })
}

fn review(
    store: &mut Box<dyn Store>,
    name: &str,
    verdict: &str,
    reviewer: &str,
) -> Result<String, String> {
    let verdict = match verdict {
        "accept" => Verdict::Accepted,
        "changes" => Verdict::ChangesAsked,
        "decline" => Verdict::Declined,
        other => {
            return Err(format!(
                "unknown verdict {other}: accept, changes or decline"
            ));
        }
    };
    if !events::review_queue(&store.history()?)?
        .iter()
        .any(|(e, _)| e.name == name)
    {
        return Err(format!("nothing named {name} was submitted"));
    }
    store.append(&events::record(&Event::Reviewed {
        name: name.to_string(),
        verdict,
        reviewer: reviewer.to_string(),
    }))?;
    Ok(format!("{name}: {verdict:?}"))
}

fn index(store: &dyn Store) -> Result<String, String> {
    let catalogue = events::catalogue(&store.history()?)?;
    let prime = prime();
    for entry in &catalogue {
        prime.upsert(
            &router::vector_id(&entry.name),
            &router::embedding_text(entry),
        )?;
    }
    Ok(format!("indexed {} entries in Prime", catalogue.len()))
}

fn route(
    store: &dyn Store,
    request: &str,
    session: &(Client, Audience),
    record: bool,
) -> Result<String, String> {
    let catalogue = events::catalogue(&store.history()?)?;
    let hits = prime().search(request, 25)?;
    let decision = router::decide(&hits, &catalogue, session.0, &session.1);
    if record && let Err(message) = record_route(&decision, session) {
        eprintln!("pack route: not recorded: {message}");
    }
    Ok(match decision {
        Decision::Use { entry, score } => format!("use {entry}\t{score:.3}"),
        Decision::Ask { first, second } => format!(
            "ask {} ({:.3}) or {} ({:.3})",
            first.0, first.1, second.0, second.1
        ),
        Decision::NoFit {
            best: Some((closest, cosine)),
        } => format!(
            "no fit; closest {closest} at {cosine:.3}, below {}",
            router::FLOOR
        ),
        Decision::NoFit { best: None } => "no fit; nothing offered here".into(),
    })
}

/// The five best offered entries and their cosine, for checking why `route` decided.
fn route_scores(
    store: &dyn Store,
    request: &str,
    session: &(Client, Audience),
) -> Result<String, String> {
    let catalogue = events::catalogue(&store.history()?)?;
    let hits = prime().search(request, 25)?;
    Ok(router::ranked(&hits, &catalogue, session.0, &session.1)
        .iter()
        .take(5)
        .map(|(entry, score)| format!("{entry}\t{score:.3}"))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Append the decision as `hub.route.decided`; the request itself is never kept.
fn record_route(decision: &Decision, session: &(Client, Audience)) -> Result<(), String> {
    let (label, entries) = match decision {
        Decision::Use { entry, score } => ("use", vec![(entry.clone(), *score)]),
        Decision::Ask { first, second } => ("ask", vec![first.clone(), second.clone()]),
        Decision::NoFit { best } => ("no-fit", best.iter().cloned().collect()),
    };
    let home = usage::home()?;
    usage::append(
        &home,
        &usage::route_record(&usage::Routed {
            client: session.0,
            audience: session.1.label().to_string(),
            decision: label,
            entries,
            install: usage::install_id(&home)?,
            at: usage::now(),
        }),
    )
}

fn queue(store: &dyn Store) -> Result<String, String> {
    let mut rows = vec!["name\tverdict\taudience\tsource".to_string()];
    for (entry, verdict) in events::review_queue(&store.history()?)? {
        let verdict = verdict.map_or("in review".to_string(), |v| format!("{v:?}"));
        rows.push(format!(
            "{}\t{verdict}\t{}\t{}",
            entry.name,
            entry.audience.label(),
            entry.source.path
        ));
    }
    Ok(rows.join("\n"))
}

fn plugin_from_flags(name: &str, flags: &[&str]) -> Result<Plugin, String> {
    let value = |flag: &str| {
        flags
            .windows(2)
            .find(|pair| pair[0] == flag)
            .map(|pair| pair[1].to_string())
            .ok_or_else(|| format!("plugin define needs {flag} <value>"))
    };
    let contains = value("--contains")?
        .split(',')
        .map(|c| {
            Content::parse(c.trim())
                .ok_or_else(|| format!("unknown content {c}: skills, hooks or output-style"))
        })
        .collect::<Result<_, _>>()?;
    Ok(Plugin {
        name: name.to_string(),
        display_name: value("--display-name")?,
        version: value("--version")?,
        description: value("--description")?,
        category: value("--category")?,
        audience: value("--audience")?,
        contains,
    })
}

fn run_market(store: &dyn Store, dist: &str, check: bool) -> Result<String, String> {
    let dir = Path::new(dist);
    let hub = market::load(dir, events::plugins(&store.history()?)?)?;
    let files = market::generate(&hub);
    if !check {
        market::write(dir, &hub, &files)?;
        return Ok(format!("{dist}: wrote {} files", files.len()));
    }
    let problems = market::check(dir, &hub, &files);
    if problems.is_empty() {
        Ok(format!(
            "{dist}: {} generated files are current",
            files.len()
        ))
    } else {
        Err(format!(
            "{}\nregenerate: pack market {dist}",
            problems.join("\n")
        ))
    }
}

fn run_bundle(source: &str, plugin: &str, check: bool) -> Result<String, String> {
    let plugin_dir = Path::new(plugin);
    let files = bundle::build(Path::new(source), &bundle::spec(plugin_dir)?)?;
    if !check {
        bundle::write(plugin_dir, &files)?;
        return Ok(format!("{plugin}: wrote {} files", files.len()));
    }
    let problems = bundle::check(plugin_dir, &files)?;
    if problems.is_empty() {
        Ok(format!("{plugin}: {} files match the source", files.len()))
    } else {
        Err(format!(
            "{}\nregenerate: pack bundle {source} {plugin}",
            problems.join("\n")
        ))
    }
}

fn used(plugin: &str, skill: &str, client: Client, via: &'static str) -> Result<String, String> {
    let home = usage::home()?;
    let recorded = usage::record(&usage::Use {
        plugin: plugin.to_string(),
        skill: skill.to_string(),
        client,
        install: usage::install_id(&home)?,
        at: usage::now(),
        via,
    });
    usage::append(&home, &recorded)?;
    Ok(format!("recorded {plugin}:{skill} in {}", client.name()))
}

/// Record the use a hook input names. An empty `hub` reads Claude Code input only.
fn used_from_hook(hub: &str, plugins: &str) -> Result<(), String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| format!("cannot read the hook input: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&input).map_err(|e| format!("the hook input is not JSON: {e}"))?;
    let names: Vec<&str> = plugins.split(',').collect();
    let found = if hub.is_empty() {
        usage::from_claude_hook(&json, &names).map(|(p, s)| (p, s, Client::ClaudeCode))
    } else {
        usage::from_hook(&json, hub, &names)
    };
    if let Some((plugin, skill, client)) = found {
        used(&plugin, &skill, client, "hook")?;
    }
    Ok(())
}

/// `$CODEX_HOME/sessions`, else `~/.codex/sessions`.
fn codex_sessions_dir() -> Result<std::path::PathBuf, String> {
    let home = std::env::var("CODEX_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|_| {
            std::env::var("HOME")
                .map(|h| Path::new(&h).join(".codex"))
                .map_err(|_| "neither CODEX_HOME nor HOME is set".to_string())
        })?;
    Ok(home.join("sessions"))
}

/// Record each read of this hub's `SKILL.md` files found in Codex's session files,
/// skipping tool calls an earlier import already recorded.
fn import_codex(sessions: &Path, hub: &str, plugins: &str) -> Result<String, String> {
    let names: Vec<&str> = plugins.split(',').collect();
    let home = usage::home()?;
    let install = usage::install_id(&home)?;
    let mut known: Vec<String> = local_uses()?
        .iter()
        .filter_map(|r| r.payload.get("ref").and_then(serde_json::Value::as_str))
        .map(str::to_string)
        .collect();
    let (mut files, mut added) = (0, 0);
    for path in bundle::walk(sessions)? {
        let rollout = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("rollout-"));
        let jsonl = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("jsonl"));
        if !(rollout && jsonl) {
            continue;
        }
        files += 1;
        let text = std::fs::read_to_string(sessions.join(&path))
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        for read in usage::codex_session_reads(&text, hub, &names) {
            if read.call.is_empty() || known.contains(&read.call) {
                continue;
            }
            usage::append(&home, &usage::record_session(&read, &install))?;
            known.push(read.call);
            added += 1;
        }
    }
    Ok(format!(
        "read {files} Codex sessions in {}: {added} new uses",
        sessions.display()
    ))
}

fn number(text: &str) -> Result<u64, String> {
    text.parse()
        .map_err(|_| format!("--days takes a number, got {text}"))
}

/// This machine's recorded uses, oldest first; none when nothing was recorded.
fn local_uses() -> Result<Vec<wolf_pack::store::Recorded>, String> {
    match std::fs::read_to_string(usage::home()?.join("usage.jsonl")) {
        Ok(text) => events::import(&text),
        Err(_) => Ok(Vec::new()),
    }
}

/// Append the local uses not yet sent to `target`, remembering how far each target got.
fn usage_sync(store: &mut Box<dyn Store>, target: &Target) -> Result<String, String> {
    let home = usage::home()?;
    let key = match target {
        Target::Embedded(dir) => format!("store:{dir}"),
        Target::Core { url, tenant } => format!("core:{url}#{tenant}"),
    };
    let path = home.join("usage.synced");
    let mut sent: serde_json::Map<String, serde_json::Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let done = sent
        .get(&key)
        .and_then(serde_json::Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0);
    let uses = local_uses()?;
    for recorded in uses.iter().skip(done) {
        store.append(recorded)?;
    }
    let count = uses.len().saturating_sub(done);
    sent.insert(key, serde_json::json!(uses.len()));
    std::fs::write(&path, serde_json::Value::Object(sent).to_string())
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(format!("sent {count} events, {} in all", uses.len()))
}

/// Run a client's plugin list and parse its JSON; `None` when the client is not here.
/// The child is killed and reaped if it outlives 30 seconds.
fn plugin_list(program: &str, args: &[&str]) -> Option<serde_json::Value> {
    let mut child = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    // Drained while the child runs, so a list larger than the pipe buffer cannot stall it.
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        stdout.read_to_string(&mut out).map(|_| out)
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return None;
            }
        }
    }
    let out = reader.join().ok()?.ok()?;
    serde_json::from_str(&out).ok()
}

fn hygiene_personal(hub: &str, days: u64) -> Result<String, String> {
    let mut installed = Vec::new();
    let mut seen = Vec::new();
    if let Some(list) = plugin_list("claude", &["plugin", "list", "--json"]) {
        installed.extend(hygiene::installed_in_claude(&list, hub));
        seen.push("Claude Code");
    }
    if let Some(list) = plugin_list("codex", &["plugin", "list", "--json"]) {
        installed.extend(hygiene::installed_in_codex(&list, hub));
        seen.push("Codex");
    }
    let since = usage::now().saturating_sub(days * 86_400);
    Ok(format!(
        "# {hub}: installed plugins against use on this machine\n\nRead: {}; uses from {}.\n\n{}",
        if seen.is_empty() {
            "no client found".into()
        } else {
            seen.join(" and ")
        },
        usage::home()?.join("usage.jsonl").display(),
        hygiene::personal(&installed, &local_uses()?, hub, since, days)
    ))
}

fn hygiene_curator(store: &dyn Store, days: u64) -> Result<String, String> {
    let history = store.history()?;
    let since = usage::now().saturating_sub(days * 86_400);
    Ok(format!(
        "# Catalogue entries against recorded use\n\nUses are the `hub.entry.used` events in this store; run `pack usage import-codex` and `pack usage sync` on each machine first. Desktop Chat use is not recorded.\n\n{}",
        hygiene::curator(&events::catalogue(&history)?, &history, since, days)
    ))
}

fn usage_table(days: u64) -> Result<String, String> {
    let path = usage::home()?.join("usage.jsonl");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Ok(format!("no usage recorded in {}", path.display()));
    };
    let since = usage::now().saturating_sub(days * 86_400);
    let mut rows = vec![format!("entry\tlast {days} days\tall\tlast used\tinstalls")];
    for (name, s) in usage::summarise(&events::import(&text)?, since) {
        rows.push(format!(
            "{name}\t{}\t{}\t{}\t{}",
            s.recent,
            s.total,
            usage::date(s.last),
            s.installs
        ));
    }
    Ok(rows.join("\n"))
}

/// `--as <who>`, else `$USER`, else "unknown".
fn who(flags: &[&str]) -> String {
    flags
        .windows(2)
        .find(|pair| pair[0] == "--as")
        .map(|pair| pair[1].to_string())
        .or_else(|| std::env::var("USER").ok())
        .unwrap_or_else(|| "unknown".into())
}

fn session(flags: &[&str]) -> Result<Option<(Client, Audience)>, String> {
    match flags {
        [] => Ok(None),
        ["--client", name, "--audience", audience] => {
            Ok(Some((client(name)?, Audience::parse(audience))))
        }
        _ => Err(format!(
            "expected --client <client> --audience <audience>\n{USAGE}"
        )),
    }
}

fn client(name: &str) -> Result<Client, String> {
    Client::parse(name).ok_or_else(|| format!("unknown client {name}\n{USAGE}"))
}

fn table(entries: &[Entry], session: Option<&(Client, Audience)>) -> String {
    let mut rows = vec!["name\taudience\tworks with\tsource".to_string()];
    for entry in entries {
        if let Some((client, audience)) = session
            && !entry.offered(*client, audience)
        {
            continue;
        }
        let works_with: Vec<&str> = entry.works_with.iter().map(|c| c.name()).collect();
        rows.push(format!(
            "{}\t{}\t{}\t{}",
            entry.name,
            entry.audience.label(),
            works_with.join(","),
            entry.source.path
        ));
    }
    rows.join("\n")
}

fn clients() -> String {
    let mut rows = vec!["client\tshell\thooks\tinstall".to_string()];
    for client in Client::ALL {
        let install = match client.install("<plugin>", "<marketplace>") {
            Install::Command(_) => "command",
            Install::Ui(_) => "ui",
        };
        rows.push(format!(
            "{}\t{}\t{}\t{install}",
            client.name(),
            yes_no(client.has_shell()),
            yes_no(client.runs_hooks())
        ));
    }
    rows.join("\n")
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
