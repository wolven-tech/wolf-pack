//! Where catalogue events live: `AllSource` Core embedded in this process, Core over
//! HTTP, or memory for tests. Every backend appends events and returns the hub's
//! history in order; folding that history into a catalogue is `events.rs`'s job,
//! so all three backends give the same catalogue for the same events.

use std::path::Path;

use allsource_core::embedded::{Config, EmbeddedCore, IngestEvent, Query};
use serde_json::Value;

/// Every event type the hub writes starts with this.
pub const PREFIX: &str = "hub.";

/// One stored event, as any backend returns it.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    pub event_type: String,
    pub entity_id: String,
    pub payload: Value,
}

pub trait Store {
    fn append(&mut self, event: &Recorded) -> Result<(), String>;
    /// Every hub event, oldest first.
    fn history(&self) -> Result<Vec<Recorded>, String>;
    /// Make every appended event durable. Call before the process exits.
    fn close(self: Box<Self>) -> Result<(), String>;
}

/// In-memory history, for tests and dry runs.
#[derive(Default)]
pub struct MemoryStore {
    events: Vec<Recorded>,
}

impl Store for MemoryStore {
    fn append(&mut self, event: &Recorded) -> Result<(), String> {
        self.events.push(event.clone());
        Ok(())
    }

    fn history(&self) -> Result<Vec<Recorded>, String> {
        Ok(self.events.clone())
    }

    fn close(self: Box<Self>) -> Result<(), String> {
        Ok(())
    }
}

/// `AllSource` Core in this process, persisting WAL and Parquet under a directory.
pub struct EmbeddedStore {
    runtime: tokio::runtime::Runtime,
    core: EmbeddedCore,
}

impl EmbeddedStore {
    /// Open, or create, the store under `dir`. Opening replays the whole history.
    pub fn open(dir: &Path) -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| format!("cannot start the runtime: {e}"))?;
        let config = Config::builder()
            .data_dir(dir)
            .single_tenant(true)
            .wal_sync_on_write(true)
            .build()
            .map_err(|e| format!("invalid store config: {e}"))?;
        let core = runtime
            .block_on(EmbeddedCore::open(config))
            .map_err(|e| format!("cannot open the store at {}: {e}", dir.display()))?;
        Ok(EmbeddedStore { runtime, core })
    }
}

impl Store for EmbeddedStore {
    fn append(&mut self, event: &Recorded) -> Result<(), String> {
        self.runtime
            .block_on(self.core.ingest(IngestEvent {
                entity_id: &event.entity_id,
                event_type: &event.event_type,
                payload: event.payload.clone(),
                metadata: None,
                tenant_id: None,
            }))
            .map_err(|e| format!("cannot append {}: {e}", event.event_type))
    }

    fn history(&self) -> Result<Vec<Recorded>, String> {
        let events = self
            .runtime
            .block_on(self.core.query(Query::new().event_type_prefix(PREFIX)))
            .map_err(|e| format!("cannot read the history: {e}"))?;
        Ok(events
            .into_iter()
            .map(|e| Recorded {
                event_type: e.event_type,
                entity_id: e.entity_id,
                payload: e.payload,
            })
            .collect())
    }

    fn close(self: Box<Self>) -> Result<(), String> {
        self.runtime
            .block_on(self.core.shutdown())
            .map_err(|e| format!("cannot flush the store: {e}"))
    }
}

/// A running `AllSource` Core, over its HTTP API.
pub struct HttpStore {
    base: String,
    /// Core files an event without a tenant under "default", but a query without
    /// one returns nothing, so every call names the tenant.
    tenant: String,
    /// `Bearer $ALLSOURCE_API_KEY` for the `Authorization` header. Read from the
    /// environment only, so the key never sits in a flag or a process listing.
    /// Core takes the tenant from the key, which overrides `tenant` when they differ.
    auth: Option<String>,
}

/// Events per history page.
const PAGE: usize = 500;

impl HttpStore {
    /// `base` is Core's address, such as `http://localhost:3900`.
    #[must_use]
    pub fn new(base: &str, tenant: &str) -> Self {
        HttpStore {
            base: base.trim_end_matches('/').to_string(),
            tenant: tenant.to_string(),
            auth: std::env::var("ALLSOURCE_API_KEY")
                .ok()
                .filter(|k| !k.is_empty())
                .map(|k| format!("Bearer {k}")),
        }
    }

    fn page(&self, offset: usize) -> Result<Value, String> {
        let mut request = ureq::get(&format!("{}/api/v1/events/query", self.base))
            .query("event_type_prefix", PREFIX)
            .query("tenant_id", &self.tenant)
            .query("limit", PAGE.to_string())
            .query("offset", offset.to_string());
        if let Some(auth) = &self.auth {
            request = request.header("Authorization", auth);
        }
        let text = request
            .call()
            .map_err(|e| format!("cannot read the history from {}: {e}", self.base))?
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("cannot read the history from {}: {e}", self.base))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("{} returned something other than JSON: {e}", self.base))
    }
}

impl Store for HttpStore {
    fn append(&mut self, event: &Recorded) -> Result<(), String> {
        let body = serde_json::json!({
            "event_type": event.event_type,
            "entity_id": event.entity_id,
            "tenant_id": self.tenant,
            "payload": event.payload,
        });
        let mut request = ureq::post(&format!("{}/api/v1/events", self.base))
            .header("Content-Type", "application/json");
        if let Some(auth) = &self.auth {
            request = request.header("Authorization", auth);
        }
        request
            .send(body.to_string())
            .map_err(|e| format!("cannot append {} to {}: {e}", event.event_type, self.base))?;
        Ok(())
    }

    fn history(&self) -> Result<Vec<Recorded>, String> {
        let mut history = Vec::new();
        loop {
            let page = self.page(history.len())?;
            let events = page
                .get("events")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{} returned no \"events\" list", self.base))?;
            for event in events {
                history.push(Recorded {
                    event_type: text_field(event, "event_type")?,
                    entity_id: text_field(event, "entity_id")?,
                    payload: event.get("payload").cloned().unwrap_or(Value::Null),
                });
            }
            let more = page.get("has_more").and_then(Value::as_bool) == Some(true);
            if !more || events.is_empty() {
                return Ok(history);
            }
        }
    }

    fn close(self: Box<Self>) -> Result<(), String> {
        Ok(())
    }
}

fn text_field(event: &Value, key: &str) -> Result<String, String> {
    event
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("an event has no \"{key}\""))
}
