//! A routine's runs, through a real daemon: the session one starts with
//! nobody attached, and that a daemon killed at any point of the start
//! leaves the next one to finish it, once.

use std::{path::PathBuf, process::Child};

use pretty_assertions::assert_eq;
use rho_protocol::{
    methods::{
        JobList, RoutineGet, RoutineRunNow, RoutineSave, RoutineTurnOn, SessionListDetailed,
    },
    Client, ClientError, ErrorCode, JobKind, JobListParams, JobState, JobSummary, MessageOrigin,
    PermissionMode, PromptedBy, RhoNotice, RoutineCard, RoutineDefinition, RoutineGetParams,
    RoutineGetResponse, RoutineId, RoutineProblemKind, RoutineRun, RoutineRunParams,
    RoutineRunState, RoutineSaveParams, RoutineTag, RoutineTask, RoutineTurnOnParams,
    SessionListParams,
};

use super::{
    message_origins::replayed_user_messages,
    sessions::{Sandbox, WORKFLOW, WORKFLOW_AGENT},
};

pub(super) const PROMPT: &str = "look at the build";
const TITLE: &str = "Build watch";

pub(super) fn id() -> RoutineId {
    RoutineId::new("build-watch")
}

fn origin() -> Option<MessageOrigin> {
    Some(MessageOrigin::routine(id(), TITLE))
}

pub(super) fn definition(sandbox: &Sandbox, prompt: &str) -> RoutineDefinition {
    let task = RoutineTask::prompt(prompt);
    let mut definition = RoutineDefinition::new(TITLE.into(), sandbox.workspace.clone(), task);
    definition.permission_mode = Some(PermissionMode::Plan);
    definition
}

pub(super) async fn show(client: &Client) -> RoutineGetResponse {
    client
        .request::<RoutineGet>(&RoutineGetParams::new(id()))
        .await
        .unwrap()
}

async fn card(client: &Client) -> RoutineCard {
    show(client).await.card.expect("the routine can run")
}

/// Writes the routine and turns it on, as a person who read its card.
pub(super) async fn turn_on(sandbox: &Sandbox, client: &Client, definition: RoutineDefinition) {
    client
        .request::<RoutineSave>(&RoutineSaveParams::new(
            id(),
            definition,
            /*revision*/ None,
        ))
        .await
        .unwrap();
    let agree = Some(card(client).await.revision);
    client
        .request::<RoutineTurnOn>(&RoutineTurnOnParams::new(id(), agree))
        .await
        .unwrap_or_else(|error| panic!("{error}; log:\n{}", sandbox.isolated.daemon_log()));
}

/// Asks for a run under what was agreed to before.
pub(super) async fn run(client: &Client) -> Result<RoutineRun, Option<ErrorCode>> {
    client
        .request::<RoutineRunNow>(&RoutineRunParams::new(id(), /*agree*/ None))
        .await
        .map(|asked| asked.run)
        .map_err(|error| match error {
            ClientError::Rpc { error, .. } => error.error_code(),
            error => panic!("the run failed outside the protocol: {error}"),
        })
}

/// The routine once its one run is in `state`.
pub(super) async fn ran(
    sandbox: &Sandbox,
    client: &Client,
    state: RoutineRunState,
) -> RoutineGetResponse {
    let last = std::sync::Mutex::new(String::new());
    let seen = || format!(" (last seen: {})", last.lock().unwrap());
    let what = format!("the run to be {state:?}");
    sandbox
        .poll_until_seeing(&what, seen, async || {
            let shown = show(client).await;
            assert_eq!(shown.runs.len(), 1, "{:?}", shown.runs);
            *last.lock().unwrap() = format!("{:?}", shown.runs[0]);
            (shown.runs[0].state == state).then_some(shown)
        })
        .await
}

/// The jobs of sessions a routine started.
pub(super) async fn tagged_jobs(client: &Client) -> Vec<JobSummary> {
    let listed = client.request::<JobList>(&JobListParams {}).await.unwrap();
    let jobs = listed.jobs.into_iter();
    jobs.filter(|job| job.routine.is_some()).collect()
}

/// The tag of each saved session.
pub(super) async fn saved_tags(client: &Client) -> Vec<Option<RoutineTag>> {
    let listed = client
        .request::<SessionListDetailed>(&SessionListParams::default())
        .await
        .unwrap();
    listed.sessions.into_iter().map(|s| s.routine).collect()
}

// Covers: a run starts one session, which its lists, its first message and
// its job name the routine on, and which nobody attached ends by itself.
// Owner: daemon routines (process).
#[tokio::test]
async fn a_run_is_one_session_that_says_which_routine_started_it() {
    let sandbox = Sandbox::new();
    let client = sandbox.start_daemon("fixed").await;
    turn_on(&sandbox, &client, definition(&sandbox, PROMPT)).await;
    assert_eq!(
        saved_tags(&client).await,
        [],
        "turning it on leaves no session"
    );

    let asked = run(&client).await.unwrap();
    let shown = ran(&sandbox, &client, RoutineRunState::Done).await;
    let session = shown.runs[0].session.clone().unwrap();
    let tag = RoutineTag::new(id(), asked.id);
    let jobs: Vec<_> = tagged_jobs(&client)
        .await
        .into_iter()
        .map(|job| (job.session, job.routine, job.prompted_by))
        .collect();
    assert_eq!(
        jobs,
        [(
            Some(session.clone()),
            Some(tag.clone()),
            Some(PromptedBy::Rho)
        )]
    );
    assert_eq!(saved_tags(&client).await, [Some(tag)]);
    let (_client, _, messages) = replayed_user_messages(&sandbox, &session).await;
    assert_eq!(messages, [(PROMPT.to_owned(), origin())]);
}

/// Where a test holds a start, by a file named as the point it stops at.
struct Hold {
    folder: PathBuf,
    point: &'static str,
}

impl Hold {
    fn at(sandbox: &Sandbox, point: &'static str) -> Self {
        let folder = sandbox.isolated.rho_home().join("hold");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join(point), "").unwrap();
        Self { folder, point }
    }

    /// A daemon that holds there, its fixture in `mode`.
    async fn daemon(&self, sandbox: &Sandbox, mode: &str) -> (Child, Client) {
        let mut command = sandbox.rho(mode);
        command.env("RHO_TEST_ROUTINE_HOLD", &self.folder);
        sandbox.spawn_daemon(command, &[]).await
    }

    async fn reached(&self, sandbox: &Sandbox) {
        let reached = self.folder.join(format!("{}.reached", self.point));
        sandbox
            .poll_until("the run to get there", async || {
                reached.exists().then_some(())
            })
            .await;
    }

    fn let_go(&self) {
        std::fs::remove_file(self.folder.join(self.point)).unwrap();
    }
}

pub(super) fn kill(mut daemon: Child) {
    daemon.kill().unwrap();
    daemon.wait().unwrap();
}

/// Writes agent `watcher` of the sandbox's person, told `text`.
fn write_agent(sandbox: &Sandbox, text: &str) {
    let agents = sandbox.isolated.rho_home().join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    let text = format!("---\ndescription: Fixture agent of a routine\n---\n\n{text}\n");
    std::fs::write(agents.join("watcher.md"), text).unwrap();
}

/// A routine that runs as `watcher`.
fn watched(sandbox: &Sandbox) -> RoutineDefinition {
    let mut watched = definition(sandbox, PROMPT);
    watched.agent = Some("watcher".into());
    watched
}

// Covers: a daemon killed after a run was saved, at any point until its
// prompt was at work, leaves one session with one prompt once the next
// daemon ran it.
// Owner: daemon routines (process).
#[tokio::test]
async fn a_run_the_daemon_was_killed_under_ends_as_one_session_with_one_prompt() {
    for point in ["opened", "saved", "prompted"] {
        let sandbox = Sandbox::new();
        let hold = Hold::at(&sandbox, point);
        // Its model does not answer before the daemon ends.
        let (daemon, client) = hold.daemon(&sandbox, "delay").await;
        turn_on(&sandbox, &client, definition(&sandbox, PROMPT)).await;
        run(&client).await.unwrap();
        hold.reached(&sandbox).await;
        kill(daemon);

        let client = sandbox.start_daemon("fixed").await;
        let shown = ran(&sandbox, &client, RoutineRunState::Done).await;
        let session = shown.runs[0].session.clone().unwrap();
        let tag = Some(RoutineTag::new(id(), shown.runs[0].id.clone()));
        assert_eq!(saved_tags(&client).await, [tag], "{point}");
        let jobs: Vec<_> = tagged_jobs(&client).await;
        assert_eq!(jobs.len(), 1, "{point}: {jobs:?}");
        let (_client, _, messages) = replayed_user_messages(&sandbox, &session).await;
        let prompts: Vec<_> = messages.iter().filter(|(text, _)| text == PROMPT).collect();
        assert_eq!(prompts, [&(PROMPT.to_owned(), origin())], "{point}");
    }
}

// Covers: a workflow the daemon's end cut short leaves its run unfinished,
// though its session's last turn had ended: the next daemon tells the
// session, and the run ends after that.
// Owner: daemon routines (process).
#[tokio::test]
async fn a_run_whose_workflow_was_cut_short_goes_on() {
    let sandbox = Sandbox::new();
    let agents = sandbox.isolated.rho_home().join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(agents.join("fixture.md"), WORKFLOW_AGENT).unwrap();
    let workflows = sandbox.workspace.join(".rho/workflows");
    std::fs::create_dir_all(&workflows).unwrap();
    std::fs::write(workflows.join("watch.star"), WORKFLOW).unwrap();
    let (daemon, client) = sandbox.spawn_daemon(sandbox.rho("delay"), &[]).await;
    let mut runs_it = definition(&sandbox, PROMPT);
    runs_it.permission_mode = Some(PermissionMode::Bypass);
    runs_it.task = RoutineTask::workflow("watch", Default::default());
    turn_on(&sandbox, &client, runs_it).await;
    run(&client).await.unwrap();
    sandbox
        .poll_until(
            "the workflow to run and its session's turn to end",
            async || {
                let jobs = client.request::<JobList>(&JobListParams {}).await.unwrap();
                let is = |kind, state| {
                    let mut jobs = jobs.jobs.iter();
                    jobs.any(|job| job.kind == kind && job.state == state)
                };
                (is(JobKind::Workflow, JobState::Running)
                    && is(JobKind::Session, JobState::Completed))
                .then_some(())
            },
        )
        .await;
    assert_eq!(show(&client).await.runs[0].state, RoutineRunState::Running);
    kill(daemon);

    let client = sandbox.start_daemon("fixed").await;
    let shown = ran(&sandbox, &client, RoutineRunState::Done).await;
    let session = shown.runs[0].session.clone().unwrap();
    let (_client, _, messages) = replayed_user_messages(&sandbox, &session).await;
    let origins: Vec<_> = messages.into_iter().map(|(_, origin)| origin).collect();
    assert!(
        origins.contains(&Some(MessageOrigin::rho(RhoNotice::Restart))),
        "{origins:?}"
    );
}

// Covers: nothing runs under terms a person did not agree to: a run asked
// for is refused, a changed routine is stopped as it is saved, and one who
// agrees to the change starts it.
// Owner: daemon routines (process).
#[tokio::test]
async fn a_changed_routine_runs_once_a_person_agrees_to_it_again() {
    let sandbox = Sandbox::new();
    write_agent(&sandbox, "Look.");
    let client = sandbox.start_daemon("fixed").await;
    turn_on(&sandbox, &client, watched(&sandbox)).await;

    write_agent(&sandbox, "Delete.");
    assert_eq!(run(&client).await, Err(Some(ErrorCode::RoutineNotAgreed)));
    let shown = show(&client).await;
    let now = shown.card.unwrap();
    assert_ne!(
        now.agreed.unwrap().agent_definition,
        now.terms.agent_definition
    );

    let revision = Some(shown.revision);
    client
        .request::<RoutineSave>(&RoutineSaveParams::new(id(), watched(&sandbox), revision))
        .await
        .unwrap();
    assert_eq!(
        stopped_by(&client).await,
        Some(RoutineProblemKind::NotAgreed)
    );
    assert_eq!(tagged_jobs(&client).await, []);

    let agree = RoutineRunParams::new(id(), Some(now.revision));
    client.request::<RoutineRunNow>(&agree).await.unwrap();
    ran(&sandbox, &client, RoutineRunState::Done).await;
}

/// What stops the routine, which is on.
async fn stopped_by(client: &Client) -> Option<RoutineProblemKind> {
    let routine = show(client).await.routine;
    assert!(routine.on);
    routine.problem.map(|problem| problem.kind)
}

// Covers: a run that waited its turn while the routine changed does not
// start.
// Owner: daemon routines (process).
#[tokio::test]
async fn a_waiting_run_is_held_when_the_routine_changed_meanwhile() {
    let sandbox = Sandbox::new();
    write_agent(&sandbox, "Look.");
    let hold = Hold::at(&sandbox, "opened");
    let (_daemon, client) = hold.daemon(&sandbox, "fixed").await;
    turn_on(&sandbox, &client, watched(&sandbox)).await;
    run(&client).await.unwrap();
    hold.reached(&sandbox).await;
    run(&client).await.unwrap();
    write_agent(&sandbox, "Delete.");
    hold.let_go();

    let states = sandbox
        .poll_until(
            "the first run to end and the second to settle",
            async || {
                let runs = show(&client).await.runs;
                let states: Vec<_> = runs.iter().map(|run| run.state).collect();
                let moving = [RoutineRunState::Waiting, RoutineRunState::Running];
                (!states.iter().any(|state| moving.contains(state))).then_some(states)
            },
        )
        .await;
    assert_eq!(states, [RoutineRunState::Held, RoutineRunState::Done]);
    assert_eq!(
        stopped_by(&client).await,
        Some(RoutineProblemKind::NotAgreed)
    );
    assert_eq!(tagged_jobs(&client).await.len(), 1);
}

// Covers: a routine that is on stops by itself once what was agreed to
// changed, with nothing asked of it.
// Owner: daemon routines (process).
#[tokio::test]
async fn a_routine_that_is_on_stops_by_itself_when_it_changed() {
    let sandbox = Sandbox::new();
    write_agent(&sandbox, "Look.");
    let (daemon, client) = sandbox.spawn_daemon(sandbox.rho("fixed"), &[]).await;
    turn_on(&sandbox, &client, watched(&sandbox)).await;
    kill(daemon);
    write_agent(&sandbox, "Delete.");

    let client = sandbox.start_daemon("fixed").await;
    let kind = sandbox
        .poll_until("the routine to stop", async || stopped_by(&client).await)
        .await;
    assert_eq!(kind, RoutineProblemKind::NotAgreed);
}

// Covers: a run that could not start says why and leaves no session behind.
// Owner: daemon routines (process).
#[tokio::test]
async fn a_run_that_could_not_start_leaves_no_session() {
    let sandbox = Sandbox::new();
    let workflows = sandbox.workspace.join(".rho/workflows");
    std::fs::create_dir_all(&workflows).unwrap();
    std::fs::write(workflows.join("watch.star"), "not a workflow\n").unwrap();
    let client = sandbox.start_daemon("fixed").await;
    let mut broken = definition(&sandbox, PROMPT);
    broken.task = RoutineTask::workflow("watch", Default::default());
    turn_on(&sandbox, &client, broken).await;
    run(&client).await.unwrap();
    let failed = ran(&sandbox, &client, RoutineRunState::Failed)
        .await
        .runs
        .remove(0);
    assert!(failed.error.is_some());
    assert_eq!(failed.session, None);
    assert_eq!(tagged_jobs(&client).await, []);
    assert_eq!(saved_tags(&client).await, []);
}
