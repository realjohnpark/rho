use std::{
    num::NonZeroUsize,
    path::{Path, PathBuf},
};

use pretty_assertions::assert_eq;
use rho_sdk::model::Message;

use super::{
    list_in_root, owned_in_root, page, retain_listable, CatalogError, Cursor, ListOrder,
    DEFAULT_PAGE_SIZE,
};
use crate::session::{
    layout::session_dir_in_root, Session as StoredSession, SessionOrigin, SessionProvenance,
    SessionSummary, SessionTarget,
};

fn summary(id: &str, cwd: &Path, updated_at: u64, message_count: u64) -> SessionSummary {
    SessionSummary {
        id: id.to_owned(),
        path: cwd.join(format!("{id}.jsonl")),
        cwd: cwd.to_path_buf(),
        created_at: 0,
        updated_at,
        message_count,
        title: Some(format!("title {id}")),
        first_user_message: None,
        last_user_message: None,
        added_dirs: Vec::new(),
        origin: None,
        agent: None,
        started_by: None,
        runs_on: None,
        mark: None,
    }
}

/// A session saved in `cwd` under `root` with one user message, so it is
/// listed; its id.
fn saved_session(root: &Path, cwd: &Path) -> String {
    let saved = StoredSession::create_in_root(root, cwd).unwrap();
    saved
        .append_message(&Message::user_text("list me"))
        .unwrap();
    saved.id().to_owned()
}

// Covers: a client that follows next_cursor, as Zed's thread import does
// through ACP's session/list, or any daemon client through
// rho/session/list, must see every resumable session exactly once, newest
// first, even when a page boundary splits sessions saved in the same
// second, or one id saved in two workspaces; empty sessions and sessions in
// deleted workspaces must not be offered.
// Owner: session catalog paging
#[test]
fn following_cursors_lists_each_resumable_session_once() {
    let size = DEFAULT_PAGE_SIZE.get();
    let root = tempfile::tempdir().unwrap();
    let (first, second) = (root.path().join("a"), root.path().join("b"));
    std::fs::create_dir(&first).unwrap();
    std::fs::create_dir(&second).unwrap();
    let gone = root.path().join("deleted-workspace");
    let mut saved = (0..size * 2 + 1)
        .map(|n| summary(&format!("{n:04}"), &first, 10_000 - n as u64 / 3, 2))
        .collect::<Vec<_>>();
    // The last entry of page one, saved again in the second workspace, so
    // the first page ends between the two.
    let twin = summary(&saved[size - 1].id, &second, saved[size - 1].updated_at, 2);
    saved.insert(size, twin);
    let mut store = saved.clone();
    store.push(summary("empty", &first, 20_000, 0));
    store.push(summary("orphan", &gone, 20_000, 2));
    store.reverse();

    let mut listed = Vec::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0;
    loop {
        let after = cursor
            .as_deref()
            .map(|cursor| Cursor::parse(cursor).unwrap());
        let mut listed_now = store.clone();
        retain_listable(&mut listed_now);
        let next = page(
            listed_now,
            ListOrder::Newest,
            after.as_ref(),
            DEFAULT_PAGE_SIZE,
        );
        pages += 1;
        listed.extend(
            next.sessions
                .into_iter()
                .map(|summary| (summary.id, summary.cwd)),
        );
        match next.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }

    let expected = saved
        .iter()
        .map(|summary| (summary.id.clone(), summary.cwd.clone()))
        .collect::<Vec<_>>();
    assert_eq!((pages, listed), (3, expected));
}

// Covers: a walk with starters first returns those no session started, then
// the rest, each part newest first, each session once, though the starter
// of one not yet returned is deleted between pages; and a cursor keeps the
// order its walk began in, as one a daemon from before orders issued does,
// so a client that asks for another order midway skips nothing.
// Owner: session catalog paging
#[test]
fn a_walk_with_starters_first_keeps_its_order_as_sessions_go() {
    use ListOrder::{Newest, StartersFirst};
    let cwd = Path::new("/w");
    let session = |id: &str, updated_at, started_by: Option<&str>| SessionSummary {
        started_by: started_by.map(str::to_owned),
        ..summary(id, cwd, updated_at, 1)
    };
    let store = [
        session("worker-new", 9, Some("lead-old")),
        session("worker", 8, Some("lead-new")),
        session("lead-new", 7, None),
        session("worker-old", 5, Some("lead-new")),
        session("lead-old", 3, None),
    ];
    // Each page is asked for in its order, a page of two; `lead-new` is
    // deleted after the first.
    let walk = |orders: [ListOrder; 3]| {
        let mut cursor: Option<String> = None;
        let mut listed = Vec::new();
        for (n, order) in orders.into_iter().enumerate() {
            let mut left = store.to_vec();
            left.retain(|summary| n == 0 || summary.id != "lead-new");
            let after = cursor.as_deref().map(|text| Cursor::parse(text).unwrap());
            let next = page(left, order, after.as_ref(), NonZeroUsize::new(2).unwrap());
            listed.extend(next.sessions.into_iter().map(|summary| summary.id));
            cursor = next.next_cursor;
        }
        assert_eq!(cursor, None);
        listed
    };

    let starters = ["lead-new", "lead-old", "worker-new", "worker", "worker-old"];
    assert_eq!(walk([StartersFirst; 3]), starters);
    assert_eq!(walk([StartersFirst, Newest, Newest]), starters);

    let after = Cursor::parse(r#"[8,"worker","/w"]"#).unwrap();
    let rest = page(
        store.to_vec(),
        StartersFirst,
        Some(&after),
        DEFAULT_PAGE_SIZE,
    );
    let rest: Vec<_> = rest.sessions.into_iter().map(|row| row.id).collect();
    assert_eq!(rest, ["lead-new", "worker-old", "lead-old"]);
}

// Covers: a cursor Rho did not issue must fail rather than restart the walk
// at the first page, which would loop a paging client.
// Owner: session catalog paging
#[test]
fn a_foreign_cursor_is_unknown() {
    for cursor in ["", "page-2", "later/0001", "[1, \"0001\"]"] {
        assert_eq!(Cursor::parse(cursor), None, "{cursor}");
    }
}

// Covers: the ids the catalog lists from a real store must be the ids that
// open, and a session with nothing saved stays hidden as in /resume.
// Owner: session catalog against the session store
#[test]
fn listed_store_sessions_open_by_their_listed_id() {
    let root = tempfile::tempdir().unwrap();
    let workspace = tempfile::tempdir().unwrap();
    // As a session names its workspace, which is how the catalog looks it up.
    let cwd = crate::paths::canonicalize(workspace.path()).unwrap();
    let saved_id = saved_session(root.path(), &cwd);
    drop(StoredSession::create_in_root(root.path(), &cwd).unwrap());

    let listed = list_in_root(
        root.path(),
        Some(&cwd),
        ListOrder::Newest,
        None,
        DEFAULT_PAGE_SIZE,
    )
    .unwrap()
    .sessions;

    assert_eq!(
        listed
            .iter()
            .map(|summary| (summary.id.clone(), summary.cwd.clone()))
            .collect::<Vec<_>>(),
        vec![(saved_id.clone(), PathBuf::from(&cwd))]
    );
    let (opened, _) =
        StoredSession::open_by_id_in_root(root.path(), &listed[0].cwd, &listed[0].id).unwrap();
    let display: Vec<_> = opened
        .active_display_history()
        .unwrap()
        .into_iter()
        .map(|row| row.message)
        .collect();
    assert_eq!(
        (opened.id(), display),
        (saved_id.as_str(), vec![Message::user_text("list me")])
    );
}

// Covers: a workspace named through a symlink lists the sessions saved in
// the directory it resolves to, as `rho/session/new` canonicalizes the
// workspace it saves under; a path that resolves nowhere lists none and
// leaves no session directory behind.
// Owner: session catalog against the session store
#[cfg(unix)]
#[test]
fn a_workspace_lists_by_its_canonical_path() {
    let root = tempfile::tempdir().unwrap();
    let workspace = tempfile::tempdir().unwrap();
    let cwd = workspace.path().canonicalize().unwrap();
    let saved_id = saved_session(root.path(), &cwd);
    let links = tempfile::tempdir().unwrap();
    let link = links.path().join("workspace-link");
    std::os::unix::fs::symlink(&cwd, &link).unwrap();
    let missing = links.path().join("missing");

    let through_link = list_in_root(
        root.path(),
        Some(&link),
        ListOrder::Newest,
        None,
        DEFAULT_PAGE_SIZE,
    )
    .unwrap()
    .sessions
    .into_iter()
    .map(|summary| (summary.id, summary.cwd))
    .collect::<Vec<_>>();
    let nowhere = list_in_root(
        root.path(),
        Some(&missing),
        ListOrder::Newest,
        None,
        DEFAULT_PAGE_SIZE,
    )
    .unwrap();

    assert_eq!(
        (
            through_link,
            nowhere.sessions,
            nowhere.next_cursor,
            session_dir_in_root(root.path(), &missing).exists()
        ),
        (vec![(saved_id, cwd)], Vec::new(), None, false)
    );
}

// Covers: a session whose folder can't be looked at, as on a disk whose
// server is gone, is not known to be deleted, so it stays listed with its
// added directories, also in the list of that folder alone; a link to it,
// which can't be resolved to where they are saved, is an error rather than an
// empty list.
// Owner: session catalog against the session store
#[cfg(unix)]
#[test]
fn a_session_whose_folder_cannot_be_looked_at_stays_listed() {
    let root = tempfile::tempdir().unwrap();
    let disks = tempfile::tempdir().unwrap();
    // A link to itself fails every look, but not as something missing does.
    let failing = disks.path().join("failing");
    std::os::unix::fs::symlink(&failing, &failing).unwrap();
    let cwd = failing.join("project");
    let id = saved_session(root.path(), &cwd);
    let mut with_added = summary("added", &cwd, 1, 1);
    with_added.added_dirs = vec![failing.join("added"), disks.path().join("gone")];

    let ids = |cwd| {
        let listed =
            list_in_root(root.path(), cwd, ListOrder::Newest, None, DEFAULT_PAGE_SIZE).unwrap();
        listed.sessions.into_iter().map(|row| row.id).collect()
    };
    let (all, alone): (Vec<_>, Vec<_>) = (ids(None), ids(Some(cwd.as_path())));
    let link = disks.path().join("link");
    std::os::unix::fs::symlink(&cwd, &link).unwrap();
    let through_link = list_in_root(
        root.path(),
        Some(&link),
        ListOrder::Newest,
        None,
        DEFAULT_PAGE_SIZE,
    );
    assert!(matches!(through_link, Err(CatalogError::Store(_))));
    let mut with_added = vec![with_added];
    retain_listable(&mut with_added);

    assert_eq!(
        (all, alone, &with_added[0].added_dirs),
        (vec![id.clone()], vec![id], &vec![failing.join("added")])
    );
}

/// A session saved as `id` in `cwd` under `root` with `provenance` and one
/// user message, so it is listed when its listing shows it.
fn saved(root: &Path, cwd: &Path, id: &str, provenance: SessionProvenance) {
    let saved = StoredSession::create_with_id_in_root(root, cwd, id, None, provenance).unwrap();
    saved
        .append_message(&Message::user_text("list me"))
        .unwrap();
}

// Covers: a session's owned sessions list as its subagents' and forks', in
// any workspace, even one since removed, and one with no message yet, as
// deleting the owner deletes them all; but not theirs, nor sessions it
// started, which person lists show; an owner nothing is saved under is
// none.
// Owner: session catalog (owned listing)
#[test]
fn an_owner_lists_the_sessions_it_owns_and_no_others() {
    let root = tempfile::tempdir().unwrap();
    let (here, there, gone) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let here = crate::paths::canonicalize(here.path()).unwrap();
    let there = crate::paths::canonicalize(there.path()).unwrap();
    let gone_dir = crate::paths::canonicalize(gone.path()).unwrap();
    let owner = SessionTarget::new("owner", &here);
    let subagent = SessionTarget::new("subagent", &here);
    let owned_by = |origin, parent: &SessionTarget| SessionProvenance {
        origin,
        parent: Some(parent.clone()),
        started_by: None,
    };
    saved(root.path(), &here, "owner", SessionOrigin::Daemon.into());
    saved(
        root.path(),
        &here,
        "subagent",
        owned_by(SessionOrigin::Subagent, &owner),
    );
    saved(
        root.path(),
        &there,
        "fork",
        owned_by(SessionOrigin::Fork, &owner),
    );
    saved(
        root.path(),
        &gone_dir,
        "worktree",
        owned_by(SessionOrigin::Subagent, &owner),
    );
    saved(
        root.path(),
        &here,
        "nested",
        owned_by(SessionOrigin::Subagent, &subagent),
    );
    let started = SessionProvenance {
        origin: SessionOrigin::Daemon,
        parent: None,
        started_by: Some("owner".to_owned()),
    };
    saved(root.path(), &here, "started", started);
    saved(root.path(), &here, "other", SessionOrigin::Daemon.into());
    // A child saved before its first message.
    StoredSession::create_with_id_in_root(
        root.path(),
        &here,
        "empty",
        None,
        owned_by(SessionOrigin::Subagent, &owner),
    )
    .unwrap();
    drop(gone);

    let mut owned = owned_in_root(root.path(), "owner", None, DEFAULT_PAGE_SIZE)
        .unwrap()
        .expect("the owner is saved")
        .sessions
        .into_iter()
        .map(|summary| (summary.id, summary.cwd))
        .collect::<Vec<_>>();
    owned.sort();
    let unknown = owned_in_root(root.path(), "nobody", None, DEFAULT_PAGE_SIZE).unwrap();

    assert_eq!(
        (owned, unknown),
        (
            vec![
                ("empty".to_owned(), here.clone()),
                ("fork".to_owned(), there.clone()),
                ("subagent".to_owned(), here.clone()),
                ("worktree".to_owned(), gone_dir.clone()),
            ],
            None
        )
    );
}
