//! Marketplace generation against the example distribution in `examples/howl-plugins`.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::bundle;
use super::events;
use super::market::{Hub, check, generate, load, write};

fn dist() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/howl-plugins")
}

/// The example hub: `hub.json`'s identity and the plugins its event history defines.
fn hub() -> Hub {
    let text = std::fs::read_to_string(dist().join("events.jsonl")).unwrap();
    let plugins = events::plugins(&events::import(&text).unwrap()).unwrap();
    load(&dist(), plugins).unwrap()
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn names(marketplace: &Value) -> Vec<&str> {
    marketplace["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect()
}

#[test]
fn the_committed_example_distribution_is_current() {
    let hub = hub();
    assert_eq!(check(&dist(), &hub, &generate(&hub)), Vec::<String>::new());
    for plugin in ["den-pack", "trail-pack"] {
        let dir = dist().join(plugin);
        let files =
            bundle::build(&dist().join("../howl-skills"), &bundle::spec(&dir).unwrap()).unwrap();
        assert_eq!(bundle::check(&dir, &files).unwrap(), Vec::<String>::new());
    }
}

#[test]
fn claude_lists_every_plugin_and_codex_only_what_it_can_run() {
    let files = generate(&hub());
    let claude = json(&files[".claude-plugin/marketplace.json"]);
    let codex = json(&files[".agents/plugins/marketplace.json"]);
    assert_eq!(
        names(&claude),
        ["howl-router", "trail-pack", "den-pack", "howl-guard"]
    );
    assert_eq!(names(&codex), ["howl-router", "trail-pack", "den-pack"]);
    assert_eq!(codex["interface"]["displayName"], "Howl Skills Hub");
}

#[test]
fn the_router_skill_routes_with_pack_and_lists_every_plugin_to_install() {
    let files = generate(&hub());
    let skill = &files["howl-router/skills/howl/SKILL.md"];
    assert!(skill.starts_with("---\nname: howl\ndescription: The Howl Skills Hub (howl) router."));
    assert!(skill.contains("Use when the person names the Howl Skills Hub or howl,"));
    assert!(skill.contains("pack route \"<the request, in the person's words>\""));
    assert!(skill.contains(
        "| `den-pack`: Workspace lints for Rust repositories, with the allowance rules they follow. | den-lint | developers | `claude plugin install den-pack@howl` | `codex plugin add den-pack@howl` | Customize → Plugins → den-pack |"
    ));
    assert!(skill.contains("| (hand-written) | developers | `claude plugin install howl-guard@howl` | not offered | not offered |"));
    assert!(files.contains_key("howl-router/plugin.json"));
}

#[test]
fn the_usage_hook_ships_only_when_the_hub_asks_for_it() {
    let mut hub = hub();
    hub.usage = false;
    let files = generate(&hub);
    assert!(!files.contains_key("howl-router/hooks/hooks.json"));
    assert!(!files["howl-router/skills/howl/SKILL.md"].contains("--record"));
    hub.usage = true;
    let files = generate(&hub);
    let hooks = json(&files["howl-router/hooks/hooks.json"]);
    let post = &hooks["hooks"]["PostToolUse"][0];
    assert_eq!(post["matcher"], "Skill|Bash");
    assert_eq!(
        post["hooks"][0]["command"],
        "pack used --hook auto --hub howl --plugins trail-pack,den-pack,howl-guard || true"
    );
    assert_eq!(
        hooks["hooks"]["UserPromptSubmit"][0]["hooks"], post["hooks"],
        "a skill typed as a slash command never reaches the Skill tool"
    );
    assert!(files["howl-router/skills/howl/SKILL.md"].contains("--audience <audience> --record`"));
}

#[test]
fn the_router_reads_the_catalogue_hub_json_names() {
    let mut hub = hub();
    assert!(generate(&hub)["howl-router/skills/howl/SKILL.md"].contains("run `pack route \""));
    hub.catalogue = vec!["--store".into(), "/srv/howl store".into()];
    assert!(
        generate(&hub)["howl-router/skills/howl/SKILL.md"]
            .contains("run `pack --store '/srv/howl store' route \"")
    );
}

#[test]
fn a_leftover_file_in_the_router_plugin_fails_the_check_and_write_clears_it() {
    let hub = hub();
    let files = generate(&hub);
    let out = std::env::temp_dir().join(format!("wolf-pack-market-{}", std::process::id()));
    let leftover = out.join("howl-router/skills/route/SKILL.md");
    std::fs::create_dir_all(leftover.parent().unwrap()).unwrap();
    std::fs::write(&leftover, "an earlier router skill").unwrap();
    for (relative, text) in &files {
        let path = out.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    assert_eq!(
        check(&out, &hub, &files),
        ["not generated: howl-router/skills/route/SKILL.md"]
    );
    write(&out, &hub, &files).unwrap();
    assert!(!leftover.exists());
    assert_eq!(check(&out, &hub, &files), Vec::<String>::new());
    std::fs::remove_dir_all(&out).unwrap();
}

#[test]
fn both_manifests_of_a_plugin_agree_and_hooks_get_no_codex_manifest() {
    let files = generate(&hub());
    let claude = json(&files["den-pack/.claude-plugin/plugin.json"]);
    let codex = json(&files["den-pack/plugin.json"]);
    assert_eq!(claude["name"], codex["name"]);
    assert_eq!(claude["version"], codex["version"]);
    assert_eq!(
        codex["extensions"]["com.openai"]["interface"]["developerName"],
        "Howl Pack"
    );
    assert!(files.contains_key("howl-guard/.claude-plugin/plugin.json"));
    assert!(!files.contains_key("howl-guard/plugin.json"));
}

#[test]
fn the_install_guide_sparse_adds_exactly_the_codex_plugins() {
    let files = generate(&hub());
    let guide = &files["INSTALL.md"];
    assert!(guide.contains("--sparse trail-pack"));
    assert!(guide.contains("--sparse den-pack"));
    assert!(!guide.contains("--sparse howl-guard"));
    assert!(guide.contains("not offered: runs hooks or an output style"));
}

#[test]
fn a_hub_with_no_plugin_defined_is_refused() {
    assert_eq!(
        load(&dist(), Vec::new()).unwrap_err(),
        "no plugin is defined: pack plugin define <name> ..."
    );
}
