//! Usage capture and the per-entry fold.

use serde_json::json;

use super::client::Client;
use super::events;
use super::usage::{
    Routed, Use, append, date, from_claude_hook, from_codex_hook, from_hook, install_id, record,
    route_record, summarise,
};

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("wolf-pack-usage-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn hook(skill: &str) -> serde_json::Value {
    json!({
        "session_id": "s-1",
        "transcript_path": "/home/someone/.claude/projects/p/s-1.jsonl",
        "cwd": "/home/someone/work",
        "hook_event_name": "PostToolUse",
        "tool_name": "Skill",
        "tool_input": { "skill": skill, "args": "the person's own words" },
    })
}

#[test]
fn a_hook_input_yields_only_the_plugin_and_skill_of_this_hub() {
    let plugins = ["trail-pack", "den-pack"];
    assert_eq!(
        from_claude_hook(&hook("trail-pack:trail-notes"), &plugins),
        Some(("trail-pack".into(), "trail-notes".into()))
    );
    assert_eq!(from_claude_hook(&hook("other-pack:notes"), &plugins), None);
    assert_eq!(from_claude_hook(&hook("probe-notes"), &plugins), None);
    let mut bash = hook("trail-pack:trail-notes");
    bash["tool_name"] = json!("Bash");
    assert_eq!(from_claude_hook(&bash, &plugins), None);
}

fn codex(command: &str) -> serde_json::Value {
    json!({ "tool_name": "Bash", "tool_input": { "command": command }, "cwd": "/home/someone/work" })
}

#[test]
fn a_codex_read_of_a_hub_skill_counts_and_nothing_else_does() {
    let plugins = ["trail-pack", "den-pack"];
    let read = "/bin/zsh -lc \"sed -n '1,240p' /home/someone/.codex/plugins/cache/howl/trail-pack/0.1.0/skills/trail-notes/SKILL.md\"";
    assert_eq!(
        from_codex_hook(&codex(read), "howl", &plugins),
        Some(("trail-pack".into(), "trail-notes".into()))
    );
    assert_eq!(
        from_hook(&codex(read), "howl", &plugins),
        Some(("trail-pack".into(), "trail-notes".into(), Client::Codex))
    );
    let other_hub = read.replace("/cache/howl/", "/cache/other/");
    assert_eq!(from_codex_hook(&codex(&other_hub), "howl", &plugins), None);
    let claude_cache = read.replace("/.codex/", "/.claude/");
    assert_eq!(
        from_codex_hook(&codex(&claude_cache), "howl", &plugins),
        None
    );
    let rule = read.replace("skills/trail-notes/SKILL.md", "rules/lint.md");
    assert_eq!(from_codex_hook(&codex(&rule), "howl", &plugins), None);
    assert_eq!(
        from_codex_hook(&codex("git status"), "howl", &plugins),
        None
    );
    assert_eq!(
        from_hook(&hook("den-pack:den-lint"), "howl", &plugins),
        Some(("den-pack".into(), "den-lint".into(), Client::ClaudeCode))
    );
}

#[test]
fn a_route_decision_keeps_the_scores_and_never_the_request() {
    let recorded = route_record(&Routed {
        client: Client::Codex,
        audience: "developers".into(),
        decision: "use",
        entries: vec![("den-lint".into(), 0.737)],
        install: "abc".into(),
        at: 7,
    });
    assert_eq!(recorded.event_type, "hub.route.decided");
    assert_eq!(
        recorded.payload,
        json!({ "client": "codex", "audience": "developers", "decision": "use",
                "entries": [ { "entry": "den-lint", "score": 0.737 } ], "install": "abc", "at": 7 })
    );
}

#[test]
fn a_recorded_use_carries_no_words_and_no_paths() {
    let recorded = record(&Use {
        plugin: "trail-pack".into(),
        skill: "trail-notes".into(),
        client: Client::ClaudeCode,
        install: "abc".into(),
        at: 1_764_460_800,
    });
    assert_eq!(recorded.event_type, "hub.entry.used");
    assert_eq!(recorded.entity_id, "entry:trail-notes");
    assert_eq!(
        recorded.payload,
        json!({ "plugin": "trail-pack", "client": "claude-code", "install": "abc", "at": 1_764_460_800_u64, "via": "hook" })
    );
}

#[test]
fn the_install_id_is_written_once_and_reused() {
    let home = scratch("id");
    let first = install_id(&home).unwrap();
    assert_eq!(first.len(), 32);
    assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(install_id(&home).unwrap(), first);
    assert_ne!(install_id(&scratch("id-other")).unwrap(), first);
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn appended_uses_import_back_and_fold_per_entry() {
    let home = scratch("fold");
    let day = 86_400;
    let uses = [
        ("trail-notes", "a", 100 * day),
        ("trail-notes", "b", 130 * day),
        ("trail-notes", "a", 131 * day),
        ("den-lint", "a", 10 * day),
    ];
    for (skill, install, at) in uses {
        append(
            &home,
            &record(&Use {
                plugin: "p".into(),
                skill: skill.into(),
                client: Client::Codex,
                install: install.into(),
                at,
            }),
        )
        .unwrap();
    }
    let text = std::fs::read_to_string(home.join("usage.jsonl")).unwrap();
    let summary = summarise(&events::import(&text).unwrap(), 120 * day);
    let trail = &summary["trail-notes"];
    assert_eq!((trail.recent, trail.total, trail.installs), (2, 3, 2));
    assert_eq!(trail.last, 131 * day);
    let den = &summary["den-lint"];
    assert_eq!((den.recent, den.total, den.installs), (0, 1, 1));
    std::fs::remove_dir_all(&home).unwrap();
}

#[test]
fn dates_are_utc_calendar_days() {
    assert_eq!(date(0), "1970-01-01");
    assert_eq!(date(1_764_460_800), "2025-11-30");
    assert_eq!(date(951_782_400), "2000-02-29");
}
