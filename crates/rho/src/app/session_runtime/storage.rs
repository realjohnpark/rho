//! A session's workspace and file, which a new session gets on its first
//! save.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use super::tree::SavedTree;
use crate::session::{Session as StoredSession, SessionPersistence, SessionProvenance};

/// Creates a new session's file on its first save.
pub(crate) type CreateStoredSession = Box<dyn Fn() -> anyhow::Result<StoredSession> + Send + Sync>;

/// A session's workspace and file. The file is absent until the first save
/// of a new session, and always for an ephemeral one.
pub(crate) struct SessionStorage {
    cwd: PathBuf,
    file: OnceLock<StoredSession>,
    create: Mutex<Option<CreateStoredSession>>,
    /// Reads the tree of `file` beside the runtime, from its first save on.
    tree: SavedTree,
}

impl SessionStorage {
    /// Storage for a new session `id` in `cwd`, created on first save and
    /// recording the `provenance` that opened it.
    pub(crate) fn deferred(
        cwd: PathBuf,
        id: String,
        agent: crate::session::SavedAgent,
        provenance: SessionProvenance,
    ) -> Self {
        let file_cwd = cwd.clone();
        Self::unsaved(
            cwd,
            Box::new(move || {
                StoredSession::create_with_id(&file_cwd, &id, &agent, provenance.clone())
            }),
        )
    }

    /// Storage in `cwd` whose file `create` makes on first save.
    pub(crate) fn unsaved(cwd: PathBuf, create: CreateStoredSession) -> Self {
        Self {
            cwd,
            file: OnceLock::new(),
            create: Mutex::new(Some(create)),
            tree: SavedTree::default(),
        }
    }

    /// Storage for a session already on disk.
    pub(crate) fn saved(stored: StoredSession) -> Self {
        Self {
            cwd: stored.cwd().to_path_buf(),
            tree: SavedTree::of(&stored),
            file: OnceLock::from(stored),
            create: Mutex::new(None),
        }
    }

    /// Storage in `cwd` for a session that is never written.
    pub(crate) fn ephemeral(cwd: PathBuf) -> Self {
        Self {
            cwd,
            file: OnceLock::new(),
            create: Mutex::new(None),
            tree: SavedTree::default(),
        }
    }

    /// The session's workspace directory.
    pub(crate) fn cwd(&self) -> &Path {
        &self.cwd
    }

    /// The session file, if it exists yet.
    pub(crate) fn file(&self) -> Option<&StoredSession> {
        self.file.get()
    }

    /// A child edit can make the first save without holding the runtime.
    /// Bind the sidecars then too, including files inherited by a fork.
    pub(super) fn bind_tools(&mut self, tools: &crate::tools::sdk_registry::AppToolSet) {
        let pending = self
            .create
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(create) = pending.take() {
            let bind = tools.storage_binding();
            *pending = Some(Box::new(move || {
                let stored = create()?;
                bind(Some(&stored));
                Ok(stored)
            }));
        } else if let Some(file) = self.file() {
            tools.bind_storage(Some(file));
        }
    }

    fn pending(&self) -> std::sync::MutexGuard<'_, Option<CreateStoredSession>> {
        self.create
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn ensure_file(&self) -> anyhow::Result<Option<&StoredSession>> {
        if self.file().is_none() {
            // Release the tool handles on success, but keep them for a retry.
            let mut pending = self.pending();
            if let Some(create) = &*pending {
                let stored = create()?;
                self.tree.saved_as(&stored);
                let _ = self.file.set(stored);
                *pending = None;
            }
        }
        Ok(self.file())
    }

    /// The session's saved tree, for a reader that holds no runtime.
    pub(super) fn saved_tree(&self) -> &SavedTree {
        &self.tree
    }

    /// Whether the session is ever written, which the children it starts
    /// follow.
    pub(crate) fn persistence(&self) -> SessionPersistence {
        if self.pending().is_some() || self.file().is_some() {
            SessionPersistence::Saved
        } else {
            SessionPersistence::Ephemeral
        }
    }
}
