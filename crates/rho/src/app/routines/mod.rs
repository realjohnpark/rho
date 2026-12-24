//! Routines (#1675): a prompt or a workflow the daemon runs in a folder with
//! nobody attached.
//!
//! This module holds the rules and the record, and opens no session. The
//! daemon's side, which opens the runs' sessions and answers
//! `rho/routine/*`, is `daemon_host/routines/`. What starts a run by itself
//! asks for it with a [`runs::StartRequest`] and knows nothing else of a
//! routine.

pub(crate) mod record;
pub(crate) mod runs;
pub(crate) mod store;
pub(crate) mod terms;
