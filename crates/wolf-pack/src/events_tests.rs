//! Hub events through the stores, and the folds that read them back.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::catalogue::{Event, Status, Verdict};
use super::events::{self, catalogue, export, import, plugins, review_queue};
use super::market::{self, Content, Plugin};
use super::source_git;
use super::store::{EmbeddedStore, MemoryStore, Recorded, Store};

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn submissions() -> Vec<Recorded> {
    source_git::scan(&examples().join("howl-skills"))
        .unwrap()
        .into_iter()
        .map(|entry| {
            events::record(&Event::Submitted {
                entry,
                submitter: "ada".into(),
            })
        })
        .collect()
}

fn verdict(name: &str, verdict: Verdict) -> Recorded {
    events::record(&Event::Reviewed {
        name: name.into(),
        verdict,
        reviewer: "grace".into(),
    })
}

fn plugin(name: &str, version: &str) -> Plugin {
    Plugin {
        name: name.into(),
        display_name: name.into(),
        version: version.into(),
        description: "d".into(),
        category: "Coding".into(),
        audience: "everyone".into(),
        contains: vec![Content::Skills],
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn scratch() -> PathBuf {
    std::env::temp_dir().join(format!(
        "wolf-pack-store-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

#[test]
fn the_catalogue_holds_only_what_review_accepted() {
    let mut history = submissions();
    history.push(verdict("trail-notes", Verdict::Accepted));
    history.push(verdict("den-lint", Verdict::ChangesAsked));
    let names: Vec<String> = catalogue(&history)
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    assert_eq!(names, ["trail-notes"]);

    let queue = review_queue(&history).unwrap();
    let verdicts: Vec<(&str, Option<Verdict>)> =
        queue.iter().map(|(e, v)| (e.name.as_str(), *v)).collect();
    assert_eq!(
        verdicts,
        [
            ("first-howl", None),
            ("den-lint", Some(Verdict::ChangesAsked)),
            ("trail-notes", Some(Verdict::Accepted)),
        ]
    );
}

#[test]
fn deprecation_folds_through_the_store_encoding() {
    let mut history = submissions();
    history.push(verdict("trail-notes", Verdict::Accepted));
    history.push(events::record(&Event::Deprecated {
        name: "trail-notes".into(),
        reason: "replaced".into(),
    }));
    assert_eq!(catalogue(&history).unwrap()[0].status, Status::Deprecated);
}

#[test]
fn the_latest_plugin_definition_wins_and_keeps_its_place() {
    let history = vec![
        events::define(&plugin("a", "0.1.0")),
        events::define(&plugin("b", "0.1.0")),
        events::define(&plugin("a", "0.2.0")),
    ];
    let found: Vec<(String, String)> = plugins(&history)
        .unwrap()
        .into_iter()
        .map(|p| (p.name, p.version))
        .collect();
    assert_eq!(
        found,
        [
            ("a".to_string(), "0.2.0".to_string()),
            ("b".to_string(), "0.1.0".to_string())
        ]
    );
}

#[test]
fn an_export_imports_back_to_the_same_history() {
    let mut history = submissions();
    history.push(verdict("den-lint", Verdict::Accepted));
    history.push(events::define(&plugin("den-pack", "0.1.0")));
    assert_eq!(import(&export(&history)).unwrap(), history);
    assert_eq!(
        import("{\"event_type\":\"order.placed\",\"entity_id\":\"o\",\"payload\":{}}").unwrap_err(),
        "line 1: order.placed is not a hub event"
    );
}

#[test]
fn the_embedded_allsource_store_keeps_the_history_across_reopen() {
    let dir = scratch();
    let mut history = submissions();
    history.push(verdict("den-lint", Verdict::Accepted));

    let mut store: Box<dyn Store> = Box::new(EmbeddedStore::open(&dir).unwrap());
    for event in &history {
        store.append(event).unwrap();
    }
    store.close().unwrap();

    let reopened: Box<dyn Store> = Box::new(EmbeddedStore::open(&dir).unwrap());
    let read = reopened.history().unwrap();
    reopened.close().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    assert_eq!(read, history);
    let names: Vec<String> = catalogue(&read)
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    assert_eq!(names, ["den-lint"]);
}

#[test]
fn the_example_history_regenerates_the_committed_distribution() {
    let dist = examples().join("howl-plugins");
    let text = std::fs::read_to_string(dist.join("events.jsonl")).unwrap();
    let mut store = MemoryStore::default();
    for event in import(&text).unwrap() {
        store.append(&event).unwrap();
    }
    let history = store.history().unwrap();
    let hub = market::load(&dist, plugins(&history).unwrap()).unwrap();
    assert_eq!(
        market::check(&dist, &hub, &market::generate(&hub)),
        Vec::<String>::new()
    );
}
