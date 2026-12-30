//! How often a daemon is asked for each method, for its log.

use std::{
    collections::BTreeMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use serde_json::Value;

/// How long the counts of one log line go on.
const EVERY: Duration = Duration::from_secs(300);

/// The most names counted apart: a client may send any.
const NAMES: usize = 200;

static COUNTS: Mutex<Option<(Instant, BTreeMap<String, u64>)>> = Mutex::new(None);

/// Counts one of `name`, and logs what the last [`EVERY`] had once it is over.
#[doc(hidden)]
pub fn count(name: String) {
    let mut held = COUNTS.lock().unwrap_or_else(PoisonError::into_inner);
    let (since, counts) = held.get_or_insert_with(|| (Instant::now(), BTreeMap::new()));
    let took = since.elapsed();
    let over = (took >= EVERY).then(|| std::mem::take(counts));
    if over.is_some() {
        *since = Instant::now();
    }
    if counts.len() < NAMES || counts.contains_key(&name) {
        *counts.entry(name).or_default() += 1;
    }
    drop(held);
    if let Some(counts) = over {
        tracing::info!(seconds = took.as_secs(), ?counts, "requests");
    }
}

/// Counts a request, and one for a later page of a list apart.
pub(crate) fn request(method: &str, params: Option<&Value>) {
    let has =
        |key| params.is_some_and(|params| params.get(key).is_some_and(|value| !value.is_null()));
    count(if has("cursor") {
        format!("{method} later page")
    } else if has("follow") {
        format!("{method} follow")
    } else {
        method.to_owned()
    });
}
