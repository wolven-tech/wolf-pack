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
//!   pack route "<request>" --client <c> --audience <a>   the entry that fits, ask, or none
//!
//! Usage (this machine; `$WOLF_PACK_HOME`, default `~/.wolf-pack`):
//!   pack used <plugin>:<skill> --client <c>     record one use as hub.entry.used
//!   pack used --hook claude-code --plugins <a,b>   the same, from a `PostToolUse` hook on stdin
//!   pack usage [--days <n>]                      uses per entry in the last n days (30)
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
use wolf_pack::{bundle, events, market, source_git, usage};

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
        ["used", "--hook", "claude-code", "--plugins", plugins] => {
            // A hook must never fail the tool call it follows.
            if let Err(message) = used_from_hook(plugins) {
                eprintln!("pack used: {message}");
            }
            Ok(String::new())
        }
        ["used", named, "--client", name] => {
            let (plugin, skill) = named
                .split_once(':')
                .ok_or_else(|| format!("expected <plugin>:<skill>, got {named}"))?;
            used(plugin, skill, client(name)?)
        }
        ["usage"] => usage_table(30),
        ["usage", "--days", days] => usage_table(
            days.parse()
                .map_err(|_| format!("--days takes a number, got {days}"))?,
        ),
        ["submit", dir, rest @ ..] => with_store(target, |store| submit(store, dir, &who(rest))),
        ["review", name, verdict, rest @ ..] => {
            with_store(target, |store| review(store, name, verdict, &who(rest)))
        }
        ["queue"] => with_store(target, |store| queue(store.as_ref())),
        ["index"] => with_store(target, |store| index(store.as_ref())),
        ["route", request, "--client", name, "--audience", audience] => {
            let session = (client(name)?, Audience::parse(audience));
            with_store(target, |store| route(store.as_ref(), request, &session))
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

fn route(store: &dyn Store, request: &str, session: &(Client, Audience)) -> Result<String, String> {
    let catalogue = events::catalogue(&store.history()?)?;
    let hits = prime().search(request, 25)?;
    Ok(
        match router::decide(&hits, &catalogue, session.0, &session.1) {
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
        },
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

fn used(plugin: &str, skill: &str, client: Client) -> Result<String, String> {
    let home = usage::home()?;
    let recorded = usage::record(&usage::Use {
        plugin: plugin.to_string(),
        skill: skill.to_string(),
        client,
        install: usage::install_id(&home)?,
        at: usage::now(),
    });
    usage::append(&home, &recorded)?;
    Ok(format!("recorded {plugin}:{skill} in {}", client.name()))
}

fn used_from_hook(plugins: &str) -> Result<(), String> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|e| format!("cannot read the hook input: {e}"))?;
    let json: serde_json::Value =
        serde_json::from_str(&input).map_err(|e| format!("the hook input is not JSON: {e}"))?;
    let names: Vec<&str> = plugins.split(',').collect();
    if let Some((plugin, skill)) = usage::from_claude_hook(&json, &names) {
        used(&plugin, &skill, Client::ClaudeCode)?;
    }
    Ok(())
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
