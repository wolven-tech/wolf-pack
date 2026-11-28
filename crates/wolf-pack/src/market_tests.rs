//! Marketplace generation against the example distribution in `examples/howl-plugins`.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::bundle;
use super::market::{check, generate, load};

fn dist() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/howl-plugins")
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
    let hub = load(&dist()).unwrap();
    assert_eq!(check(&dist(), &generate(&hub)), Vec::<String>::new());
    for plugin in ["den-pack", "trail-pack"] {
        let dir = dist().join(plugin);
        let files =
            bundle::build(&dist().join("../howl-skills"), &bundle::spec(&dir).unwrap()).unwrap();
        assert_eq!(bundle::check(&dir, &files).unwrap(), Vec::<String>::new());
    }
}

#[test]
fn claude_lists_every_plugin_and_codex_only_what_it_can_run() {
    let files = generate(&load(&dist()).unwrap());
    let claude = json(&files[".claude-plugin/marketplace.json"]);
    let codex = json(&files[".agents/plugins/marketplace.json"]);
    assert_eq!(names(&claude), ["trail-pack", "den-pack", "howl-guard"]);
    assert_eq!(names(&codex), ["trail-pack", "den-pack"]);
    assert_eq!(codex["interface"]["displayName"], "Howl Skills Hub");
}

#[test]
fn both_manifests_of_a_plugin_agree_and_hooks_get_no_codex_manifest() {
    let files = generate(&load(&dist()).unwrap());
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
    let files = generate(&load(&dist()).unwrap());
    let guide = &files["INSTALL.md"];
    assert!(guide.contains("--sparse trail-pack"));
    assert!(guide.contains("--sparse den-pack"));
    assert!(!guide.contains("--sparse howl-guard"));
    assert!(guide.contains("not offered: runs hooks or an output style"));
}
