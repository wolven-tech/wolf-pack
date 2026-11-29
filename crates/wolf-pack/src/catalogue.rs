//! Catalogue entries and the events that build them.
//!
//! An entry's current state is a fold over its events; nothing edits an entry in
//! place. Field names follow `docs/concepts/hub-capabilities.md` section 1.

use serde::{Deserialize, Serialize};

use crate::client::Client;

/// What an entry is, as the catalogue lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Skill,
    Hook,
    Plugin,
}

/// Where an entry stands in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Proposed,
    Draft,
    Stable,
    Deprecated,
}

/// Who should be offered an entry. Stored as its label: `everyone`, `developers`
/// or a group name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Audience {
    Everyone,
    Developers,
    /// A named group, as the organisation's identity provider calls it.
    Group(String),
}

impl Audience {
    #[must_use]
    pub fn parse(value: &str) -> Audience {
        match value.trim() {
            "" | "everyone" => Audience::Everyone,
            "developers" => Audience::Developers,
            group => Audience::Group(group.to_string()),
        }
    }

    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Audience::Everyone => "everyone",
            Audience::Developers => "developers",
            Audience::Group(name) => name,
        }
    }
}

impl From<String> for Audience {
    fn from(value: String) -> Self {
        Audience::parse(&value)
    }
}

impl From<Audience> for String {
    fn from(audience: Audience) -> Self {
        audience.label().to_string()
    }
}

/// Where an entry's files live: a source adapter's name and the path inside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceRef {
    pub adapter: String,
    pub path: String,
}

/// One catalogue entry, as the projection shows it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub description: String,
    pub kind: Kind,
    pub status: Status,
    pub works_with: Vec<Client>,
    pub audience: Audience,
    pub requires: Vec<String>,
    pub tags: Vec<String>,
    pub source: SourceRef,
}

impl Entry {
    /// Whether a router in `client` may offer this entry to someone in `audience`.
    #[must_use]
    pub fn offered(&self, client: Client, session: &Audience) -> bool {
        self.status != Status::Deprecated
            && self.works_with.contains(&client)
            && match &self.audience {
                Audience::Everyone => true,
                needed => needed == session,
            }
    }
}

/// Something that happened to an entry. The catalogue is the fold of these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Submitted {
        entry: Entry,
        submitter: String,
    },
    Reviewed {
        name: String,
        verdict: Verdict,
        reviewer: String,
    },
    Deprecated {
        name: String,
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Accepted,
    ChangesAsked,
    Declined,
}

/// The current catalogue: entries that were submitted and accepted, in event order.
#[must_use]
pub fn fold(events: &[Event]) -> Vec<Entry> {
    let mut submitted: Vec<Entry> = Vec::new();
    let mut accepted: Vec<String> = Vec::new();
    for event in events {
        match event {
            Event::Submitted { entry, .. } => {
                submitted.retain(|e| e.name != entry.name);
                submitted.push(entry.clone());
            }
            Event::Reviewed { name, verdict, .. } => {
                accepted.retain(|n| n != name);
                if *verdict == Verdict::Accepted {
                    accepted.push(name.clone());
                }
            }
            Event::Deprecated { name, .. } => {
                if let Some(entry) = submitted.iter_mut().find(|e| &e.name == name) {
                    entry.status = Status::Deprecated;
                }
            }
        }
    }
    submitted
        .into_iter()
        .filter(|e| accepted.contains(&e.name))
        .collect()
}
