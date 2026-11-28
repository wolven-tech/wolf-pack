//! Bundling a git source into a plugin, and the freshness check.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::bundle::{build, check, spec, write};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A throwaway source under the system temp dir, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "wolf-pack-bundle-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).unwrap();
        Scratch(root)
    }

    fn write(&self, path: &str, text: &str) {
        let full = self.0.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, text).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn skill(name: &str, body: &str) -> String {
    format!("---\nname: {name}\ndescription: d\n---\n{body}\n")
}

#[test]
fn the_committed_example_plugin_matches_its_source() {
    let plugin = examples().join("howl-plugins/den-pack");
    let files = build(&examples().join("howl-skills"), &spec(&plugin).unwrap()).unwrap();
    assert_eq!(check(&plugin, &files).unwrap(), Vec::<String>::new());
}

#[test]
fn a_bundle_carries_the_skill_and_every_rule_it_reaches() {
    let files = build(&examples().join("howl-skills"), &["den-lint".to_string()]).unwrap();
    let paths: Vec<&str> = files.keys().map(String::as_str).collect();
    assert_eq!(
        paths,
        [
            "rules/lint-allowances.md",
            "rules/lint-review.md",
            "skills/den-lint/SKILL.md"
        ]
    );
}

#[test]
fn a_link_to_a_skill_outside_the_bundle_is_refused() {
    let source = Scratch::new();
    source.write(
        "skills/shared/a/SKILL.md",
        &skill("a", "See [b](../b/SKILL.md)."),
    );
    source.write("skills/shared/b/SKILL.md", &skill("b", ""));
    assert_eq!(
        build(&source.0, &["a".to_string()]).unwrap_err(),
        "skills/a/SKILL.md: links skill b, which is not in this bundle"
    );
    assert!(build(&source.0, &["a".to_string(), "b".to_string()]).is_ok());
}

#[test]
fn dead_links_are_refused_and_links_in_code_are_not_links() {
    let source = Scratch::new();
    source.write(
        "skills/shared/a/SKILL.md",
        &skill(
            "a",
            "[gone](../../rules/gone.md) [own](references/none.md) `[x](../../rules/x.md)`",
        ),
    );
    assert_eq!(
        build(&source.0, &["a".to_string()]).unwrap_err(),
        "skills/a/SKILL.md: links a missing file: ../../rules/gone.md\nskills/a/SKILL.md: links a missing file: references/none.md"
    );
}

#[test]
fn write_replaces_generated_files_and_keeps_the_plugin_own() {
    let source = Scratch::new();
    source.write("skills/shared/a/SKILL.md", &skill("a", ""));
    let plugin = Scratch::new();
    plugin.write("bundle.json", r#"{"skills": ["a"]}"#);
    plugin.write(".claude-plugin/plugin.json", "{}");
    plugin.write("skills/removed/SKILL.md", "old");

    let files = build(&source.0, &spec(&plugin.0).unwrap()).unwrap();
    write(&plugin.0, &files).unwrap();

    assert!(check(&plugin.0, &files).unwrap().is_empty());
    assert!(plugin.0.join(".claude-plugin/plugin.json").is_file());
    assert!(!plugin.0.join("skills/removed").exists());

    source.write("skills/shared/a/SKILL.md", &skill("a", "changed"));
    let fresh = build(&source.0, &["a".to_string()]).unwrap();
    assert_eq!(
        check(&plugin.0, &fresh).unwrap(),
        ["stale: skills/a/SKILL.md"]
    );
}
