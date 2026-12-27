//! Brings the search index up to date on a thread of its own, for which a
//! search waits only so long. With many sessions at work one refresh can take
//! minutes. It goes on to its end, so the next one starts from what it read.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use rho_sdk::CancellationToken;
use rusqlite::{Connection, ErrorCode};

use super::search_index::{self, Locate, Refresh};
use crate::sqlite_support::{is_lock_contention, BUSY_TIMEOUT};

/// How long a search waits before it answers from what the index holds.
#[cfg(not(test))]
const PATIENCE: Duration = Duration::from_secs(3);
/// Tests expect what they just saved, however busy the machine is.
#[cfg(test)]
const PATIENCE: Duration = Duration::from_secs(60);

/// The longest the queries of one search may take together. One can read a row
/// for each message that holds a common word, for minutes on a large index.
const LONGEST: Duration = Duration::from_secs(10 * 60);

/// The search index of session root `root` with every change up to this call,
/// for as long as that takes with `reconcile`, or else within [`PATIENCE`].
/// When it takes longer or fails, the index as it is, with `may_miss_recent`.
/// Its queries end with `cancellation` or after [`LONGEST`] ([`why_ended`]).
pub(crate) fn up_to_date(
    root: &Path,
    reconcile: bool,
    locate: Locate,
    cancellation: &CancellationToken,
) -> anyhow::Result<(Connection, Refresh)> {
    let patience = if reconcile { Duration::MAX } else { PATIENCE };
    up_to_date_within(patience, root, reconcile, locate, cancellation)
}

fn up_to_date_within(
    patience: Duration,
    root: &Path,
    reconcile: bool,
    locate: Locate,
    cancellation: &CancellationToken,
) -> anyhow::Result<(Connection, Refresh)> {
    /// How often the wait looks for the end of the refresh, or a cancel.
    const POLL: Duration = Duration::from_millis(10);
    let asked = Instant::now();
    // Before the refresh, which may hold the lock that a first open needs.
    let mut connection = search_index::open(root)?;
    let of = root.to_owned();
    let ends = if reconcile {
        cancellation.clone()
    } else {
        // Others wait for this refresh too.
        CancellationToken::new()
    };
    let refreshing = std::thread::Builder::new()
        .name("session-search-refresh".into())
        .spawn(move || {
            search_index::open(&of)
                .and_then(|mut connection| {
                    search_index::refresh(&mut connection, &of, reconcile, locate, &ends)
                })
                .inspect_err(|error| {
                    if !is_lock_contention(error.as_ref()) {
                        tracing::warn!(%error, "could not refresh the sessions search index");
                    }
                })
                .ok()
        })?;
    while !refreshing.is_finished() && asked.elapsed() < patience {
        anyhow::ensure!(!cancellation.is_cancelled(), "sessions lookup cancelled");
        std::thread::sleep(POLL);
    }
    let refreshed = if refreshing.is_finished() {
        refreshing.join().ok().flatten()
    } else {
        None
    };
    let mut refresh = refreshed.unwrap_or(Refresh {
        may_miss_recent: true,
        ..Refresh::default()
    });
    refresh.indexing = !search_index::complete(&connection)?;
    end_queries(&mut connection, LONGEST, cancellation)?;
    Ok((connection, refresh))
}

/// How long a refresh waits for the one under way: not at all for the first
/// build, which takes far longer than a search waits, so searches meanwhile
/// answer at once.
pub(super) fn turn_patience(
    connection: &Connection,
    reconcile: bool,
) -> rusqlite::Result<Duration> {
    let is_built = "select exists(select 1 from cursor)";
    Ok(if reconcile {
        Duration::MAX
    } else if connection.query_row(is_built, [], |row| row.get(0))? {
        BUSY_TIMEOUT
    } else {
        Duration::ZERO
    })
}

fn end_queries(
    connection: &mut Connection,
    longest: Duration,
    cancellation: &CancellationToken,
) -> rusqlite::Result<()> {
    /// Steps of SQLite's machine between two looks, some for each row.
    const STEPS: i32 = 1_000;
    let (started, cancelled) = (Instant::now(), cancellation.clone());
    let is_over = move || cancelled.is_cancelled() || started.elapsed() >= longest;
    connection.progress_handler(STEPS, Some(is_over))
}

/// `error` of a query on the connection of [`up_to_date`], or why it was ended.
pub(crate) fn why_ended(error: anyhow::Error) -> anyhow::Error {
    let code = error
        .downcast_ref()
        .and_then(rusqlite::Error::sqlite_error_code);
    if code != Some(ErrorCode::OperationInterrupted) {
        return error;
    }
    anyhow::anyhow!(
        "sessions lookup was cancelled or took over {} minutes; try rarer words or a narrower scope",
        LONGEST.as_secs() / 60
    )
}

#[cfg(test)]
#[path = "search_refresh_tests.rs"]
mod tests;
