//! Pick one catalogue entry for a request, from the cosine scores Prime returns.
//!
//! Only entries the catalogue offers this client and audience compete, ranked on
//! the raw cosine (a blended score lifts unrelated entries). Below the floor no
//! entry fits; within the gap of the runner-up the user chooses. Measured on a real
//! 33-entry catalogue: `docs/reports/2026-11-30-routing-thresholds.md`. Re-measure
//! with `pack route --scores` as a catalogue grows.

use crate::catalogue::{Audience, Entry};
use crate::client::Client;

pub const FLOOR: f64 = 0.33;
pub const GAP: f64 = 0.03;

/// The text Prime embeds for an entry: what it is called, what it does, its tags.
#[must_use]
pub fn embedding_text(entry: &Entry) -> String {
    format!(
        "{} ({:?}): {} Tags: {}",
        entry.name,
        entry.kind,
        entry.description,
        entry.tags.join(", ")
    )
}

/// The vector id an entry is indexed under.
#[must_use]
pub fn vector_id(entry_name: &str) -> String {
    format!("entry:{entry_name}")
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    /// One entry fits clearly.
    Use { entry: String, score: f64 },
    /// Two entries fit within the gap of each other: ask which.
    Ask {
        first: (String, f64),
        second: (String, f64),
    },
    /// Nothing reaches the floor; `best` is the closest offered entry, if any.
    NoFit { best: Option<(String, f64)> },
}

/// The entries in `catalogue` offered to `client` and `audience`, best cosine first,
/// from Prime's `(vector id, cosine)` hits.
#[must_use]
pub fn ranked(
    hits: &[(String, f64)],
    catalogue: &[Entry],
    client: Client,
    audience: &Audience,
) -> Vec<(String, f64)> {
    let mut ranked: Vec<(String, f64)> = hits
        .iter()
        .filter_map(|(id, score)| {
            let name = id.strip_prefix("entry:")?;
            catalogue
                .iter()
                .find(|e| e.name == name && e.offered(client, audience))
                .map(|e| (e.name.clone(), *score))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranked
}

/// Decide from Prime's `(vector id, cosine)` hits, keeping only entries in
/// `catalogue` that are offered to `client` and `audience`.
#[must_use]
pub fn decide(
    hits: &[(String, f64)],
    catalogue: &[Entry],
    client: Client,
    audience: &Audience,
) -> Decision {
    match ranked(hits, catalogue, client, audience).as_slice() {
        [] => Decision::NoFit { best: None },
        [best, ..] if best.1 < FLOOR => Decision::NoFit {
            best: Some(best.clone()),
        },
        [best, second, ..] if best.1 - second.1 < GAP => Decision::Ask {
            first: best.clone(),
            second: second.clone(),
        },
        [best, ..] => Decision::Use {
            entry: best.0.clone(),
            score: best.1,
        },
    }
}
