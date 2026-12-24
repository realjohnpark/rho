//! What a routine may be: the checks a [`RoutineDefinition`] passes before it
//! is kept.

use rho_protocol::{ProjectPart, RoutineDefinition, RoutineId, RoutineTask};
use serde::Serialize;
use sha2::{Digest as _, Sha256};

const ID_LIMIT: usize = 64;

/// Why a routine cannot be kept: the field, and what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{field}: {reason}")]
pub(crate) struct Refused {
    pub(crate) field: &'static str,
    pub(crate) reason: String,
}

fn refused(field: &'static str, reason: impl Into<String>) -> Refused {
    Refused {
        field,
        reason: reason.into(),
    }
}

/// Whether `id` may name a routine: it goes into a shell and into file names
/// as it is.
pub(crate) fn check_id(id: &RoutineId) -> Result<(), Refused> {
    let text = id.as_str();
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if text.is_empty() || text.len() > ID_LIMIT || !text.chars().all(allowed) {
        return Err(refused(
            "id",
            format!("{text:?} is not 1 to {ID_LIMIT} of a-z, 0-9 and -"),
        ));
    }
    Ok(())
}

/// Whether `definition` says a whole routine. Whether what it names exists
/// is for its [`terms`](super::terms) to find.
pub(crate) fn check(definition: &RoutineDefinition) -> Result<(), Refused> {
    let title = definition.title.trim();
    if title.is_empty() || title.contains(char::is_control) {
        return Err(refused("title", "it must be one line of text"));
    }
    if !definition.folder.is_absolute() {
        return Err(refused("folder", "it must be an absolute path"));
    }
    match &definition.task {
        RoutineTask::Prompt { text, .. } if text.trim().is_empty() => {
            return Err(refused("prompt", "it is empty"));
        }
        RoutineTask::Workflow { name, .. } if name.trim().is_empty() => {
            return Err(refused("workflow", "it has no name"));
        }
        RoutineTask::Prompt { .. } | RoutineTask::Workflow { .. } => {}
        // `RoutineTask` is non-exhaustive.
        _ => return Err(refused("task", "this rho does not know its kind")),
    }
    if definition
        .agent
        .as_deref()
        .is_some_and(|agent| agent.trim().is_empty())
    {
        return Err(refused("agent", "it is empty"));
    }
    if let Some(mode) = definition.permission_mode {
        crate::permission::PermissionMode::try_from(mode)
            .map_err(|_| refused("permission_mode", "this rho does not know it"))?;
    }
    if definition.trust.contains(&ProjectPart::Unknown) {
        return Err(refused("trust", "this rho does not know a part it names"));
    }
    if definition
        .mcp_servers
        .iter()
        .any(|server| server.trim().is_empty())
    {
        return Err(refused("mcp_servers", "one has no name"));
    }
    Ok(())
}

/// Stands for exactly `value`: a digest of its JSON, whose maps are sorted.
pub(crate) fn digest(value: &impl Serialize) -> String {
    let json = serde_json::to_vec(value).expect("a routine holds only JSON data");
    hex::encode(Sha256::digest(json))
}

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
