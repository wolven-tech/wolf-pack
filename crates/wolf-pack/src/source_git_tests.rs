//! The git source adapter against the example source in `examples/howl-skills`.

use std::path::{Path, PathBuf};

use super::catalogue::{Audience, Status};
use super::client::Client;
use super::source_git::scan;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/howl-skills")
}

#[test]
fn every_skill_in_the_example_becomes_a_proposed_entry() {
    let entries = scan(&example()).unwrap();
    let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["first-howl", "den-lint", "trail-notes"]);
    assert!(entries.iter().all(|e| e.status == Status::Proposed));
}

#[test]
fn hub_fields_come_from_frontmatter() {
    let entries = scan(&example()).unwrap();
    let lint = entries.iter().find(|e| e.name == "den-lint").unwrap();
    assert_eq!(lint.audience, Audience::Developers);
    assert_eq!(lint.works_with, [Client::ClaudeCode, Client::Codex]);
    assert_eq!(lint.requires, ["cargo"]);
    assert_eq!(lint.source.path, "skills/shared/den-lint/SKILL.md");

    let onboarding = entries.iter().find(|e| e.name == "first-howl").unwrap();
    assert_eq!(onboarding.audience, Audience::Group("new-joiners".into()));
    assert_eq!(onboarding.works_with, Client::ALL);
}

#[test]
fn a_skill_without_a_description_is_refused_and_named() {
    let root = std::env::temp_dir().join(format!("wolf-pack-scan-{}", std::process::id()));
    let dir = root.join("skills/shared/bare");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("SKILL.md"), "---\nname: bare\n---\n").unwrap();
    let error = scan(&root).unwrap_err();
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(
        error,
        "skills/shared/bare/SKILL.md: frontmatter has no description"
    );
}
