//! `rho routines`: the routines of this machine, kept and run by its daemon.

use std::io::{IsTerminal as _, Read as _, Write as _};

use anyhow::Context as _;
use rho_protocol::{
    methods, Client, ClientError, DaemonFeature, ErrorCode, ProjectPart, RoutineCard,
    RoutineDefinition, RoutineGetParams, RoutineGetResponse, RoutineId, RoutineListParams,
    RoutineMcpServer, RoutineMcpState, RoutinePauseParams, RoutineRemoveParams, RoutineRun,
    RoutineRunParams, RoutineRunState, RoutineSaveParams, RoutineSummary, RoutineTask,
    RoutineTerms, RoutineTurnOnParams,
};

use super::daemon_cli::{self, Reach};
use crate::{
    caller_context::CallerContext,
    cli::{NewRoutineArgs, RoutinesCommand},
    control_chars::{escape_controls, LineBreaks},
    daemon::ConnectAs,
    permission::PermissionMode,
    workspace::{ProjectTrust, ProjectTrusts},
};

/// How many of its runs `show` prints.
const RUNS_SHOWN: usize = 10;

pub(super) async fn run(command: Option<RoutinesCommand>, json: bool) -> anyhow::Result<()> {
    match command.unwrap_or(RoutinesCommand::List { json }) {
        RoutinesCommand::List { json } => list(json).await,
        RoutinesCommand::Show { id, json } => show(id, json).await,
        RoutinesCommand::New(args) => new(args).await,
        RoutinesCommand::On { id } => turn_on(RoutineId::new(id)).await,
        RoutinesCommand::Off { id } => {
            let id = RoutineId::new(id);
            let client = connect().await?;
            client
                .request::<methods::RoutinePause>(&RoutinePauseParams::new(id.clone()))
                .await?;
            println!("turned {id} off");
            Ok(())
        }
        RoutinesCommand::Run { id } => run_now(RoutineId::new(id)).await,
        RoutinesCommand::Remove { id } => {
            let id = RoutineId::new(id);
            let client = connect().await?;
            client
                .request::<methods::RoutineRemove>(&RoutineRemoveParams::new(id.clone()))
                .await?;
            println!("removed {id}");
            Ok(())
        }
    }
}

async fn connect() -> anyhow::Result<Client> {
    let connection = daemon_cli::connect_with(Reach::StartIfNeeded, ConnectAs::Frontend).await?;
    let client = connection.client;
    anyhow::ensure!(
        client.daemon_features().contains(&DaemonFeature::Routines),
        "the rho daemon is older than this rho and keeps no routines; run `rho daemon restart` once its jobs finish, then try again"
    );
    Ok(client)
}

async fn get(client: &Client, params: RoutineGetParams) -> Result<RoutineGetResponse, ClientError> {
    client.request::<methods::RoutineGet>(&params).await
}

async fn list(json: bool) -> anyhow::Result<()> {
    let client = connect().await?;
    let listed = client
        .request::<methods::RoutineList>(&RoutineListParams::default())
        .await?;
    if json {
        println!("{}", serde_json::to_string_pretty(&listed)?);
    } else if listed.routines.is_empty() {
        println!("no routines");
    } else {
        for routine in &listed.routines {
            println!("{}", row(routine));
        }
    }
    Ok(())
}

/// A routine on one line: its id, what it is doing or needs, its title.
fn row(routine: &RoutineSummary) -> String {
    let state = match (&routine.problem, routine.on) {
        (Some(problem), _) if problem.needs_you_at > unix_now() => {
            format!("trying again: {}", problem.text)
        }
        (Some(problem), _) => format!("stopped: {}", problem.text),
        (None, true) => "on".to_owned(),
        (None, false) => "off".to_owned(),
    };
    let counts = [
        (routine.counts.needs_you, "need you"),
        (routine.counts.working, "working"),
        (routine.counts.queued, "waiting"),
    ];
    let counts = counts
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"));
    let last = routine
        .last_run
        .as_ref()
        .map(|last| format!("last {} {}", state_name(last.state), when(last.at)));
    let parts: Vec<String> = [state].into_iter().chain(counts).chain(last).collect();
    line(&format!(
        "{}  {}  ({})",
        routine.id,
        routine.title,
        parts.join(", ")
    ))
}

async fn show(id: String, json: bool) -> anyhow::Result<()> {
    let client = connect().await?;
    let shown = get(&client, RoutineGetParams::new(RoutineId::new(id))).await?;
    if json {
        println!("{}", serde_json::to_string_pretty(&shown)?);
        return Ok(());
    }
    println!("{}", row(&shown.routine));
    match (&shown.card, &shown.blocked) {
        (Some(card), _) => print!("{}", card_text(card)),
        (None, blocked) => println!(
            "it can't run: {}",
            line(
                blocked
                    .as_deref()
                    .unwrap_or("something it names is missing")
            )
        ),
    }
    for run in shown.runs.iter().take(RUNS_SHOWN) {
        println!("{}", run_line(run));
    }
    let more = shown.routine.counts.runs.saturating_sub(RUNS_SHOWN as u64);
    if more > 0 {
        println!(
            "and {more} earlier; --json lists up to {}",
            rho_protocol::ROUTINE_RUNS_SHOWN
        );
    }
    Ok(())
}

fn run_line(run: &RoutineRun) -> String {
    let at = run.ended_at.or(run.started_at).unwrap_or(run.asked_at);
    let session = run
        .session
        .as_ref()
        .map(|session| format!("  {session}"))
        .unwrap_or_default();
    let error = run
        .error
        .as_ref()
        .map(|error| format!("  {error}"))
        .unwrap_or_default();
    line(&format!(
        "  {}  {}{session}{error}",
        when(at),
        state_name(run.state)
    ))
}

async fn new(args: NewRoutineArgs) -> anyhow::Result<()> {
    let id = RoutineId::new(args.id);
    let folder = args.folder.unwrap_or_else(|| ".".into());
    let folder = folder
        .canonicalize()
        .with_context(|| format!("could not find {}", folder.display()))?;
    let task = match args.workflow {
        Some(name) => {
            let inputs = args.inputs.as_deref().unwrap_or("{}");
            let inputs = serde_json::from_str(inputs).context("--inputs is not one JSON object")?;
            RoutineTask::workflow(name, inputs)
        }
        None => RoutineTask::prompt(prompt(args.prompt.unwrap_or_default())?),
    };
    let title = args.title.unwrap_or_else(|| id.to_string());
    let folder = crate::paths::without_verbatim_prefix(folder);
    let mut definition = RoutineDefinition::new(title, folder, task);
    definition.agent = args.agent;
    definition.permission_mode = args.permission_mode.map(Into::into);
    definition.worktree = args.worktree;
    definition.trust = trusted(ProjectTrusts::of_this_process());
    definition.mcp_servers = args.needs_mcp;
    let client = connect().await?;
    client
        .request::<methods::RoutineSave>(&RoutineSaveParams::new(
            id.clone(),
            definition,
            /*revision*/ None,
        ))
        .await?;
    println!("wrote {id}, which is off; `rho routines on {id}` turns it on");
    Ok(())
}

fn prompt(argument: String) -> anyhow::Result<String> {
    if argument != "-" {
        return Ok(argument);
    }
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .context("could not read the prompt from stdin")?;
    Ok(text)
}

/// What `trusts` trusts a project with.
fn trusted(trusts: ProjectTrusts) -> Vec<ProjectPart> {
    let ProjectTrusts {
        hooks,
        agents,
        plugins,
        openapi,
    } = trusts;
    [
        (ProjectPart::Hooks, hooks),
        (ProjectPart::Agents, agents),
        (ProjectPart::Plugins, plugins),
        (ProjectPart::Openapi, openapi),
    ]
    .into_iter()
    .filter(|(_, trust)| *trust == ProjectTrust::Trusted)
    .map(|(part, _)| part)
    .collect()
}

async fn turn_on(id: RoutineId) -> anyhow::Result<()> {
    may_agree()?;
    let client = connect().await?;
    let (_, card) = card(&client, &id).await?;
    let unready = |server: &RoutineMcpServer| {
        server
            .state
            .is_some_and(|state| state != RoutineMcpState::Ready)
    };
    if card.mcp_servers.iter().any(unready) {
        print!("{}", card_text(&card));
        anyhow::bail!("could not turn {id} on: an MCP server it needs is not ready");
    }
    if !agrees(&card, &format!("turn {id} on?"))? {
        println!("{id} stays as it was");
        return Ok(());
    }
    client
        .request::<methods::RoutineTurnOn>(&RoutineTurnOnParams::new(
            id.clone(),
            Some(card.revision),
        ))
        .await?;
    println!("turned {id} on");
    Ok(())
}

async fn run_now(id: RoutineId) -> anyhow::Result<()> {
    let client = connect().await?;
    let run = |agree| {
        let params = RoutineRunParams::new(id.clone(), agree);
        let client = &client;
        async move { client.request::<methods::RoutineRunNow>(&params).await }
    };
    let asked = match run(None).await {
        Err(ClientError::Rpc { error, .. })
            if error.error_code() == Some(ErrorCode::RoutineNotAgreed) =>
        {
            may_agree()?;
            let (routine, card) = card(&client, &id).await?;
            // Agreeing settles what stopped one that is on.
            let question = match routine.on {
                true => format!("run {id} now, and keep it on?"),
                false => format!("run {id} once?"),
            };
            if !agrees(&card, &question)? {
                println!("{id} did not run");
                return Ok(());
            }
            run(Some(card.revision)).await?
        }
        asked => asked?,
    };
    match asked.run.state {
        RoutineRunState::Held => println!("{id} waits: `rho routines` says what stops it"),
        _ => println!("{id} runs; `rho routines show {id}` follows it"),
    }
    Ok(())
}

/// The routine, and what a person agrees to.
async fn card(client: &Client, id: &RoutineId) -> anyhow::Result<(RoutineSummary, RoutineCard)> {
    let shown = get(client, RoutineGetParams::new(id.clone()).probing()).await?;
    let blocked = shown.blocked.unwrap_or_default();
    let card = shown
        .card
        .with_context(|| format!("could not run {id}: {}", line(&blocked)))?;
    Ok((shown.routine, card))
}

/// Refuses an agent's process: what runs unattended is a person's to agree
/// to.
fn may_agree() -> anyhow::Result<()> {
    let caller = CallerContext::from_env(|name| std::env::var_os(name))?;
    let at_terminal = crate::stdio::stdin_is_terminal() && std::io::stdout().is_terminal();
    anyhow::ensure!(
        caller.is_root() && at_terminal,
        "could not agree to what the routine does: only a person does, in a terminal"
    );
    Ok(())
}

fn agrees(card: &RoutineCard, question: &str) -> anyhow::Result<bool> {
    if let Some(agreed) = &card.agreed {
        println!("it changed. before:\n{}\nnow:", terms_text(agreed));
    }
    print!("{}", card_text(card));
    print!("{question} [y/N] ");
    std::io::stdout().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    let answer = answer.trim();
    Ok(answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes"))
}

/// The terms of `card`, and how the MCP servers its runs have are.
fn card_text(card: &RoutineCard) -> String {
    let mut text = terms_text(&card.terms);
    let servers: Vec<&RoutineMcpServer> = card
        .mcp_servers
        .iter()
        .filter(|server| server.state.is_some())
        .collect();
    if !servers.is_empty() {
        text += "  mcp servers it needs:\n";
    }
    for server in servers {
        let state = match (server.state, &server.error) {
            (Some(RoutineMcpState::Ready), _) => "ready",
            (_, Some(error)) => error,
            (_, None) => "not ready",
        };
        text += &format!("    {}: {}\n", line(&server.identity), line(state));
    }
    if !card.other_mcp_servers.is_empty() {
        let others = card.other_mcp_servers.join(", ");
        text += &format!("  other mcp servers it can use: {}\n", line(&others));
    }
    text
}

/// Everything a person agrees to, whatever text it holds shown so that none
/// of it can hide or move the rest.
fn terms_text(terms: &RoutineTerms) -> String {
    let mut text = String::new();
    let mut field = |name: &str, value: &str| {
        text += &format!("  {name:<12}{}\n", line(value));
    };
    field("folder", &terms.folder.display().to_string());
    if terms.worktree {
        field("worktree", "a new one for each run");
    }
    field("agent", &terms.agent);
    field("permission", mode_text(terms.permission_mode));
    if !terms.trust.is_empty() {
        let parts: Vec<&str> = terms.trust.iter().map(|part| part_name(*part)).collect();
        field("trusts", &format!("the project's {}", parts.join(", ")));
    }
    if !terms.mcp_servers.is_empty() {
        field("needs mcp", &terms.mcp_servers.join(", "));
    }
    let mut blocks = Vec::new();
    match &terms.task {
        RoutineTask::Prompt { text, .. } => blocks.push(("prompt", text.as_str())),
        RoutineTask::Workflow { name, inputs, .. } => {
            field("workflow", name);
            if !inputs.is_empty() {
                let inputs = serde_json::to_string(inputs).unwrap_or_default();
                field("inputs", &inputs);
            }
        }
        _ => field("task", "of a kind this rho does not know"),
    }
    if let Some(source) = &terms.workflow_definition {
        blocks.push(("workflow source", source));
    }
    if let Some(source) = &terms.agent_definition {
        blocks.push(("agent definition", source));
    }
    for (name, block) in blocks {
        text += &format!("  {name}:\n");
        for block_line in block.lines() {
            text += &format!("    {}\n", line(block_line));
        }
    }
    text
}

fn mode_text(mode: rho_protocol::PermissionMode) -> &'static str {
    match PermissionMode::try_from(mode) {
        Ok(PermissionMode::Bypass) => "bypass: it runs commands without asking",
        Ok(PermissionMode::Auto) => "auto: a model decides what it may run",
        Ok(PermissionMode::AllowEdits) => "allow_edits: it asks before it runs commands",
        Ok(PermissionMode::Supervised) => "supervised: it asks before it changes anything",
        Ok(PermissionMode::Plan) => "plan: it changes nothing",
        Err(_) => "one this rho does not know",
    }
}

fn part_name(part: ProjectPart) -> &'static str {
    match part {
        ProjectPart::Hooks => "hooks",
        ProjectPart::Agents => "agents",
        ProjectPart::Plugins => "plugins",
        ProjectPart::Openapi => "openapi tools",
        // `ProjectPart` is non-exhaustive.
        _ => "unknown parts",
    }
}

fn state_name(state: RoutineRunState) -> &'static str {
    match state {
        RoutineRunState::Waiting => "waiting",
        RoutineRunState::Running => "running",
        RoutineRunState::NeedsYou => "needs you",
        RoutineRunState::Done => "done",
        RoutineRunState::Failed => "failed",
        RoutineRunState::Held => "held",
        // `RoutineRunState` is non-exhaustive.
        _ => "unknown",
    }
}

fn unix_now() -> u64 {
    u64::try_from(chrono::Utc::now().timestamp()).unwrap_or_default()
}

fn when(at: u64) -> String {
    i64::try_from(at)
        .ok()
        .and_then(|at| chrono::DateTime::from_timestamp(at, 0))
        .map(|at| {
            at.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// `text` as one line, with nothing a terminal acts on.
fn line(text: &str) -> String {
    escape_controls(text, LineBreaks::Escape)
}

#[cfg(test)]
#[path = "routines_cli_tests.rs"]
mod tests;
