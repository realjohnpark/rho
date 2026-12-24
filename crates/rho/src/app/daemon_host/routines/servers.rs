//! The MCP servers a routine needs: how each is, for its card, and whether
//! a run may start.

use std::{
    collections::HashMap,
    sync::{Arc, MutexGuard, PoisonError},
};

use rho_protocol::{
    ClientEnvironment, ErrorCode, McpProbeOutcome, McpSecretSlot, RoutineId, RoutineMcpServer,
    RoutineMcpState, RoutineProblem, RoutineProblemKind, RoutineTerms, RpcError, SessionId,
    SessionMcpServerAnswer, SessionMcpStatus,
};

use super::{logged, unix_now, Routines};
use crate::{
    agent::AgentRuntime,
    app::{
        configured_mcp::ConfiguredMcp,
        daemon_host::{machine::blocking, mcp_probe::saved_server, sessions::session_environment},
        routines::{store::StoredRoutine, terms},
    },
    config::Config,
    session_environment::SessionEnvironment,
    tools::mcp::{
        config::{McpConfig, McpServerConfig},
        McpAuthorizationMode, McpProbeSecrets, McpProbeStoredSecrets, McpProbeTokens, McpRoots,
        McpSessionOptions,
    },
    workspace::ProjectTrusts,
};

/// How long a server that doesn't start may take to recover before it needs
/// a person, in seconds.
const RECOVERS_WITHIN: u64 = 10 * 60;

/// The least and the most seconds between two tries of a server that
/// doesn't start.
const TRY_EVERY: (u64, u64) = (60, 15 * 60);

/// A try of the servers that stop a routine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Try {
    UnderWay,
    /// It ended then, in Unix seconds.
    Ended(u64),
}

/// The MCP servers a card shows.
#[derive(Default)]
pub(super) struct ServersShown {
    pub(super) needed: Vec<RoutineMcpServer>,
    pub(super) others: Vec<String>,
}

/// The servers a routine's runs have.
struct Servers {
    all: McpConfig,
    /// Those they have without what the routine trusts the project with.
    without_project: McpConfig,
    /// Why they have none.
    none: Option<String>,
}

impl Servers {
    /// Reads files, so not for a runtime thread.
    fn of(routine: &StoredRoutine, config: &Config) -> Result<Self, String> {
        let definition = &routine.definition;
        let within = |trusts| {
            ConfiguredMcp::discover(&config.mcp, Some(&definition.folder), trusts).merged()
        };
        Ok(match terms::runtime(definition)? {
            AgentRuntime::Rho => Self {
                all: within(terms::trusts(&definition.trust)),
                without_project: within(ProjectTrusts::UNTRUSTED),
                none: None,
            },
            runtime => Self {
                all: McpConfig::default(),
                without_project: McpConfig::default(),
                none: Some(format!(
                    "its agent runs on {}, which gets no MCP servers from rho",
                    runtime.display_name()
                )),
            },
        })
    }

    /// Server `identity`, or why no run has it.
    fn find(&self, identity: &str) -> Result<McpServerConfig, String> {
        if let Some(none) = &self.none {
            return Err(none.clone());
        }
        let server = saved_server(&self.all, identity).map_err(|error| error.message)?;
        match server.enabled {
            true => Ok(server),
            false => Err(disabled(identity)),
        }
    }
}

fn disabled(identity: &str) -> String {
    format!("MCP server `{identity}` is disabled; set `enabled = true` for it in config.toml")
}

fn is(identity: &str, state: RoutineMcpState, error: Option<String>) -> RoutineMcpServer {
    let mut server = RoutineMcpServer::new(identity);
    server.state = Some(state);
    server.error = error;
    server
}

fn needs_secret(identity: &str, missing: &[McpSecretSlot]) -> RoutineMcpServer {
    let commands: Vec<String> = missing
        .iter()
        .map(|slot| format!("`rho mcp secret set {identity} {}`", slot.name))
        .collect();
    let error = format!(
        "it needs a secret; store it with {}",
        commands.join(" and ")
    );
    is(identity, RoutineMcpState::NeedsSecret, Some(error))
}

fn needs_login(identity: &str) -> RoutineMcpServer {
    let error = format!("it needs you to sign in, with `/mcp login {identity}` in rho");
    is(identity, RoutineMcpState::NeedsLogin, Some(error))
}

/// How server `identity` is, by what came of starting it once.
fn probed(identity: &str, outcome: McpProbeOutcome) -> RoutineMcpServer {
    let failed = |error: String, stderr: Option<String>| {
        let said = stderr
            .as_deref()
            .and_then(|text| text.lines().rev().find(|line| !line.trim().is_empty()))
            .map(|line| format!(": {}", line.trim()))
            .unwrap_or_default();
        is(identity, RoutineMcpState::Failed, Some(error + &said))
    };
    match outcome {
        McpProbeOutcome::Connected { .. } => is(identity, RoutineMcpState::Ready, None),
        McpProbeOutcome::NeedsSecret { missing } => needs_secret(identity, &missing),
        McpProbeOutcome::NeedsLogin { .. } => needs_login(identity),
        McpProbeOutcome::SpawnFailed { error } => failed(error, None),
        McpProbeOutcome::Failed { error, stderr_tail } => failed(error, stderr_tail),
        McpProbeOutcome::Exited {
            exit_code: Some(code),
            stderr_tail,
        } => failed(format!("it exited with code {code}"), stderr_tail),
        McpProbeOutcome::TimedOut {
            limit_secs,
            stderr_tail,
        } => failed(format!("it took more than {limit_secs} s"), stderr_tail),
        // `McpProbeOutcome` is non-exhaustive.
        _ => failed("it exited".to_owned(), None),
    }
}

/// How server `identity` is in a session, which lists it as `row` if it has
/// it.
fn in_session(identity: &str, row: Option<&SessionMcpServerAnswer>) -> RoutineMcpServer {
    let Some(row) = row else {
        let error = "the routine's sessions have no such MCP server".to_owned();
        return is(identity, RoutineMcpState::NotConfigured, Some(error));
    };
    let error = row.server.error.clone();
    match row.server.status {
        SessionMcpStatus::Connected => is(identity, RoutineMcpState::Ready, None),
        SessionMcpStatus::NeedsSecret => needs_secret(identity, &row.missing_secrets),
        SessionMcpStatus::NeedsLogin => needs_login(identity),
        SessionMcpStatus::Disabled => is(
            identity,
            RoutineMcpState::NotConfigured,
            Some(disabled(identity)),
        ),
        SessionMcpStatus::InvalidConfig | SessionMcpStatus::NotLoaded => {
            is(identity, RoutineMcpState::NotConfigured, error)
        }
        // `SessionMcpStatus` is non-exhaustive.
        _ => is(identity, RoutineMcpState::Failed, error),
    }
}

/// What keeps a run from starting while `servers` are as they are: a person
/// has to settle all but one that only failed to start.
fn problem_of(servers: &[RoutineMcpServer], now: u64) -> Option<RoutineProblem> {
    let unready: Vec<&RoutineMcpServer> = servers
        .iter()
        .filter(|server| server.state != Some(RoutineMcpState::Ready))
        .collect();
    if unready.is_empty() {
        return None;
    }
    let text: Vec<String> = unready
        .iter()
        .map(|server| {
            let error = server.error.as_deref().unwrap_or("it did not start");
            format!("MCP server {}: {error}", server.identity)
        })
        .collect();
    let problem = RoutineProblem::new(RoutineProblemKind::McpServer, text.join("; "), now);
    let may_recover = |server: &&RoutineMcpServer| server.state == Some(RoutineMcpState::Failed);
    Some(match unready.iter().all(may_recover) {
        true => problem.after(RECOVERS_WITHIN),
        false => problem,
    })
}

/// Whether to try again the servers behind `problem`, after `tried`: each
/// time it is looked at when a person has to settle it, so what they did
/// counts at once, else ever more seldom.
fn due(problem: &RoutineProblem, tried: Option<Try>, now: u64) -> bool {
    let last = match tried {
        Some(Try::UnderWay) => return false,
        Some(Try::Ended(at)) => at.max(problem.since),
        None => problem.since,
    };
    if problem.needs_you_at == problem.since {
        return true;
    }
    let (least, most) = TRY_EVERY;
    now >= last + (last - problem.since).clamp(least, most)
}

impl Routines {
    /// The servers on the card of `routine`, whose terms are `terms`. With
    /// `probe`, those it needs are started once, but for the project's while
    /// nobody agreed to trust it.
    pub(super) async fn servers_shown(
        &self,
        routine: &StoredRoutine,
        terms: &RoutineTerms,
        probe: bool,
    ) -> Result<ServersShown, RpcError> {
        let needed = &terms.mcp_servers;
        let servers = self.servers(routine).await?;
        let mut shown = ServersShown {
            needed: Vec::new(),
            others: servers
                .all
                .servers
                .iter()
                .filter(|(identity, server)| server.enabled && !needed.contains(identity))
                .map(|(identity, _)| identity.clone())
                .collect(),
        };
        if !probe || needed.is_empty() {
            shown.needed = needed.iter().map(RoutineMcpServer::new).collect();
            return Ok(shown);
        }
        let environment = self
            .environment(&terms.trust)
            .await
            .map_err(|text| RpcError::new(ErrorCode::SessionOpenFailed, text))?;
        let agreed = routine.agreed_to(terms);
        let (may_start, unknown): (Vec<_>, Vec<_>) = needed.iter().cloned().partition(|identity| {
            agreed
                || servers.all.servers.get(identity)
                    == servers.without_project.servers.get(identity)
        });
        shown.needed = self.start_each(&servers, &may_start, &environment).await?;
        shown
            .needed
            .extend(unknown.into_iter().map(RoutineMcpServer::new));
        shown.needed.sort_by(|a, b| a.identity.cmp(&b.identity));
        Ok(shown)
    }

    /// What keeps the servers `needed` from serving a run of `routine`, each
    /// started once to find out.
    pub(super) async fn not_ready(
        &self,
        routine: &StoredRoutine,
        needed: &[String],
        environment: &ClientEnvironment,
    ) -> Result<Option<RoutineProblem>, RpcError> {
        if needed.is_empty() {
            return Ok(None);
        }
        let servers = self.servers(routine).await?;
        let started = self.start_each(&servers, needed, environment).await?;
        Ok(problem_of(&started, unix_now()))
    }

    /// What keeps the servers `needed` from serving `session`, just opened.
    pub(super) async fn not_ready_in(
        &self,
        session: &SessionId,
        needed: &[String],
    ) -> Result<Option<RoutineProblem>, RpcError> {
        if needed.is_empty() {
            return Ok(None);
        }
        let rows = self.sessions.mcp_once_started(session).await?.servers;
        let servers: Vec<RoutineMcpServer> = needed
            .iter()
            .map(|identity| {
                let row = rows.iter().find(|row| row.server.identity == *identity);
                in_session(identity, row)
            })
            .collect();
        Ok(problem_of(&servers, unix_now()))
    }

    /// Tries the servers behind `problem`, which stops `routine`, again if
    /// it is time to, beside whatever else runs.
    pub(super) fn try_servers_again(
        self: &Arc<Self>,
        routine: &StoredRoutine,
        problem: &RoutineProblem,
    ) {
        {
            let mut tried = self.tried();
            if !due(problem, tried.get(&routine.id).copied(), unix_now()) {
                return;
            }
            tried.insert(routine.id.clone(), Try::UnderWay);
        }
        let routines = Arc::clone(self);
        let routine = routine.clone();
        tokio::spawn(async move {
            let tried = routines.try_servers(&routine).await;
            logged("try a routine's MCP servers again", tried);
            let ended = Try::Ended(unix_now());
            routines.tried().insert(routine.id.clone(), ended);
            routines.poked.notify_one();
        });
    }

    /// Starts the servers `routine` needs once, and has what came of it stop
    /// the routine, or nothing.
    async fn try_servers(&self, routine: &StoredRoutine) -> Result<(), RpcError> {
        let environment = self
            .environment(&routine.definition.trust)
            .await
            .map_err(|text| RpcError::new(ErrorCode::SessionOpenFailed, text))?;
        let needed = &routine.definition.mcp_servers;
        let problem = self.not_ready(routine, needed, &environment).await?;
        // Something else may stop it since, or nothing.
        let id = routine.id.clone();
        let current = self.stored(move |store| store.get(&id)).await?;
        if current.problem == routine.problem {
            self.stop_for(&routine.id, problem).await?;
        }
        Ok(())
    }

    fn tried(&self) -> MutexGuard<'_, HashMap<RoutineId, Try>> {
        self.tried.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn servers(&self, routine: &StoredRoutine) -> Result<Servers, RpcError> {
        let config = self.config().await?;
        let routine = routine.clone();
        blocking(move || Servers::of(&routine, &config))
            .await?
            .map_err(|text| RpcError::new(ErrorCode::RoutineInvalid, text))
    }

    /// Starts each server of `identities` once, side by side, as
    /// `rho/mcp/probe` does.
    async fn start_each(
        &self,
        servers: &Servers,
        identities: &[String],
        environment: &ClientEnvironment,
    ) -> Result<Vec<RoutineMcpServer>, RpcError> {
        let options = McpSessionOptions::new(
            self.config().await?.max_output_bytes,
            McpRoots::default(),
            McpAuthorizationMode::NonInteractive,
            SessionEnvironment::new(session_environment(environment)?),
        );
        let starts = identities.iter().map(|identity| {
            let options = options.clone();
            async move {
                let server = match servers.find(identity) {
                    Ok(server) => server,
                    Err(error) => return is(identity, RoutineMcpState::NotConfigured, Some(error)),
                };
                let secrets = McpProbeSecrets {
                    unsaved: Default::default(),
                    stored: McpProbeStoredSecrets::Read,
                    tokens: McpProbeTokens::Saved,
                };
                let outcome = crate::tools::mcp::probe(identity, &server, options, secrets).await;
                probed(identity, outcome)
            }
        });
        Ok(futures_util::future::join_all(starts).await)
    }
}

#[cfg(test)]
#[path = "servers_tests.rs"]
mod tests;
