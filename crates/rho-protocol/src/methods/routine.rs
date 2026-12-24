//! Routines: a prompt or a workflow the daemon runs in a folder with nobody
//! attached (#1675).
//!
//! The daemon of the machine a routine runs on keeps its record. It runs
//! nothing until a person turned it on after seeing its [`RoutineCard`]
//! ([`ROUTINE_TURN_ON`]), and stops, with a [`RoutineProblem`], once what
//! they agreed to changes. Each run is a session of its own, tagged with its
//! routine ([`RoutineTag`]). A daemon serves these once it names
//! [`super::DaemonFeature::Routines`].

use std::{collections::BTreeMap, fmt, path::PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{PermissionMode, SessionId};

/// List the routines, and with [`RoutineListParams::follow`] send
/// [`ROUTINE_CHANGED`] as they change.
pub const ROUTINE_LIST: &str = "rho/routine/list";

/// One routine whole: what it does, what a person agrees to by turning it
/// on, and its latest runs.
pub const ROUTINE_GET: &str = "rho/routine/get";

/// Write a routine, a new one or an existing one. One that is on and whose
/// terms the change alters stops until a person agrees to them again. Needs
/// [`super::ClientCapability::Answer`].
pub const ROUTINE_SAVE: &str = "rho/routine/save";

/// Turn a routine on. This is the grant everything it does unattended rests
/// on. Needs [`super::ClientCapability::Answer`].
pub const ROUTINE_TURN_ON: &str = "rho/routine/turn_on";

/// Turn a routine off. A run at work goes on. Needs
/// [`super::ClientCapability::Answer`].
pub const ROUTINE_PAUSE: &str = "rho/routine/pause";

/// Run a routine once now, on or off. Needs
/// [`super::ClientCapability::Answer`].
pub const ROUTINE_RUN: &str = "rho/routine/run";

/// Delete a routine, and what the daemon keeps of its runs. The runs'
/// sessions stay. Needs [`super::ClientCapability::Answer`].
pub const ROUTINE_REMOVE: &str = "rho/routine/remove";

/// Sent to a connection that follows the list, with every routine, whenever
/// one changes.
pub const ROUTINE_CHANGED: &str = "rho/routine/changed";

/// The most runs [`ROUTINE_GET`] answers with; [`RoutineCounts::runs`] says
/// how many there are.
pub const ROUTINE_RUNS_SHOWN: usize = 100;

/// A routine's id, which a person types: 1 to 64 of `a-z`, `0-9` and `-`.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct RoutineId(String);

impl RoutineId {
    /// Takes any text; the daemon refuses one that is no routine's.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RoutineId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The id of one run of a routine. Opaque to clients.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct RoutineRunId(String);

impl RoutineRunId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RoutineRunId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// What a session, and its job, that a routine started belongs to
/// ([`super::JobSummary::routine`],
/// [`super::DetailedSessionSummary::routine`]). It is saved with the session
/// and stays once the routine is gone, so a client treats a routine it
/// cannot find as none.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineTag {
    /// The routine.
    pub id: RoutineId,
    /// Which of its runs.
    pub run: RoutineRunId,
    /// What the run works on, for a run started for one thing; absent for a
    /// run that isn't about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

impl RoutineTag {
    /// Run `run` of routine `id`, for no one item.
    pub fn new(id: RoutineId, run: RoutineRunId) -> Self {
        Self {
            id,
            run,
            item: None,
        }
    }
}

/// Params of [`ROUTINE_LIST`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineListParams {
    /// Subscribe this connection to [`ROUTINE_CHANGED`], replacing an
    /// earlier subscription.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow: bool,
}

impl RoutineListParams {
    /// Asks for the list, and its changes from then on.
    pub fn following() -> Self {
        Self { follow: true }
    }
}

/// Result of [`ROUTINE_LIST`], and the params of [`ROUTINE_CHANGED`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineListResponse {
    /// Every routine, by id.
    pub routines: Vec<RoutineSummary>,
}

impl RoutineListResponse {
    pub fn new(routines: Vec<RoutineSummary>) -> Self {
        Self { routines }
    }
}

/// What a client draws a routine's row from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineSummary {
    pub id: RoutineId,
    pub title: String,
    /// Where its runs work.
    pub folder: PathBuf,
    /// Whether a person turned it on. It still starts nothing while
    /// [`Self::problem`] stops it.
    pub on: bool,
    /// Its newest run that started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<RoutineLastRun>,
    /// What stops it, until a person acts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<RoutineProblem>,
    pub counts: RoutineCounts,
}

impl RoutineSummary {
    /// Routine `id`, off, with no runs.
    pub fn new(id: RoutineId, title: String, folder: PathBuf) -> Self {
        Self {
            id,
            title,
            folder,
            on: false,
            last_run: None,
            problem: None,
            counts: RoutineCounts::default(),
        }
    }
}

/// A routine's newest run that started, for its row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineLastRun {
    pub state: RoutineRunState,
    /// When it ended, or while it has not, when it started, in Unix seconds.
    pub at: u64,
}

impl RoutineLastRun {
    pub fn new(state: RoutineRunState, at: u64) -> Self {
        Self { state, at }
    }
}

/// Where a run is. Protocol minors may add values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RoutineRunState {
    /// Starts once the run before it ends.
    Waiting,
    Running,
    /// It asks a person something, in its session.
    NeedsYou,
    Done,
    /// It could not start, its last turn failed or was cancelled, or the
    /// daemon restarted under it time and again.
    Failed,
    /// Starts once the routine's problem is settled.
    Held,
    /// A state a newer daemon sends that this crate does not know.
    #[serde(other)]
    #[schemars(extend("x-rho-other" = true))]
    Unknown,
}

/// What stops a routine until a person acts, or it ends by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineProblem {
    pub kind: RoutineProblemKind,
    /// What is wrong, for a person to read.
    pub text: String,
    /// Since when, in Unix seconds.
    pub since: u64,
    /// When it needs a person, in Unix seconds: at once, or later for one
    /// that may end by itself. Until then nobody has to be told.
    pub needs_you_at: u64,
}

impl RoutineProblem {
    /// One that needs a person at once.
    pub fn new(kind: RoutineProblemKind, text: impl Into<String>, since: u64) -> Self {
        Self {
            kind,
            text: text.into(),
            since,
            needs_you_at: since,
        }
    }

    /// It, needing a person only once it lasted `seconds`.
    pub fn after(self, seconds: u64) -> Self {
        Self {
            needs_you_at: self.since.saturating_add(seconds),
            ..self
        }
    }
}

/// What kind of problem stops a routine. Protocol minors may add values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RoutineProblemKind {
    /// Something it names is missing, such as its folder or its agent; the
    /// text says what.
    Invalid,
    /// It is on, and what a person agreed to changed: show its card and turn
    /// it on again.
    NotAgreed,
    /// The login shell its runs take their environment from failed.
    Environment,
    /// An MCP server it needs is not ready
    /// ([`RoutineDefinition::mcp_servers`]). The daemon keeps trying it.
    McpServer,
    /// A kind a newer daemon sends that this crate does not know: show the
    /// text.
    #[serde(other)]
    #[schemars(extend("x-rho-other" = true))]
    Unknown,
}

/// How many of a routine's runs are where.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineCounts {
    /// Runs in [`RoutineRunState::NeedsYou`].
    pub needs_you: u64,
    /// Runs in [`RoutineRunState::Running`].
    pub working: u64,
    /// Runs in [`RoutineRunState::Waiting`] or [`RoutineRunState::Held`].
    pub queued: u64,
    /// Every run the daemon knows, those above included.
    pub runs: u64,
}

impl RoutineCounts {
    /// Builds it from each of its fields.
    pub fn new(needs_you: u64, working: u64, queued: u64, runs: u64) -> Self {
        Self {
            needs_you,
            working,
            queued,
            runs,
        }
    }
}

/// Params of [`ROUTINE_GET`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineGetParams {
    pub routine: RoutineId,
    /// Start each MCP server the routine needs once, to fill in
    /// [`RoutineMcpServer::state`]. It takes as long as the slowest. Needs
    /// [`super::ClientCapability::Answer`], since it runs commands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub probe_mcp: bool,
}

impl RoutineGetParams {
    pub fn new(routine: RoutineId) -> Self {
        Self {
            routine,
            probe_mcp: false,
        }
    }

    /// It, with [`Self::probe_mcp`]: for a card a person is about to agree
    /// to.
    pub fn probing(self) -> Self {
        Self {
            probe_mcp: true,
            ..self
        }
    }
}

/// A part of a project that runs or steers an agent, and so loads only when
/// a person trusts the project with it (`RHO_TRUST_PROJECT_*`). Protocol
/// minors may add values.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ProjectPart {
    Hooks,
    Agents,
    Plugins,
    Openapi,
    /// A part a newer peer names that this crate does not know: trusted
    /// with nothing.
    #[serde(other)]
    #[schemars(extend("x-rho-other" = true))]
    Unknown,
}

/// Result of [`ROUTINE_GET`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineGetResponse {
    pub routine: RoutineSummary,
    pub definition: RoutineDefinition,
    /// Stands for exactly this [`Self::definition`], for
    /// [`RoutineSaveParams::revision`]. Opaque.
    pub revision: String,
    /// What turning it on agrees to. Absent while something it names is
    /// missing; [`Self::blocked`] then says what.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<RoutineCard>,
    /// Why it has no card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
    /// Its newest runs, newest first, at most [`ROUTINE_RUNS_SHOWN`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<RoutineRun>,
}

impl RoutineGetResponse {
    /// The routine with no card and no runs, which are set after.
    pub fn new(routine: RoutineSummary, definition: RoutineDefinition, revision: String) -> Self {
        Self {
            routine,
            definition,
            revision,
            card: None,
            blocked: None,
            runs: Vec::new(),
        }
    }
}

/// What a routine is, as a person or their agent wrote it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineDefinition {
    pub title: String,
    /// Where its runs work, an absolute path.
    pub folder: PathBuf,
    pub task: RoutineTask,
    /// The agent its runs are, by id; absent for the default agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    /// The permission mode its runs open in. Absent in a
    /// [`ROUTINE_SAVE`] for the one new sessions open in as it is saved;
    /// the daemon always reports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<PermissionMode>,
    /// Whether each run gets a git worktree of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worktree: bool,
    /// What it trusts the project in its folder with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trust: Vec<ProjectPart>,
    /// The MCP servers its runs can't do without, by identity as in
    /// [`super::MCP_LIST`]. A run starts only once each connected.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mcp_servers: Vec<String>,
}

impl RoutineDefinition {
    /// `task` in `folder`, as the default agent; the rest is set after.
    pub fn new(title: String, folder: PathBuf, task: RoutineTask) -> Self {
        Self {
            title,
            folder,
            task,
            agent: None,
            permission_mode: None,
            worktree: false,
            trust: Vec::new(),
            mcp_servers: Vec::new(),
        }
    }
}

/// What each run of a routine does. Protocol minors may add kinds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum RoutineTask {
    /// It is prompted with this text.
    #[non_exhaustive]
    Prompt { text: String },
    /// It starts this workflow of its folder.
    #[non_exhaustive]
    Workflow {
        name: String,
        /// The inputs it starts with, by name.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        inputs: BTreeMap<String, serde_json::Value>,
    },
    /// A kind a newer peer sends that this crate does not know.
    #[serde(other)]
    #[schemars(extend("x-rho-other" = true))]
    Unknown,
}

impl RoutineTask {
    pub fn prompt(text: impl Into<String>) -> Self {
        Self::Prompt { text: text.into() }
    }

    pub fn workflow(name: impl Into<String>, inputs: BTreeMap<String, serde_json::Value>) -> Self {
        Self::Workflow {
            name: name.into(),
            inputs,
        }
    }
}

/// What a person sees, and agrees to, before a routine runs by itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineCard {
    /// Stands for exactly these [`Self::terms`], for
    /// [`RoutineTurnOnParams::agree`]. Opaque.
    pub revision: String,
    pub terms: RoutineTerms,
    /// What was agreed to before, when these terms differ from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreed: Option<RoutineTerms>,
    /// How each of the terms' [`RoutineTerms::mcp_servers`] is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mcp_servers: Vec<RoutineMcpServer>,
    /// The other MCP servers its runs can use, by identity. They are not in
    /// the terms: one more or less stops nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_mcp_servers: Vec<String>,
}

impl RoutineCard {
    /// `terms`, which `revision` stands for, never agreed to before, with no
    /// MCP servers.
    pub fn new(revision: String, terms: RoutineTerms) -> Self {
        Self {
            revision,
            terms,
            agreed: None,
            mcp_servers: Vec::new(),
            other_mcp_servers: Vec::new(),
        }
    }
}

/// An MCP server a routine needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineMcpServer {
    pub identity: String,
    /// Absent when it was not started to find out: the call did not ask to
    /// ([`RoutineGetParams::probe_mcp`]), or it is the project's and nobody
    /// agreed to trust it yet. [`ROUTINE_TURN_ON`] starts it then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<RoutineMcpState>,
    /// What is wrong and how to fix it, on one line, for one that is not
    /// ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl RoutineMcpServer {
    /// `identity`, not started to find out how it is.
    pub fn new(identity: impl Into<String>) -> Self {
        Self {
            identity: identity.into(),
            state: None,
            error: None,
        }
    }
}

/// How an MCP server a routine needs is. Protocol minors may add values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RoutineMcpState {
    Ready,
    /// The routine's runs have no such server, or it is disabled or invalid.
    NotConfigured,
    NeedsSecret,
    NeedsLogin,
    /// It did not start or answer.
    Failed,
    /// A state a newer daemon sends that this crate does not know.
    #[serde(other)]
    #[schemars(extend("x-rho-other" = true))]
    Unknown,
}

/// Everything about a routine a person agrees to by turning it on. A change
/// of any of it stops the routine until they agree again. Its title is not
/// in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineTerms {
    /// Where its runs work.
    pub folder: PathBuf,
    /// Whether each run gets a git worktree of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worktree: bool,
    pub task: RoutineTask,
    /// The workflow's source, for a routine that runs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_definition: Option<String>,
    /// The agent its runs are, by id.
    pub agent: String,
    /// That agent's definition as text, when it is the person's own or a
    /// plugin's. Absent for one of rho's, which an update of rho may
    /// change, and for a project's, which [`Self::trust`] covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_definition: Option<String>,
    /// The permission mode its runs open in.
    pub permission_mode: PermissionMode,
    /// What it trusts the project in its folder with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trust: Vec<ProjectPart>,
    /// The MCP servers its runs can't do without, by identity, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mcp_servers: Vec<String>,
}

impl RoutineTerms {
    /// `task` in `folder` as `agent`, in `permission_mode`; the rest is set
    /// after.
    pub fn new(
        folder: PathBuf,
        task: RoutineTask,
        agent: String,
        permission_mode: PermissionMode,
    ) -> Self {
        Self {
            folder,
            worktree: false,
            task,
            workflow_definition: None,
            agent,
            agent_definition: None,
            permission_mode,
            trust: Vec::new(),
            mcp_servers: Vec::new(),
        }
    }
}

/// One run of a routine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineRun {
    pub id: RoutineRunId,
    pub state: RoutineRunState,
    /// What it works on ([`RoutineTag::item`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// When it was asked for, in Unix seconds.
    pub asked_at: u64,
    /// Whether it was asked for with [`ROUTINE_RUN`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_hand: bool,
    /// When it started, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<u64>,
    /// When it ended, in Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
    /// The session it runs in. The person may have deleted it since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionId>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl RoutineRun {
    /// A run asked for at `asked_at` that did not start; the rest is set
    /// after.
    pub fn new(id: RoutineRunId, state: RoutineRunState, asked_at: u64) -> Self {
        Self {
            id,
            state,
            item: None,
            asked_at,
            by_hand: false,
            started_at: None,
            ended_at: None,
            session: None,
            error: None,
        }
    }
}

/// Params of [`ROUTINE_SAVE`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineSaveParams {
    pub routine: RoutineId,
    /// One that cannot be is refused with
    /// [`crate::ErrorCode::RoutineInvalid`], and nothing is written.
    pub definition: RoutineDefinition,
    /// The [`RoutineGetResponse::revision`] the change was made to. Absent
    /// for a new routine. A routine that differs from it, or that exists
    /// when it is absent, is left alone, with
    /// [`crate::ErrorCode::RoutineInvalid`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

impl RoutineSaveParams {
    /// Builds it from each of its fields.
    pub fn new(
        routine: RoutineId,
        definition: RoutineDefinition,
        revision: Option<String>,
    ) -> Self {
        Self {
            routine,
            definition,
            revision,
        }
    }
}

/// Params of [`ROUTINE_TURN_ON`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineTurnOnParams {
    pub routine: RoutineId,
    /// The [`RoutineCard::revision`] the person saw and agreed to. Absent
    /// turns on again a routine whose terms are still those agreed to. One
    /// that is not what the routine's terms are now, or absent when they
    /// changed, gets [`crate::ErrorCode::RoutineNotAgreed`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agree: Option<String>,
}

impl RoutineTurnOnParams {
    /// Builds it from each of its fields.
    pub fn new(routine: RoutineId, agree: Option<String>) -> Self {
        Self { routine, agree }
    }
}

/// Params of [`ROUTINE_PAUSE`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutinePauseParams {
    pub routine: RoutineId,
}

impl RoutinePauseParams {
    pub fn new(routine: RoutineId) -> Self {
        Self { routine }
    }
}

/// Params of [`ROUTINE_RUN`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineRunParams {
    pub routine: RoutineId,
    /// As [`RoutineTurnOnParams::agree`], for a routine nobody agreed to
    /// yet: it runs once and stays off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agree: Option<String>,
}

impl RoutineRunParams {
    /// Builds it from each of its fields.
    pub fn new(routine: RoutineId, agree: Option<String>) -> Self {
        Self { routine, agree }
    }
}

/// Result of [`ROUTINE_RUN`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineRunResponse {
    /// The run, which starts at once or after the one at work; the one that
    /// waited already, when one did.
    pub run: RoutineRun,
}

impl RoutineRunResponse {
    pub fn new(run: RoutineRun) -> Self {
        Self { run }
    }
}

/// Result of [`ROUTINE_SAVE`], [`ROUTINE_TURN_ON`] and [`ROUTINE_PAUSE`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineChangeResponse {
    /// The routine after the change.
    pub routine: RoutineSummary,
}

impl RoutineChangeResponse {
    pub fn new(routine: RoutineSummary) -> Self {
        Self { routine }
    }
}

/// Params of [`ROUTINE_REMOVE`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineRemoveParams {
    pub routine: RoutineId,
}

impl RoutineRemoveParams {
    pub fn new(routine: RoutineId) -> Self {
        Self { routine }
    }
}

/// Result of [`ROUTINE_REMOVE`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineRemoveResponse {}
