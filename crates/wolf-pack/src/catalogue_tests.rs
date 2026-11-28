//! Folding events into the catalogue, and who is offered what.

use super::catalogue::{Audience, Entry, Event, Kind, SourceRef, Status, Verdict, fold};
use super::client::Client;

fn entry(name: &str, audience: Audience, works_with: &[Client]) -> Entry {
    Entry {
        name: name.to_string(),
        description: format!("{name} does one thing"),
        kind: Kind::Skill,
        status: Status::Proposed,
        works_with: works_with.to_vec(),
        audience,
        requires: Vec::new(),
        tags: Vec::new(),
        source: SourceRef {
            adapter: "git".into(),
            path: format!("skills/shared/{name}/SKILL.md"),
        },
    }
}

fn submitted(entry: Entry) -> Event {
    Event::Submitted {
        entry,
        submitter: "ada".into(),
    }
}

fn reviewed(name: &str, verdict: Verdict) -> Event {
    Event::Reviewed {
        name: name.into(),
        verdict,
        reviewer: "grace".into(),
    }
}

#[test]
fn only_accepted_entries_reach_the_catalogue() {
    let events = [
        submitted(entry("notes", Audience::Everyone, &Client::ALL)),
        submitted(entry("lint", Audience::Developers, &Client::ALL)),
        reviewed("notes", Verdict::Accepted),
        reviewed("lint", Verdict::ChangesAsked),
    ];
    let names: Vec<String> = fold(&events).into_iter().map(|e| e.name).collect();
    assert_eq!(names, ["notes"]);
}

#[test]
fn a_later_verdict_replaces_an_earlier_one() {
    let events = [
        submitted(entry("notes", Audience::Everyone, &Client::ALL)),
        reviewed("notes", Verdict::Accepted),
        reviewed("notes", Verdict::Declined),
    ];
    assert!(fold(&events).is_empty());
}

#[test]
fn a_deprecated_entry_stays_listed_but_is_never_offered() {
    let events = [
        submitted(entry("notes", Audience::Everyone, &Client::ALL)),
        reviewed("notes", Verdict::Accepted),
        Event::Deprecated {
            name: "notes".into(),
            reason: "replaced".into(),
        },
    ];
    let catalogue = fold(&events);
    assert_eq!(catalogue[0].status, Status::Deprecated);
    assert!(!catalogue[0].offered(Client::ClaudeCode, &Audience::Everyone));
}

#[test]
fn an_entry_is_offered_only_in_its_clients_and_to_its_audience() {
    let lint = entry(
        "lint",
        Audience::Developers,
        &[Client::ClaudeCode, Client::Codex],
    );
    assert!(lint.offered(Client::Codex, &Audience::Developers));
    assert!(!lint.offered(Client::Codex, &Audience::Everyone));
    assert!(!lint.offered(Client::ClaudeChat, &Audience::Developers));

    let notes = entry("notes", Audience::Everyone, &Client::ALL);
    assert!(notes.offered(Client::ClaudeChat, &Audience::Developers));
}
