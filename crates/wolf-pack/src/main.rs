//! pack — build a skill hub from a source of skills.
//!
//! Usage:
//!   pack --version
//!   pack clients
//!   pack install <client> <plugin> <marketplace>
//!   pack scan <source-dir> [--client <client> --audience <audience>]
//!   pack bundle [--check] <source-dir> <plugin-dir>
//!   pack market [--check] <dist-dir>
//!
//! `scan` lists a git source's skills as catalogue entries; with `--client` and
//! `--audience` it keeps only what a router in that client would offer that audience.
//! `bundle` writes the skills a plugin's `bundle.json` lists, and every file they
//! link to, into the plugin; with `--check` it writes nothing and fails on a stale copy.
//! `market` writes a distribution's two marketplaces, plugin manifests and install
//! guide from its `hub.json`; `--check` fails on a missing or stale one.

use std::path::Path;
use std::process::ExitCode;

use wolf_pack::catalogue::Audience;
use wolf_pack::client::{Client, Install};
use wolf_pack::{bundle, market, source_git};

const USAGE: &str = "usage: pack --version | pack clients | pack install <client> <plugin> <marketplace> | pack scan <source-dir> [--client <client> --audience <audience>] | pack bundle [--check] <source-dir> <plugin-dir> | pack market [--check] <dist-dir>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["--version" | "-V"] => Ok(format!("pack {}", env!("CARGO_PKG_VERSION"))),
        ["clients"] => Ok(clients()),
        ["install", name, plugin, marketplace] => {
            client(name).map(|c| match c.install(plugin, marketplace) {
                Install::Command(text) | Install::Ui(text) => text,
            })
        }
        ["scan", dir] => scan(dir, None),
        ["scan", dir, "--client", name, "--audience", audience] => {
            client(name).and_then(|c| scan(dir, Some(&(c, Audience::parse(audience)))))
        }
        ["bundle", source, plugin] => run_bundle(source, plugin, false),
        ["bundle", "--check", source, plugin] => run_bundle(source, plugin, true),
        ["market", dist] => run_market(dist, false),
        ["market", "--check", dist] => run_market(dist, true),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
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

fn run_market(dist: &str, check: bool) -> Result<String, String> {
    let dir = Path::new(dist);
    let files = market::generate(&market::load(dir)?);
    if !check {
        market::write(dir, &files)?;
        return Ok(format!("{dist}: wrote {} files", files.len()));
    }
    let problems = market::check(dir, &files);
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

fn client(name: &str) -> Result<Client, String> {
    Client::parse(name).ok_or_else(|| format!("unknown client {name}\n{USAGE}"))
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

fn scan(dir: &str, session: Option<&(Client, Audience)>) -> Result<String, String> {
    let entries = source_git::scan(Path::new(dir))?;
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
    Ok(rows.join("\n"))
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
