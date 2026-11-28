//! pack — build a skill hub from a source of skills.
//!
//! Usage:
//!   pack --version
//!   pack clients
//!   pack install <client> <plugin> <marketplace>
//!
//! `clients` prints what each client can run; `install` prints how a person installs one plugin
//! in one client. The catalogue, router and marketplace commands land with their slices; see
//! `docs/plans/2026-11-28-allsource-hub-design.md`.

mod client;

#[cfg(test)]
mod client_tests;

use std::process::ExitCode;

use client::{Client, Install};

const USAGE: &str =
    "usage: pack --version | pack clients | pack install <client> <plugin> <marketplace>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["--version" | "-V"] => {
            println!("pack {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["clients"] => {
            println!("client\tshell\thooks\tinstall");
            for client in Client::ALL {
                let install = match client.install("<plugin>", "<marketplace>") {
                    Install::Command(_) => "command",
                    Install::Ui(_) => "ui",
                };
                println!(
                    "{}\t{}\t{}\t{install}",
                    client.name(),
                    yes_no(client.has_shell()),
                    yes_no(client.runs_hooks())
                );
            }
            ExitCode::SUCCESS
        }
        ["install", name, plugin, marketplace] => match Client::parse(name) {
            Some(client) => {
                match client.install(plugin, marketplace) {
                    Install::Command(text) | Install::Ui(text) => println!("{text}"),
                }
                ExitCode::SUCCESS
            }
            None => fail(&format!("unknown client {name}\n{USAGE}")),
        },
        _ => fail(USAGE),
    }
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}
