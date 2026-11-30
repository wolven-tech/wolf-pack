//! The hygiene report's views over recorded use.

use serde_json::json;

use super::client::Client;
use super::events;
use super::hygiene::{Installed, curator, installed_in_claude, installed_in_codex, personal};
use super::store::Recorded;
use super::usage::{Use, record};

const DAY: u64 = 86_400;

fn used(plugin: &str, skill: &str, client: Client, install: &str, at: u64) -> Recorded {
    record(&Use {
        plugin: plugin.into(),
        skill: skill.into(),
        client,
        install: install.into(),
        at,
        via: "hook",
    })
}

#[test]
fn each_client_list_yields_only_this_hubs_plugins() {
    let claude = json!([
        { "id": "trail-pack@howl", "enabled": true },
        { "id": "den-pack@howl", "enabled": false },
        { "id": "hub@other", "enabled": true },
    ]);
    let codex = json!({ "installed": [
        { "pluginId": "trail-pack@howl", "name": "trail-pack", "marketplaceName": "howl", "enabled": true },
        { "pluginId": "hub@other", "name": "hub", "marketplaceName": "other", "enabled": true },
    ] });
    assert_eq!(
        installed_in_claude(&claude, "howl"),
        [
            Installed {
                plugin: "trail-pack".into(),
                client: Client::ClaudeCode,
                enabled: true
            },
            Installed {
                plugin: "den-pack".into(),
                client: Client::ClaudeCode,
                enabled: false
            },
        ]
    );
    assert_eq!(
        installed_in_codex(&codex, "howl"),
        [Installed {
            plugin: "trail-pack".into(),
            client: Client::Codex,
            enabled: true
        }]
    );
}

#[test]
fn the_personal_view_keeps_what_was_used_and_names_the_uninstall_for_the_rest() {
    let installed = [
        Installed {
            plugin: "howl-router".into(),
            client: Client::ClaudeCode,
            enabled: true,
        },
        Installed {
            plugin: "trail-pack".into(),
            client: Client::ClaudeCode,
            enabled: true,
        },
        Installed {
            plugin: "den-pack".into(),
            client: Client::ClaudeCode,
            enabled: true,
        },
        Installed {
            plugin: "den-pack".into(),
            client: Client::Codex,
            enabled: true,
        },
    ];
    let history = [
        used(
            "trail-pack",
            "trail-notes",
            Client::ClaudeCode,
            "a",
            100 * DAY,
        ),
        used("den-pack", "den-lint", Client::ClaudeCode, "a", 10 * DAY),
    ];
    let report = personal(&installed, &history, "howl", 90 * DAY, 30);
    assert!(!report.contains("howl-router"));
    assert!(report.contains("| `trail-pack` | claude-code | 1 | 1970-04-11 | keep | none |"));
    assert!(report.contains(
        "| `den-pack` | claude-code | 0 | 1970-01-11 | uninstall | `claude plugin uninstall den-pack@howl` |"
    ));
    assert!(report.contains("| `den-pack` | codex | 0 | never | no signal |"));

    let mut with_codex = history.to_vec();
    with_codex.push(used(
        "trail-pack",
        "trail-notes",
        Client::Codex,
        "a",
        100 * DAY,
    ));
    let report = personal(&installed, &with_codex, "howl", 90 * DAY, 30);
    assert!(report.contains(
        "| `den-pack` | codex | 0 | never | uninstall | `codex plugin remove den-pack@howl` |"
    ));

    let silent = personal(&installed, &[], "howl", 90 * DAY, 30);
    assert!(!silent.contains("uninstall"));
    assert!(silent.contains(
        "| `trail-pack` | claude-code | 0 | never | no signal | no use of this hub's plugins is recorded here; the hub may not record usage |"
    ));
}

#[test]
fn the_curator_view_never_calls_a_chat_entry_unused() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/howl-plugins/events.jsonl"),
    )
    .unwrap();
    let catalogue = events::catalogue(&events::import(&text).unwrap()).unwrap();
    let report = curator(&catalogue, &[], 90 * DAY, 30);
    assert!(report.contains("| `den-lint` | 0 | 0 | 0 | never | deprecate candidate |"));
    assert!(report.contains(
        "| `trail-notes` | 0 | 0 | 0 | never | unknown: Desktop Chat use is not recorded |"
    ));
    let history = [
        used(
            "trail-pack",
            "trail-notes",
            Client::ClaudeCode,
            "a",
            100 * DAY,
        ),
        used(
            "trail-pack",
            "trail-notes",
            Client::ClaudeCode,
            "b",
            101 * DAY,
        ),
    ];
    let report = curator(&catalogue, &history, 90 * DAY, 30);
    assert!(report.contains("| `trail-notes` | 2 | 2 | 2 | 1970-04-12 | keep |"));
}
