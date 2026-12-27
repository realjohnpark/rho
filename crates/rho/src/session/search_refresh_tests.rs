use std::sync::Barrier;

use pretty_assertions::assert_eq;
use rho_providers::model::Message;
use tempfile::TempDir;

use super::*;
use crate::{app::row_locations, session::Session};

// Covers: a search waiting for all of a long refresh, or not saying that it
// didn't; a cancelled one waiting on; and a refresh that ends with its search,
// so that the next one reads it all again.
// Owner: search index refresh.
#[test]
fn a_search_leaves_a_long_refresh_running() {
    static READING: Barrier = Barrier::new(2);
    let (root, cwd) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let session = Session::create_in_root(root.path(), cwd.path()).unwrap();
    let first = CancellationToken::new();
    let search = |patience, locate, cancellation: &CancellationToken| {
        up_to_date_within(
            patience,
            root.path(),
            /*reconcile*/ false,
            locate,
            cancellation,
        )
    };
    let held: Locate = |rows| {
        READING.wait();
        READING.wait();
        row_locations(rows)
    };

    // The first build, for which no other search would wait.
    search(PATIENCE, row_locations, &first).unwrap();
    session.append_message(&Message::user_text("late")).unwrap();
    let (_, behind) = search(Duration::ZERO, held, &first).unwrap();
    assert!(behind.may_miss_recent);
    READING.wait();
    first.cancel();
    assert!(search(PATIENCE, row_locations, &first).is_err());
    READING.wait();

    let (connection, refresh) = search(PATIENCE, row_locations, &CancellationToken::new()).unwrap();
    assert_eq!((refresh.may_miss_recent, refresh.indexing), (false, false));
    assert_eq!(refresh.files_updated, 0, "the first one read it");
    let messages = connection.query_row("select count(*) from evidence", [], |row| row.get(0));
    assert_eq!(messages, Ok(1));
}

// Covers: each search of an index that is first built, for hours on a large
// store, waiting for that in vain; or one giving up on a short refresh.
// Owner: search index refresh.
#[test]
fn only_the_first_build_is_not_waited_for() {
    let root = TempDir::new().unwrap();
    let connection = search_index::open(root.path()).unwrap();
    let waits = || {
        !turn_patience(&connection, /*reconcile*/ false)
            .unwrap()
            .is_zero()
    };

    let before = waits();
    up_to_date(
        root.path(),
        /*reconcile*/ false,
        row_locations,
        &CancellationToken::new(),
    )
    .unwrap();
    assert_eq!((before, waits()), (false, true));
}

// Covers: a query going on for minutes after its search was cancelled or its
// time was up.
// Owner: search index refresh.
#[test]
fn a_query_ends_with_its_time_or_a_cancel() {
    const ENDLESS: &str =
        "with recursive n(i) as (select 1 union all select i+1 from n) select max(i) from n";
    let root = TempDir::new().unwrap();
    let cancellation = CancellationToken::new();
    let (mut connection, _) = up_to_date(
        root.path(),
        /*reconcile*/ false,
        row_locations,
        &cancellation,
    )
    .unwrap();
    let is_ended = |connection: &Connection| {
        let error = connection.query_row(ENDLESS, [], |_| Ok(())).unwrap_err();
        // Told as why, not as SQLite says it.
        why_ended(error.into())
            .downcast_ref::<rusqlite::Error>()
            .is_none()
    };

    cancellation.cancel();
    assert!(is_ended(&connection));
    end_queries(&mut connection, Duration::ZERO, &CancellationToken::new()).unwrap();
    assert!(is_ended(&connection));
}
