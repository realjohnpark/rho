//! A daemon's catalog of saved sessions, as the core reads it, on this
//! machine or a linked one: where a session no job writes works, and the
//! titles of sessions the daemon does not have loaded, which its job list
//! carries none for.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use rho_protocol::{
    methods::SessionList, ClientError, SessionId, SessionListParams, SessionSummary,
};

use super::{router::Reached, ControlError};
use crate::{
    app::daemon_client::DaemonError,
    session::{
        catalog::{self, CatalogError},
        SessionTarget,
    },
};

/// The catalog page a walk asks for: the daemon's largest
/// (`rho/session/list` refuses more than 1000).
const PAGE: u32 = 1000;

/// Walks the sessions saved in workspace `cwd`, or in every workspace
/// without one, newest first, until `visit` answers with a value; `None`
/// when it never did. Each page is one request, for which the daemon reads
/// its index of those sessions again.
async fn scan<T>(
    daemon: &Reached<'_>,
    cwd: Option<&Path>,
    mut visit: impl FnMut(SessionSummary) -> Option<T>,
) -> Result<Option<T>, ControlError> {
    let mut cursor = None;
    loop {
        let page = daemon
            .read::<SessionList>(&SessionListParams {
                cwd: cwd.map(Path::to_path_buf),
                cursor,
                limit: std::num::NonZeroU32::new(PAGE),
            })
            .await?;
        if let Some(found) = page.sessions.into_iter().find_map(&mut visit) {
            return Ok(Some(found));
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => return Ok(None),
        }
    }
}

/// What the catalog says of one saved session.
pub(super) struct Saved {
    pub(super) title: Option<String>,
    pub(super) cwd: PathBuf,
}

/// Saved session `session`, in whichever workspace; `None` when the catalog
/// lists none of that id.
pub(super) async fn find(
    daemon: &Reached<'_>,
    session: &SessionId,
) -> Result<Option<Saved>, ControlError> {
    if let Reached::Local(_) = daemon {
        let id = session.as_str().to_owned();
        match of_this_store(move || catalog::indexed(&id)).await {
            Ok(Some(found)) => {
                return Ok(Some(Saved {
                    title: found.title,
                    cwd: found.cwd,
                }))
            }
            // The index may not have it yet: the daemon's list updates it.
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, session = %session, "could not look the session up; walking the catalog for it");
            }
        }
    }
    scan(daemon, /*cwd*/ None, |saved| {
        (&saved.session == session).then_some(Saved {
            title: saved.title,
            cwd: saved.cwd,
        })
    })
    .await
}

/// `read` of this machine's session store, which is that of the daemon
/// [`Reached::Local`] reaches.
async fn of_this_store<T: Send + 'static>(
    read: impl FnOnce() -> Result<T, CatalogError> + Send + 'static,
) -> anyhow::Result<T> {
    Ok(tokio::task::spawn_blocking(read).await??)
}

/// The saved titles of the `wanted` sessions that have one, each named with
/// the workspace it is saved in, so a title never comes from another
/// workspace's session of the same id. Those it could not read are left out,
/// and logged.
pub(super) async fn titles<'a>(
    daemon: &Reached<'_>,
    wanted: impl IntoIterator<Item = (&'a SessionId, &'a Path)>,
) -> HashMap<SessionId, String> {
    match daemon {
        Reached::Local(_) => titles_here(wanted).await,
        Reached::Peer { .. } => titles_there(daemon, wanted).await,
    }
}

async fn titles_here<'a>(
    wanted: impl IntoIterator<Item = (&'a SessionId, &'a Path)>,
) -> HashMap<SessionId, String> {
    let targets: Vec<_> = wanted
        .into_iter()
        .map(|(session, workspace)| SessionTarget::new(session.as_str(), workspace))
        .collect();
    if targets.is_empty() {
        return HashMap::new();
    }
    let read = of_this_store(move || Ok((catalog::titles(&targets)?, targets))).await;
    let (titles, targets) = read.unwrap_or_else(|error| {
        tracing::warn!(%error, "could not read the titles of saved sessions");
        Default::default()
    });
    targets
        .into_iter()
        .zip(titles)
        .filter_map(|(target, title)| Some((SessionId::new(target.id), title?)))
        .collect()
}

/// [`titles`] on a linked machine. Asks each workspace's catalog, so a
/// title never comes from another workspace's session of the same id, and
/// a session the catalog does not list, as one with nothing saved is not,
/// costs a walk of its own workspace's sessions only. Those it could not
/// read are left out, and logged.
//
// One request a workspace, unless one holds over `PAGE` sessions. Measured
// on a workstation's store of 505 sessions in 55 workspaces: `rho sessions
// list --json`, which reads the same index in its own process, lists a
// workspace's 51 sessions in under 10 ms, and all 505 in 40 ms.
async fn titles_there<'a>(
    daemon: &Reached<'_>,
    wanted: impl IntoIterator<Item = (&'a SessionId, &'a Path)>,
) -> HashMap<SessionId, String> {
    let mut workspaces: HashMap<&Path, HashSet<&SessionId>> = HashMap::new();
    for (session, workspace) in wanted {
        workspaces.entry(workspace).or_default().insert(session);
    }
    let mut titles = HashMap::new();
    for (workspace, mut wanted) in workspaces {
        let scanned = scan(daemon, Some(workspace), |saved| {
            if wanted.remove(&saved.session) {
                if let Some(title) = saved.title {
                    titles.insert(saved.session, title);
                }
            }
            wanted.is_empty().then_some(())
        })
        .await;
        if let Err(error) = scanned {
            tracing::warn!(%error, workspace = %workspace.display(), "could not read the titles saved in a workspace");
            // The daemon answered of this one alone, as for a folder on a
            // disk that doesn't: the others keep theirs. Any other error
            // would hold up each of them as long.
            let of_this_one = matches!(
                error,
                ControlError::Daemon(DaemonError::Request(ClientError::Rpc { .. }))
            );
            if !of_this_one {
                break;
            }
        }
    }
    titles
}
