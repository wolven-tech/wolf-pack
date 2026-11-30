//! Routing decisions from cosine hits, with client and audience filters.

use super::catalogue::{Audience, Entry, Kind, SourceRef, Status};
use super::client::Client;
use super::router::{Decision, decide, embedding_text};

fn entry(name: &str, audience: Audience, works_with: &[Client]) -> Entry {
    Entry {
        name: name.into(),
        description: format!("{name} does one thing."),
        kind: Kind::Skill,
        status: Status::Proposed,
        works_with: works_with.to_vec(),
        audience,
        requires: Vec::new(),
        tags: vec!["one".into(), "two".into()],
        source: SourceRef {
            adapter: "git".into(),
            path: format!("skills/shared/{name}/SKILL.md"),
        },
    }
}

fn catalogue() -> Vec<Entry> {
    vec![
        entry("notes", Audience::Everyone, &Client::ALL),
        entry(
            "lint",
            Audience::Developers,
            &[Client::ClaudeCode, Client::Codex],
        ),
        entry("review", Audience::Everyone, &Client::ALL),
    ]
}

fn hits(pairs: &[(&str, f64)]) -> Vec<(String, f64)> {
    pairs
        .iter()
        .map(|(n, s)| (format!("entry:{n}"), *s))
        .collect()
}

#[test]
fn a_clear_best_above_the_floor_is_used() {
    let decision = decide(
        &hits(&[("notes", 0.41), ("review", 0.30)]),
        &catalogue(),
        Client::ClaudeChat,
        &Audience::Everyone,
    );
    assert_eq!(
        decision,
        Decision::Use {
            entry: "notes".into(),
            score: 0.41
        }
    );
}

#[test]
fn two_entries_within_the_gap_are_put_to_the_user() {
    let decision = decide(
        &hits(&[("notes", 0.41), ("review", 0.39)]),
        &catalogue(),
        Client::Codex,
        &Audience::Everyone,
    );
    assert_eq!(
        decision,
        Decision::Ask {
            first: ("notes".into(), 0.41),
            second: ("review".into(), 0.39)
        }
    );
}

#[test]
fn below_the_floor_nothing_fits() {
    let decision = decide(
        &hits(&[("notes", 0.18)]),
        &catalogue(),
        Client::Codex,
        &Audience::Everyone,
    );
    assert_eq!(
        decision,
        Decision::NoFit {
            best: Some(("notes".into(), 0.18))
        }
    );
}

#[test]
fn an_entry_not_offered_here_never_competes() {
    // lint is the best hit, but it is for developers and never runs in Desktop Chat.
    let hits = hits(&[("lint", 0.60), ("notes", 0.35)]);
    assert_eq!(
        decide(
            &hits,
            &catalogue(),
            Client::ClaudeChat,
            &Audience::Developers
        ),
        Decision::Use {
            entry: "notes".into(),
            score: 0.35
        }
    );
    assert_eq!(
        decide(&hits, &catalogue(), Client::Codex, &Audience::Everyone),
        Decision::Use {
            entry: "notes".into(),
            score: 0.35
        }
    );
    assert_eq!(
        decide(&hits, &catalogue(), Client::Codex, &Audience::Developers),
        Decision::Use {
            entry: "lint".into(),
            score: 0.60
        }
    );
}

#[test]
fn hits_for_entries_no_longer_in_the_catalogue_are_ignored() {
    let decision = decide(
        &hits(&[("retired", 0.90)]),
        &catalogue(),
        Client::Codex,
        &Audience::Everyone,
    );
    assert_eq!(decision, Decision::NoFit { best: None });
}

#[test]
fn the_embedded_text_carries_name_kind_description_and_tags() {
    assert_eq!(
        embedding_text(&catalogue()[0]),
        "notes (Skill): notes does one thing. Tags: one, two"
    );
}
