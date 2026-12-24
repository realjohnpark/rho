//! Moves the index's checkpoints off the connection every save takes.
//!
//! SQLite's automatic checkpoint runs inside the commit that fills the WAL,
//! so that save waits for the disk while holding the index mutex. Here the
//! commit only wakes a thread, which checkpoints on a connection of its own.

use std::{
    ffi::c_int,
    path::Path,
    sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError},
    thread,
};

use rusqlite::{hooks::Wal, Connection, OpenFlags};

use crate::sqlite_support::{is_lock_contention, BUSY_TIMEOUT};

/// WAL pages at which a commit asks for a checkpoint: SQLite's own default.
const CHECKPOINT_PAGES: c_int = 1000;
/// WAL pages from which each commit checkpoints itself again, so the WAL
/// stays bounded when the thread fails or cannot keep up.
pub(super) const INLINE_CHECKPOINT_PAGES: c_int = 4000;

/// Has `writer`'s commits checkpoint `database` on another thread. Replaces
/// its automatic checkpoint: SQLite keeps both in the one WAL hook, so
/// setting `wal_autocheckpoint` afterwards would undo this.
pub(super) fn checkpoint_in_background(
    writer: &mut Connection,
    database: &Path,
) -> rusqlite::Result<()> {
    let database = database.to_owned();
    let mut checkpointer = None;
    writer.wal_hook(Some(move |wal: &mut Wal, pages: c_int| {
        if pages >= INLINE_CHECKPOINT_PAGES {
            match wal.checkpoint() {
                Ok(()) => {}
                // The thread is at it; a later commit asks again.
                Err(error) if is_lock_contention(&error) => {}
                Err(error) => tracing::warn!(%error, "could not checkpoint the session index"),
            }
        } else if pages >= CHECKPOINT_PAGES {
            wake(&mut checkpointer, &database);
        }
        // An error here would fail a statement that has already committed.
        Ok(())
    }))
}

fn wake(checkpointer: &mut Option<SyncSender<()>>, database: &Path) {
    if checkpointer.is_none() {
        // One wake waits while a checkpoint runs, for what was committed
        // since that one started.
        let (sender, woken) = sync_channel(1);
        let database = database.to_owned();
        let started = thread::Builder::new()
            .name("session-index-checkpoint".to_owned())
            .spawn(move || checkpoint_when_woken(&database, &woken));
        match started {
            Ok(_) => *checkpointer = Some(sender),
            Err(error) => {
                tracing::warn!(%error, "could not start the session index's checkpoint thread");
                return;
            }
        }
    }
    let gone = checkpointer
        .as_ref()
        .is_some_and(|sender| matches!(sender.try_send(()), Err(TrySendError::Disconnected(()))));
    if gone {
        *checkpointer = None;
    }
}

/// Runs until the writer whose hook holds the sender is closed.
fn checkpoint_when_woken(database: &Path, woken: &Receiver<()>) {
    let mut connection = None;
    while woken.recv().is_ok() {
        if let Err(error) = checkpoint(&mut connection, database) {
            tracing::warn!(%error, "could not checkpoint the session index");
            connection = None;
        }
    }
}

fn checkpoint(connection: &mut Option<Connection>, database: &Path) -> rusqlite::Result<()> {
    let connection = match connection {
        Some(connection) => connection,
        None => {
            let opened = Connection::open_with_flags(
                database,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            opened.busy_timeout(BUSY_TIMEOUT)?;
            connection.insert(opened)
        }
    };
    // Passive: the other modes make writers wait.
    connection.query_row("pragma wal_checkpoint(passive)", [], |_| Ok(()))
}

#[cfg(test)]
#[path = "index_checkpoint_tests.rs"]
mod tests;
