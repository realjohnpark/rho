//! Ends the queries of a lookup that is cancelled or takes too long. One query
//! can read a row of the index for each message that holds a common word, for
//! minutes on a large index, and looks at nothing else meanwhile.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use rho_sdk::CancellationToken;
use rusqlite::Connection;

/// The longest a lookup's queries may take together.
pub(crate) const LONGEST: Duration = Duration::from_secs(60);

/// How many steps of SQLite's machine pass between two looks at whether to
/// stop: some for each row, any of which may wait for a busy disk.
const CHECK_STEPS: i32 = 1_000;

/// Runs `queries` on `connection` for up to `longest`, or until `cancellation`.
pub(crate) fn within<T>(
    longest: Duration,
    connection: &mut Connection,
    cancellation: &CancellationToken,
    queries: impl FnOnce(&mut Connection) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let (started, cancelled) = (Instant::now(), cancellation.clone());
    let ended = Arc::new(AtomicBool::new(false));
    let ends = Arc::clone(&ended);
    let is_over = move || {
        let is_over = cancelled.is_cancelled() || started.elapsed() >= longest;
        ends.fetch_or(is_over, Ordering::Relaxed);
        is_over
    };
    connection.progress_handler(CHECK_STEPS, Some(is_over))?;
    let result = queries(connection);
    connection.progress_handler(0, None::<fn() -> bool>)?;
    result.map_err(|error| {
        if !ended.load(Ordering::Relaxed) {
            error
        } else if cancellation.is_cancelled() {
            anyhow::anyhow!("sessions lookup cancelled")
        } else {
            anyhow::anyhow!(
                "sessions lookup gave up after {} seconds; try rarer words or a narrower scope",
                longest.as_secs()
            )
        }
    })
}

#[cfg(test)]
#[path = "search_limit_tests.rs"]
mod tests;
