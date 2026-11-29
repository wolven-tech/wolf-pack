//! `AllSource` Prime over HTTP: the vector index the router ranks on.
//!
//! Prime embeds the text itself, so pack sends words, never vectors. One Prime in
//! `--mode http` is the single writer; every session that routes talks to it.

use serde_json::{Value, json};

/// A Prime server, such as `http://localhost:3905`.
pub struct Prime {
    base: String,
}

/// Prime stores a vector under `vec:<id>`; search results carry that form.
const VECTOR_PREFIX: &str = "vec:";

impl Prime {
    #[must_use]
    pub fn new(base: &str) -> Self {
        Prime {
            base: base.trim_end_matches('/').to_string(),
        }
    }

    /// Store, or replace, the vector for `id`, embedded from `text`.
    pub fn upsert(&self, id: &str, text: &str) -> Result<(), String> {
        let body = json!({ "id": id, "text": text });
        self.post("/api/v1/prime/vectors", &body).map(|_| ())
    }

    /// The `top_k` stored vectors nearest to `text`, as `(id, cosine)`, best first.
    pub fn search(&self, text: &str, top_k: usize) -> Result<Vec<(String, f64)>, String> {
        let body = json!({ "text": text, "top_k": top_k });
        let found = self.post("/api/v1/prime/vectors/search", &body)?;
        found
            .get("results")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{} returned no \"results\"", self.base))?
            .iter()
            .map(|hit| {
                let id = hit
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("{}: a result has no id", self.base))?;
                let score = hit
                    .get("score")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| format!("{}: {id} has no score", self.base))?;
                Ok((
                    id.strip_prefix(VECTOR_PREFIX).unwrap_or(id).to_string(),
                    score,
                ))
            })
            .collect()
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let text = ureq::post(&format!("{}{path}", self.base))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .map_err(|e| format!("{}{path}: {e}", self.base))?
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("{}{path}: {e}", self.base))?;
        serde_json::from_str(&text)
            .map_err(|e| format!("{}{path} returned no JSON: {e}", self.base))
    }
}
