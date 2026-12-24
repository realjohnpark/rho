//! The `routines` tool: what an outside agent may do with this machine's
//! routines, within its grant. It turns none on and writes none, which only
//! a person does, and runs only what one agreed to.

use rho_protocol::{
    methods, Client, DaemonFeature, RoutineGetParams, RoutineId, RoutineListParams,
    RoutinePauseParams, RoutineRemoveParams, RoutineRunParams, RoutineSummary,
};
use rmcp::model::{Tool, ToolAnnotations};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    app::{
        daemon_cli::{self, Reach},
        routines::store::RoutineStore,
        session_control::schema_of,
    },
    caller_context::{Access, Scope},
    daemon::ConnectAs,
    permission::PermissionMode,
};

pub(super) const NAME: &str = "routines";

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Params {
    action: RoutineAction,
    /// The routine's id. Every action but `list` needs it.
    #[serde(default)]
    routine: Option<RoutineId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum RoutineAction {
    /// Every routine: whether it is on, what it needs, its last run.
    List,
    /// What a routine does, and its latest runs with their sessions.
    Show,
    /// Runs it once now, if a person agreed to what it does.
    Run,
    /// Turns it off. Only a person turns it on.
    Off,
    /// Deletes it. Its runs' sessions stay.
    Remove,
}

impl RoutineAction {
    fn needs(self) -> Access {
        match self {
            Self::List | Self::Show => Access::Read,
            Self::Run | Self::Off | Self::Remove => Access::Write,
        }
    }
}

/// Whether this rho home ever kept a routine: without one, the tool is not
/// listed.
pub(super) fn any_kept() -> bool {
    crate::paths::rho_dir().is_ok_and(|home| RoutineStore::is_in(&home.join("daemon")))
}

pub(super) fn tool() -> Tool {
    Tool::new(
        NAME,
        "List, show, run once, turn off or remove the routines of this machine: prompts and \
         workflows rho runs with nobody attached. A person writes one and turns it on, with \
         `rho routines`. `run` answers with the run at once; follow its `session` with `wait`.",
        schema_of::<Params>(),
    )
    .with_annotations(ToolAnnotations::with_title(NAME))
}

/// Runs a call for a caller that reaches `scope`; its result as JSON.
pub(super) async fn call(scope: &Scope, arguments: Map<String, Value>) -> Result<String, String> {
    let Params { action, routine } = serde_json::from_value(Value::Object(arguments))
        .map_err(|error| format!("invalid `{NAME}` arguments: {error}"))?;
    permit(scope, action)?;
    let connection = daemon_cli::connect_with(Reach::StartIfNeeded, ConnectAs::Frontend)
        .await
        .map_err(|error| error.to_string())?;
    let client = connection.client;
    if !client.daemon_features().contains(&DaemonFeature::Routines) {
        return Err("the rho daemon is older than this rho and keeps no routines".to_owned());
    }
    let Some(id) = routine else {
        if action != RoutineAction::List {
            return Err("`routine` is missing".to_owned());
        }
        let listed = client
            .request::<methods::RoutineList>(&RoutineListParams::default())
            .await
            .map_err(|error| error.to_string())?;
        let within: Vec<RoutineSummary> = listed
            .routines
            .into_iter()
            .filter(|routine| reaches(scope, &routine.folder))
            .collect();
        return json(&within);
    };
    act(&client, scope, action, id).await
}

async fn act(
    client: &Client,
    scope: &Scope,
    action: RoutineAction,
    id: RoutineId,
) -> Result<String, String> {
    let shown = client
        .request::<methods::RoutineGet>(&RoutineGetParams::new(id.clone()))
        .await
        .map_err(|error| error.to_string())?;
    if !reaches(scope, &shown.definition.folder) {
        return Err(format!(
            "this grant does not reach the folder of routine {id}"
        ));
    }
    match action {
        RoutineAction::List | RoutineAction::Show => json(&shown),
        RoutineAction::Run => {
            may_run(scope, shown.definition.permission_mode)?;
            // Agrees to nothing: the daemon runs what a person agreed to.
            let params = RoutineRunParams::new(id, /*agree*/ None);
            let ran = client.request::<methods::RoutineRunNow>(&params).await;
            json(&ran.map_err(|error| error.to_string())?)
        }
        RoutineAction::Off => {
            let paused = client
                .request::<methods::RoutinePause>(&RoutinePauseParams::new(id))
                .await;
            json(&paused.map_err(|error| error.to_string())?)
        }
        RoutineAction::Remove => {
            let removed = client
                .request::<methods::RoutineRemove>(&RoutineRemoveParams::new(id))
                .await;
            json(&removed.map_err(|error| error.to_string())?)
        }
    }
}

fn permit(scope: &Scope, action: RoutineAction) -> Result<(), String> {
    if scope.access < action.needs() {
        return Err(format!(
            "this grant may only {} routines",
            scope.access.name()
        ));
    }
    Ok(())
}

fn reaches(scope: &Scope, folder: &std::path::Path) -> bool {
    // A folder that is gone is under none a grant names.
    let folder = folder.canonicalize();
    scope
        .workspaces
        .allows(folder.as_deref().unwrap_or(std::path::Path::new("")))
}

/// Refuses a run in a mode the grant could start no session in.
fn may_run(scope: &Scope, mode: Option<rho_protocol::PermissionMode>) -> Result<(), String> {
    let Some(cap) = scope.max_mode else {
        return Ok(());
    };
    match mode.map(PermissionMode::try_from) {
        Some(Ok(mode)) if cap.allows(mode) => Ok(()),
        _ => Err("the routine runs in a more permissive mode than this grant allows".to_owned()),
    }
}

fn json(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string_pretty(value).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "routines_tests.rs"]
mod tests;
