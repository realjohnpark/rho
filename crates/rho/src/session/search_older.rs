//! The search index `search.sqlite3` of rho before `search-11.sqlite3`, which
//! kept the text too. While the first build of the new one runs, searches find
//! in it the sessions that the new one lacks. Our own builds keep
//! it, for going back to that rho.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::OpenError;
use crate::sqlite_support::{OwnerOnlySqlite, ParentDirectoryPrivacy};

/// The layouts whose sessions and anchors are those of today.
const LAYOUTS: std::ops::RangeInclusive<u32> = 9..=10;

pub(in crate::session) fn path(root: &Path) -> PathBuf {
    root.join("search.sqlite3")
}

fn open(root: &Path) -> anyhow::Result<Option<Connection>> {
    let privacy = ParentDirectoryPrivacy::EnforcePrivate;
    let older = OwnerOnlySqlite::open_existing(path(root), privacy, |_| Ok::<_, OpenError>(()))?;
    Ok(older.map(OwnerOnlySqlite::into_connection))
}

/// Has the searches of `connection` find in the older index, if there is one,
/// what the new one lacks. Its rows and sessions get negative numbers there.
pub(in crate::session) fn attach(connection: &Connection, root: &Path) -> anyhow::Result<()> {
    let Some(older) = open(root)? else {
        return Ok(());
    };
    let layout = older.query_row("pragma user_version", [], |row| row.get(0))?;
    if LAYOUTS.contains(&layout) {
        connection.execute("attach ?1 as older", [path(root).to_string_lossy()])?;
        connection.execute_batch(
            "create temp view files as
                 select number,key,path,id,cwd,worktree,repo,person_facing,bot from main.files
                 union all
                 select -rowid,key,path,id,cwd,worktree,repo,person_facing,bot from older.files f
                 where not exists (select 1 from main.files where key=f.key);",
        )?;
    }
    Ok(())
}

/// SQL that adds to a select of matches of ?1, with their row, session and
/// score, then `columns`, those in the older index, if one is [`attach`]ed.
pub(in crate::session) fn or_matches(
    connection: &Connection,
    columns: &str,
    predicate: &str,
) -> rusqlite::Result<String> {
    let is_attached = "select exists (select 1 from pragma_database_list where name='older')";
    if !connection.query_row(is_attached, [], |row| row.get(0))? {
        return Ok(String::new());
    }
    Ok(format!(
        " union all
          select -evidence.rowid, -f.rowid, bm25(evidence_fts) {columns}
          from older.evidence_fts join older.evidence on evidence.rowid=evidence_fts.rowid
          join older.files f on f.key=evidence.session
          where evidence_fts match ?1 and {predicate}
                and not exists (select 1 from main.files where key=f.key)"
    ))
}

/// Drops the transcript at `path` with its text from the older index.
pub(in crate::session) fn forget(root: &Path, path: &str) -> anyhow::Result<()> {
    if let Some(mut older) = open(root)? {
        super::forget(&mut older, path, || true)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "search_older_tests.rs"]
pub(in crate::session) mod tests;
