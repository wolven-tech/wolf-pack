//! Source adapter for a git repository laid out as `skills/<group>/<name>/SKILL.md`.
//!
//! Each skill becomes a Proposed entry: a source says what exists, review says what
//! the catalogue accepts. Frontmatter carries the Agent Skills fields (`name`,
//! `description`) and optional hub fields: `audience`, `works-with`, `requires`, `tags`.
//! Without `works-with` a skill works in every client, since a skill needs no hooks.

use std::path::Path;

use crate::catalogue::{Audience, Entry, Kind, SourceRef, Status};
use crate::client::Client;

pub const ADAPTER: &str = "git";

/// Every skill under `root/skills`, sorted by group then name.
pub fn scan(root: &Path) -> Result<Vec<Entry>, String> {
    let skills = root.join("skills");
    let mut entries = Vec::new();
    for group in sorted_dirs(&skills)? {
        for dir in sorted_dirs(&group)? {
            let file = dir.join("SKILL.md");
            if !file.is_file() {
                continue;
            }
            let text = std::fs::read_to_string(&file)
                .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
            let relative = file
                .strip_prefix(root)
                .unwrap_or(&file)
                .to_string_lossy()
                .into_owned();
            entries.push(entry(&text, &relative)?);
        }
    }
    Ok(entries)
}

fn entry(text: &str, path: &str) -> Result<Entry, String> {
    let front = frontmatter(text).ok_or_else(|| format!("{path}: no frontmatter"))?;
    let name = field(front, "name").ok_or_else(|| format!("{path}: frontmatter has no name"))?;
    let description = field(front, "description")
        .ok_or_else(|| format!("{path}: frontmatter has no description"))?;

    let works_with = match field(front, "works-with") {
        None => Client::ALL.to_vec(),
        Some(list) => split(&list)
            .iter()
            .map(|n| Client::parse(n).ok_or_else(|| format!("{path}: unknown client {n}")))
            .collect::<Result<_, _>>()?,
    };

    Ok(Entry {
        name,
        description,
        kind: Kind::Skill,
        status: Status::Proposed,
        works_with,
        audience: Audience::parse(&field(front, "audience").unwrap_or_default()),
        requires: split(&field(front, "requires").unwrap_or_default()),
        tags: split(&field(front, "tags").unwrap_or_default()),
        source: SourceRef {
            adapter: ADAPTER.to_string(),
            path: path.to_string(),
        },
    })
}

fn frontmatter(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---\n")?;
    let end = rest.find("\n---")?;
    Some(&rest[..end])
}

/// A one-line `key: value` scalar, quotes stripped.
fn field(front: &str, key: &str) -> Option<String> {
    front.lines().find_map(|line| {
        let value = line.strip_prefix(key)?.strip_prefix(':')?.trim();
        Some(value.trim_matches(|c| c == '"' || c == '\'').to_string())
    })
}

fn split(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn sorted_dirs(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let read = std::fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    let mut dirs: Vec<_> = read
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    Ok(dirs)
}
