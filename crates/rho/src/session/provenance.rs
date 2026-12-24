//! Where a session came from, as its header records it.

use super::{SessionOrigin, SessionTarget};

/// Where a new session came from, as its header records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionProvenance {
    /// The host that created it.
    pub(crate) origin: SessionOrigin,
    /// The saved session that owns it, such as a subagent's parent or the
    /// session a fork forks, by its id and workspace: the same id can be
    /// saved in two workspaces. Deleting that session deletes this one with
    /// it.
    pub(crate) parent: Option<SessionTarget>,
    /// The session whose turn started this one through session control
    /// (`rho/session/new`'s `parent`), by id, which listings report so a
    /// client can show it under that session. Unlike `parent`, a delete
    /// never follows it: deleting the session that started this one leaves
    /// this one, still naming it.
    pub(crate) started_by: Option<String>,
    /// The routine whose run this one is, which listings report as they do
    /// `started_by`; `started_by` is then `None`.
    pub(crate) routine: Option<rho_protocol::RoutineTag>,
}

/// What started a session, when no person did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SessionStarter {
    /// The turn of this session, through session control
    /// ([`SessionProvenance::started_by`]).
    Session(rho_sdk::SessionId),
    /// This run of a routine ([`SessionProvenance::routine`]).
    Routine(rho_protocol::RoutineTag),
}

impl SessionStarter {
    /// The session that started it, if one did.
    pub(crate) fn session(self) -> Option<rho_sdk::SessionId> {
        match self {
            Self::Session(session) => Some(session),
            Self::Routine(_) => None,
        }
    }
}

impl SessionProvenance {
    /// It, of a session `starter` started, or a person when `None`.
    pub(crate) fn started(self, starter: Option<SessionStarter>) -> Self {
        let (started_by, routine) = match starter {
            Some(SessionStarter::Session(session)) => (Some(session.to_string()), None),
            Some(SessionStarter::Routine(routine)) => (None, Some(routine)),
            None => (None, None),
        };
        Self {
            started_by,
            routine,
            ..self
        }
    }
}

impl From<SessionOrigin> for SessionProvenance {
    /// A session no other session started.
    fn from(origin: SessionOrigin) -> Self {
        Self {
            origin,
            parent: None,
            started_by: None,
            routine: None,
        }
    }
}
