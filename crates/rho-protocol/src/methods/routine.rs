//! Routines: a prompt or a workflow the daemon runs by itself, in a folder,
//! when its schedule says (#1675).
//!
//! A routine is a folder of files on the daemon's machine
//! (`~/.rho/routines/<id>/`), which a person may edit by hand. It runs
//! nothing until a person turned it on after seeing its [`RoutineCard`]
//! ([`ROUTINE_TURN_ON`]), and stops, with a [`RoutineProblem`], once what
//! they agreed to changes. Each run is a session of its own, tagged with its
//! routine ([`RoutineTag`]). A daemon serves these once it names
//! [`super::DaemonFeature::Routines`].

use std::{collections::BTreeMap, fmt, path::PathBuf};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::SessionId;

/// List the routines, and with [`RoutineListParams::follow`] send
/// [`ROUTINE_CHANGED`] as they change.
pub const ROUTINE_LIST: &str = "rho/routine/list";

/// One routine whole: its files, what a person agrees to by turning it on,
/// and its latest runs.
pub const ROUTINE_GET: &str = "rho/routine/get";

/// Write a routine's files, a new routine's or an existing one's. A person's
/// client calls it, so what a routine that is on was agreed to follows the
/// change. Needs [`super::ClientCapability::Answer`].
pub const ROUTINE_SAVE: &str = "rho/routine/save";

/// Turn a routine on. This is the grant everything it does unattended rests
/// on. Needs [`super::ClientCapability::Answer`].
pub const ROUTINE_TURN_ON: &str = "rho/routine/turn_on";

/// Turn a routine off. A run at work goes on. Needs
/// [`super::ClientCapability::Answer`].
pub const ROUTINE_PAUSE: &str = "rho/routine/pause";

/// Run a routine once now, beside its schedule. Needs
/// [`super::ClientCapability::Answer`].
pub const ROUTINE_RUN: &str = "rho/routine/run";

/// Delete a routine: its files, and what the daemon keeps of its runs. The
/// runs' sessions stay. Needs [`super::ClientCapability::Answer`].
pub const ROUTINE_REMOVE: &str = "rho/routine/remove";

/// Sent to a connection that follows the list, with every routine, whenever
/// one changes.
pub const ROUTINE_CHANGED: &str = "rho/routine/changed";

/// The most runs [`ROUTINE_GET`] answers with; [`RoutineCounts::runs`] says
/// how many there are.
pub const ROUTINE_RUNS_SHOWN: usize = 100;

/// A routine's id: the name of its folder, 1 to 64 of `a-z`, `0-9` and `-`.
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
    /// scheduled run.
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
    /// Every routine, by id, those whose files cannot be read included.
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
    /// Its title, or its id while it has none or its files cannot be read.
    pub title: String,
    /// Where its runs work. Absent while its files cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    /// Whether it runs by itself, unless [`Self::problem`] stops it.
    pub on: bool,
    /// What starts it. Absent while its files cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<RoutineTrigger>,
    /// When it runs next, in Unix seconds. Absent while it is off or
    /// stopped by its problem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at: Option<u64>,
    /// Its newest run that started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<RoutineLastRun>,
    /// What stops it, until a person acts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<RoutineProblem>,
    pub counts: RoutineCounts,
}

impl RoutineSummary {
    /// Routine `id`, titled by it, off, with no runs.
    pub fn new(id: RoutineId) -> Self {
        Self {
            title: id.to_string(),
            id,
            folder: None,
            on: false,
            trigger: None,
            next_at: None,
            last_run: None,
            problem: None,
            counts: RoutineCounts::default(),
        }
    }
}

/// What starts a routine's runs. Protocol minors may add kinds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum RoutineTrigger {
    /// A time.
    #[non_exhaustive]
    Schedule {
        /// The schedule as the routine's file writes it, such as `weekdays
        /// 08:00`.
        text: String,
        /// The time zone it is read in; absent for the daemon's machine's.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        timezone: Option<String>,
    },
    /// A kind a newer daemon sends that this crate does not know.
    #[serde(other)]
    #[schemars(extend("x-rho-other" = true))]
    Unknown,
}

impl RoutineTrigger {
    pub fn schedule(text: impl Into<String>, timezone: Option<String>) -> Self {
        Self::Schedule {
            text: text.into(),
            timezone,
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
    /// Due, and starts once the run before it ends.
    Waiting,
    Running,
    /// It asks a person something, in its session.
    NeedsYou,
    Done,
    /// It could not start, its last turn failed or was cancelled, or the
    /// daemon restarted under it time and again.
    Failed,
    /// Due, and starts once the routine's problem is settled.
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
}

impl RoutineProblem {
    pub fn new(kind: RoutineProblemKind, text: impl Into<String>, since: u64) -> Self {
        Self {
            kind,
            text: text.into(),
            since,
        }
    }
}

/// What kind of problem stops a routine. Protocol minors may add values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RoutineProblemKind {
    /// Its files cannot be read; the text names the field.
    Invalid,
    /// It is on, and what a person agreed to changed, or no person agreed
    /// yet: show its card and turn it on again.
    NotAgreed,
    /// The login shell its runs take their environment from failed.
    Environment,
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
    #[serde(default)]
    pub needs_you: u64,
    /// Runs in [`RoutineRunState::Running`].
    #[serde(default)]
    pub working: u64,
    /// Runs in [`RoutineRunState::Waiting`] or [`RoutineRunState::Held`].
    #[serde(default)]
    pub queued: u64,
    /// Every run the daemon knows, those above included.
    #[serde(default)]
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
    /// What this client trusts projects with, which the card shows for a
    /// routine whose file does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trust: Vec<ProjectPart>,
}

impl RoutineGetParams {
    pub fn new(routine: RoutineId, trust: Vec<ProjectPart>) -> Self {
        Self { routine, trust }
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
    pub files: RoutineFiles,
    /// What turning it on agrees to. Absent while its files cannot be read,
    /// or name what is not there; [`Self::blocked`] then says why.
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
    /// The routine with its files, no card and no runs, which are set after.
    pub fn new(routine: RoutineSummary, files: RoutineFiles) -> Self {
        Self {
            routine,
            files,
            card: None,
            blocked: None,
            runs: Vec::new(),
        }
    }
}

/// A routine's files, as text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineFiles {
    /// `routine.toml`.
    pub definition: String,
    /// `prompt.md`; absent for a routine without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// Stands for exactly these texts, for [`RoutineSaveParams::revision`].
    /// Opaque.
    pub revision: String,
}

impl RoutineFiles {
    /// Builds it from each of its fields.
    pub fn new(definition: String, prompt: Option<String>, revision: String) -> Self {
        Self {
            definition,
            prompt,
            revision,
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
    /// When it would run next, in Unix seconds, soonest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<u64>,
}

impl RoutineCard {
    /// `terms`, which `revision` stands for, never agreed to before.
    pub fn new(revision: String, terms: RoutineTerms) -> Self {
        Self {
            revision,
            terms,
            agreed: None,
            next: Vec::new(),
        }
    }
}

/// Everything about a routine a person agrees to by turning it on. A change
/// of any of it stops the routine until they agree again. Its schedule and
/// title are not in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineTerms {
    /// Where its runs work.
    pub folder: PathBuf,
    /// Whether each run gets a git worktree of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub worktree: bool,
    /// What each run is told; absent for a routine that runs a workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// The workflow each run starts; absent for one that has a prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<RoutineWorkflow>,
    /// The agent its runs are, by id.
    pub agent: String,
    /// That agent's definition as text, when it is the person's own or a
    /// plugin's. Absent for one of rho's, which an update of rho may
    /// change, and for a project's, which [`Self::trust`] covers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_definition: Option<String>,
    /// The permission mode its runs open in.
    pub permission_mode: String,
    /// What it trusts the project in its folder with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trust: Vec<ProjectPart>,
}

impl RoutineTerms {
    /// Runs in `folder` as `agent`, in `permission_mode`; what else they do
    /// is set after.
    pub fn new(folder: PathBuf, agent: String, permission_mode: String) -> Self {
        Self {
            folder,
            worktree: false,
            prompt: None,
            workflow: None,
            agent,
            agent_definition: None,
            permission_mode,
            trust: Vec::new(),
        }
    }
}

/// A workflow a routine runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineWorkflow {
    pub name: String,
    /// The inputs it starts with, by name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, serde_json::Value>,
    /// Its source, when it is the person's own or a plugin's, as
    /// [`RoutineTerms::agent_definition`] is an agent's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
}

impl RoutineWorkflow {
    pub fn new(
        name: String,
        inputs: BTreeMap<String, serde_json::Value>,
        definition: Option<String>,
    ) -> Self {
        Self {
            name,
            inputs,
            definition,
        }
    }
}

/// One run of a routine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineRun {
    pub id: RoutineRunId,
    pub state: RoutineRunState,
    /// When it was due, in Unix seconds: the last of the times it stands
    /// for, or when a person asked for it.
    pub due_at: u64,
    /// Whether a person asked for it with [`ROUTINE_RUN`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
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
    /// A run due at `due_at` that did not start; the rest is set after.
    pub fn new(id: RoutineRunId, state: RoutineRunState, due_at: u64) -> Self {
        Self {
            id,
            state,
            due_at,
            asked: false,
            started_at: None,
            ended_at: None,
            session: None,
            error: None,
        }
    }
}

/// Params of [`ROUTINE_SAVE`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct RoutineSaveParams {
    pub routine: RoutineId,
    /// The whole of `routine.toml`. One that cannot be read is refused with
    /// [`crate::ErrorCode::RoutineInvalid`], and nothing is written.
    pub definition: String,
    /// The whole of `prompt.md`; absent removes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// The [`RoutineFiles::revision`] the change was made to. Absent for a
    /// new routine. Files that differ from it, or that exist when it is
    /// absent, are left alone, with [`crate::ErrorCode::RoutineInvalid`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

impl RoutineSaveParams {
    /// Builds it from each of its fields.
    pub fn new(
        routine: RoutineId,
        definition: String,
        prompt: Option<String>,
        revision: Option<String>,
    ) -> Self {
        Self {
            routine,
            definition,
            prompt,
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
    /// As [`RoutineGetParams::trust`], as the card was asked for with.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trust: Vec<ProjectPart>,
}

impl RoutineTurnOnParams {
    /// Builds it from each of its fields.
    pub fn new(routine: RoutineId, agree: Option<String>, trust: Vec<ProjectPart>) -> Self {
        Self {
            routine,
            agree,
            trust,
        }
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
    /// As [`RoutineTurnOnParams::trust`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trust: Vec<ProjectPart>,
}

impl RoutineRunParams {
    /// Builds it from each of its fields.
    pub fn new(routine: RoutineId, agree: Option<String>, trust: Vec<ProjectPart>) -> Self {
        Self {
            routine,
            agree,
            trust,
        }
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
