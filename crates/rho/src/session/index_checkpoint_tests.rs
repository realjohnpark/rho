use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use rusqlite::Connection;
use tempfile::TempDir;

use super::{checkpoint_in_background, CHECKPOINT_PAGES, INLINE_CHECKPOINT_PAGES};

const TRIPWIRE: Duration = Duration::from_secs(60);
const PAGE_BYTES: u64 = 4096;
const PAGES_PER_COMMIT: i64 = 100;

fn wal_database(path: &Path) -> Connection {
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(&format!(
            "pragma page_size={PAGE_BYTES}; pragma journal_mode=wal;
             pragma synchronous=normal; create table filler(bytes blob);"
        ))
        .unwrap();
    connection
}

fn commit_pages(connection: &Connection, pages: i64) {
    for _ in 0..pages / PAGES_PER_COMMIT {
        connection
            .execute(
                "insert into filler values (zeroblob(?1))",
                [PAGES_PER_COMMIT * PAGE_BYTES as i64],
            )
            .unwrap();
    }
}

fn size(path: &Path) -> u64 {
    fs::metadata(path).unwrap().len()
}

// Covers: a commit that fills the WAL must not checkpoint on its own
// connection, whose mutex every save waits for; and the WAL must stay bounded
// when the thread that checkpoints instead cannot.
// Owner: session index checkpoints
#[test]
fn a_commit_checkpoints_itself_only_when_the_thread_falls_behind() {
    let temp = TempDir::new().unwrap();
    let (database, wal) = (temp.path().join("db"), temp.path().join("db-wal"));
    let mut writer = wal_database(&database);
    checkpoint_in_background(&mut writer, &temp.path().join("missing/db")).unwrap();
    let before = size(&database);

    commit_pages(&writer, i64::from(CHECKPOINT_PAGES) * 2);
    let between = size(&database);
    commit_pages(&writer, i64::from(INLINE_CHECKPOINT_PAGES) * 3);

    let limit = (INLINE_CHECKPOINT_PAGES as u64 + 2 * PAGES_PER_COMMIT as u64) * (PAGE_BYTES + 24);
    assert_eq!((between, size(&wal) <= limit), (before, true));
}

// Covers: the thread a full WAL wakes moves it into the database.
// Owner: session index checkpoints
#[test]
fn a_full_wal_is_checkpointed_on_another_connection() {
    let temp = TempDir::new().unwrap();
    let database = temp.path().join("db");
    let mut writer = wal_database(&database);
    checkpoint_in_background(&mut writer, &database).unwrap();
    let before = size(&database);

    commit_pages(&writer, i64::from(CHECKPOINT_PAGES) * 2);
    let deadline = Instant::now() + TRIPWIRE;
    while size(&database) == before && Instant::now() < deadline {
        std::thread::yield_now();
    }

    assert!(size(&database) > before, "the thread never checkpointed");
}
