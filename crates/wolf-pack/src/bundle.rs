//! Bundle skills from a git source into a plugin folder.
//!
//! A plugin ships copies, because a marketplace delivers only committed files. The
//! copies keep the installed layout: `skills/<name>/` beside `rules/`, which is where
//! `skills/<group>/<name>` and `rules/` land once installed. So every link resolves as
//! written and nothing is rewritten. A bundle holds each listed skill's folder and
//! every source file those skills link to, followed transitively. A link to a skill
//! outside the bundle, or to a file that does not exist, fails the build.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

/// Plugin-relative path → bytes.
pub type Files = BTreeMap<String, Vec<u8>>;

/// The plugin's own files, never generated and never removed.
const KEPT: [&str; 4] = [".claude-plugin", "plugin.json", "assets", "bundle.json"];

/// The skills a plugin's `bundle.json` lists: `{"skills": ["name", ...]}`.
pub fn spec(plugin: &Path) -> Result<Vec<String>, String> {
    let path = plugin.join("bundle.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{} is not JSON: {e}", path.display()))?;
    json.get("skills")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| format!("{} has no \"skills\" list", path.display()))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("{}: every skill is a string", path.display()))
        })
        .collect()
}

/// Every file a plugin carrying `skills` from `source` should hold.
pub fn build(source: &Path, skills: &[String]) -> Result<Files, String> {
    let wanted: BTreeSet<&str> = skills.iter().map(String::as_str).collect();
    let mut files = Files::new();
    let mut problems = Vec::new();
    let mut queue = VecDeque::new();
    let mut queued = BTreeSet::new();

    for name in skills {
        let Some(dir) = skill_dir(source, name) else {
            problems.push(format!("no skill {name} under skills/<group>/"));
            continue;
        };
        for file in walk(&dir)? {
            let bytes = read(&dir.join(&file))?;
            let installed = format!("skills/{name}/{}", file.display());
            for target in markdown_links(&file, &bytes) {
                match resolve(&installed, &target) {
                    None => {
                        problems.push(format!("{installed}: links outside the source: {target}"));
                    }
                    Some(path) => {
                        if let Some(other) = linked_skill(&path) {
                            let inner = path.splitn(3, '/').nth(2).unwrap_or_default();
                            if other == name.as_str() && !dir.join(inner).is_file() {
                                problems
                                    .push(format!("{installed}: links a missing file: {target}"));
                            } else if !wanted.contains(other) {
                                problems.push(format!(
                                    "{installed}: links skill {other}, which is not in this bundle"
                                ));
                            }
                        } else if !source.join(&path).is_file() {
                            problems.push(format!("{installed}: links a missing file: {target}"));
                        } else if queued.insert(path.clone()) {
                            queue.push_back(path);
                        }
                    }
                }
            }
            files.insert(installed, bytes);
        }
    }

    while let Some(path) = queue.pop_front() {
        let bytes = read(&source.join(&path))?;
        for target in markdown_links(Path::new(&path), &bytes) {
            match resolve(&path, &target) {
                Some(next) if linked_skill(&next).is_some() => problems.push(format!(
                    "{path}: links into skills/, which a plugin lays out differently: {target}"
                )),
                Some(next) if source.join(&next).is_file() => {
                    if queued.insert(next.clone()) {
                        queue.push_back(next);
                    }
                }
                _ => problems.push(format!("{path}: links a missing file: {target}")),
            }
        }
        files.insert(path, bytes);
    }

    if problems.is_empty() {
        Ok(files)
    } else {
        Err(problems.join("\n"))
    }
}

/// Replace a plugin's generated files with `files`, leaving its own files alone.
pub fn write(plugin: &Path, files: &Files) -> Result<(), String> {
    std::fs::create_dir_all(plugin)
        .map_err(|e| format!("cannot create {}: {e}", plugin.display()))?;
    for entry in generated(plugin)? {
        let path = plugin.join(entry);
        let removed = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        removed.map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
    }
    for (relative, bytes) in files {
        let path = plugin.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        std::fs::write(&path, bytes)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Each difference between a plugin's generated files on disk and `files`.
pub fn check(plugin: &Path, files: &Files) -> Result<Vec<String>, String> {
    let mut on_disk = Files::new();
    for entry in generated(plugin)? {
        let path = plugin.join(&entry);
        if path.is_dir() {
            for file in walk(&path)? {
                on_disk.insert(
                    format!("{entry}/{}", file.display()),
                    read(&path.join(&file))?,
                );
            }
        } else {
            on_disk.insert(entry, read(&path)?);
        }
    }
    let mut problems = Vec::new();
    for (path, bytes) in files {
        match on_disk.get(path) {
            None => problems.push(format!("missing: {path}")),
            Some(found) if found != bytes => problems.push(format!("stale: {path}")),
            Some(_) => {}
        }
    }
    for path in on_disk.keys().filter(|p| !files.contains_key(*p)) {
        problems.push(format!("not from the source: {path}"));
    }
    Ok(problems)
}

/// Where `skills/<group>/<name>` is in the source.
fn skill_dir(source: &Path, name: &str) -> Option<PathBuf> {
    let groups = std::fs::read_dir(source.join("skills")).ok()?;
    let mut found: Vec<PathBuf> = groups
        .filter_map(Result::ok)
        .map(|g| g.path().join(name))
        .filter(|d| d.join("SKILL.md").is_file())
        .collect();
    found.sort();
    found.into_iter().next()
}

/// The skill an installed-layout path points into, if any: `skills/<name>/...`.
fn linked_skill(path: &str) -> Option<&str> {
    path.strip_prefix("skills/")?.split('/').next()
}

/// `target` resolved against the folder of `from`; `None` when it climbs above the root.
fn resolve(from: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in target.split('#').next().unwrap_or_default().split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// Relative link targets in a Markdown file, outside code fences and inline code.
fn markdown_links(file: &Path, bytes: &[u8]) -> Vec<String> {
    if file.extension().is_none_or(|e| e != "md") {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(bytes);
    let mut found = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        for (index, segment) in line.split('`').enumerate() {
            if index % 2 == 1 {
                continue;
            }
            let mut rest = segment;
            while let Some(start) = rest.find("](") {
                let after = &rest[start + 2..];
                let end = after.find([')', ' ']).unwrap_or(after.len());
                let target = &after[..end];
                if !(target.is_empty()
                    || target.starts_with('#')
                    || target.contains("://")
                    || target.starts_with("mailto:"))
                {
                    found.push(target.to_string());
                }
                rest = &after[end..];
            }
        }
    }
    found
}

/// Every file under `dir`, relative to it, sorted.
pub(crate) fn walk(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let entries = std::fs::read_dir(&current)
            .map_err(|e| format!("cannot read {}: {e}", current.display()))?;
        for entry in entries {
            let path = entry
                .map_err(|e| format!("cannot read {}: {e}", current.display()))?
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(relative) = path.strip_prefix(dir) {
                found.push(relative.to_path_buf());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The plugin's top-level entries that the bundle generates.
fn generated(plugin: &Path) -> Result<Vec<String>, String> {
    let entries =
        std::fs::read_dir(plugin).map_err(|e| format!("cannot read {}: {e}", plugin.display()))?;
    let mut found: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| !KEPT.contains(&name.as_str()))
        .collect();
    found.sort();
    Ok(found)
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}
