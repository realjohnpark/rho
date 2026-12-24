//! `rho/routine/*`.

use std::sync::Arc;

use rho_protocol::{
    ErrorCode, RoutineCard, RoutineChangeResponse, RoutineGetParams, RoutineGetResponse, RoutineId,
    RoutinePauseParams, RoutineRemoveParams, RoutineRemoveResponse, RoutineRunParams,
    RoutineRunResponse, RoutineSaveParams, RoutineService, RoutineTag, RoutineTerms,
    RoutineTurnOnParams, RoutineWatch, RpcError, ROUTINE_RUNS_SHOWN,
};

use super::Routines;
use crate::app::routines::{
    record::{self, digest},
    runs::{Asker, HeldReason, StartRequest, Started, Urgency},
    store::StoredRoutine,
};

/// The routines a machine's calls reach: a daemon's, or none.
#[derive(Clone, Default)]
pub(in crate::app::daemon_host) struct RoutineCalls(Option<Arc<Routines>>);

impl RoutineCalls {
    pub(in crate::app::daemon_host) fn of(routines: Arc<Routines>) -> Self {
        Self(Some(routines))
    }

    fn routines(&self) -> Result<&Arc<Routines>, RpcError> {
        self.0.as_ref().ok_or_else(|| {
            RpcError::new(ErrorCode::MethodNotFound, "this machine keeps no routines")
        })
    }
}

impl RoutineService for RoutineCalls {
    async fn watch(&self) -> Result<RoutineWatch, RpcError> {
        let routines = self.routines()?;
        let list = routines.list.subscribe();
        routines.publish().await;
        Ok(RoutineWatch::new(list))
    }

    async fn get(&self, params: RoutineGetParams) -> Result<RoutineGetResponse, RpcError> {
        self.routines()?.get(params).await
    }

    async fn save(&self, params: RoutineSaveParams) -> Result<RoutineChangeResponse, RpcError> {
        let routines = self.routines()?;
        routines.save(params).await
    }

    async fn turn_on(
        &self,
        params: RoutineTurnOnParams,
    ) -> Result<RoutineChangeResponse, RpcError> {
        let routines = self.routines()?;
        routines.turn_on(params).await
    }

    async fn pause(&self, params: RoutinePauseParams) -> Result<RoutineChangeResponse, RpcError> {
        let routines = self.routines()?;
        let id = params.routine.clone();
        routines.stored(move |store| store.pause(&id)).await?;
        routines.changed(params.routine).await
    }

    async fn run(&self, params: RoutineRunParams) -> Result<RoutineRunResponse, RpcError> {
        self.routines()?.run_now(params).await
    }

    async fn remove(&self, params: RoutineRemoveParams) -> Result<RoutineRemoveResponse, RpcError> {
        let routines = self.routines()?;
        routines
            .stored(move |store| store.remove(&params.routine))
            .await?;
        routines.publish().await;
        Ok(RoutineRemoveResponse::default())
    }
}

impl Routines {
    async fn get(&self, params: RoutineGetParams) -> Result<RoutineGetResponse, RpcError> {
        let RoutineGetParams {
            routine: id,
            probe_mcp,
            ..
        } = params;
        let (routine, summary, runs) = self
            .stored(move |store| {
                Ok((
                    store.get(&id)?,
                    store.summary(&id)?,
                    store.runs(&id, ROUTINE_RUNS_SHOWN)?,
                ))
            })
            .await?;
        let stopped = routine.problem.is_some();
        let mut answer =
            RoutineGetResponse::new(summary, routine.definition.clone(), routine.revision());
        match self.terms(&routine).await {
            Ok(terms) => {
                let servers = self.servers_shown(&routine, &terms, probe_mcp).await?;
                let agreed = routine.agreed.filter(|agreed| *agreed != terms);
                let mut card = RoutineCard::new(digest(&terms), terms);
                card.agreed = agreed;
                card.mcp_servers = servers.needed;
                card.other_mcp_servers = servers.others;
                answer.card = Some(card);
            }
            Err(missing) => answer.blocked = Some(missing),
        }
        answer.runs = runs.iter().map(|run| run.to_wire(stopped)).collect();
        Ok(answer)
    }

    async fn save(
        self: &Arc<Self>,
        params: RoutineSaveParams,
    ) -> Result<RoutineChangeResponse, RpcError> {
        let RoutineSaveParams {
            routine: id,
            mut definition,
            revision,
            ..
        } = params;
        record::check_id(&id)
            .and_then(|()| record::check(&definition))
            .map_err(|refused| RpcError::new(ErrorCode::RoutineInvalid, refused.to_string()))?;
        if definition.permission_mode.is_none() {
            definition.permission_mode = Some(self.config().await?.permission_mode.into());
        }
        let routine = {
            let id = id.clone();
            self.stored(move |store| {
                store.save(&id, &definition, revision.as_deref())?;
                store.get(&id)
            })
            .await?
        };
        if routine.on {
            self.check(&routine).await?;
        }
        self.changed(id).await
    }

    async fn turn_on(
        &self,
        params: RoutineTurnOnParams,
    ) -> Result<RoutineChangeResponse, RpcError> {
        let id = params.routine;
        let (routine, terms) = self.agreed_terms(&id, params.agree.as_deref()).await?;
        self.check_opens(&routine).await?;
        self.agree(&id, terms, /*turn_on*/ true).await?;
        self.changed(id).await
    }

    async fn run_now(
        self: &Arc<Self>,
        params: RoutineRunParams,
    ) -> Result<RoutineRunResponse, RpcError> {
        let id = params.routine;
        let (_, terms) = self.agreed_terms(&id, params.agree.as_deref()).await?;
        self.agree(&id, terms, /*turn_on*/ false).await?;
        let request = StartRequest {
            routine: id.clone(),
            key: format!("asked:{}", uuid::Uuid::new_v4()),
            item: None,
            content: String::new(),
            urgency: Urgency::Normal,
        };
        match self.start(request, Asker::Person).await? {
            Started::Accepted
            | Started::AlreadyStarted
            | Started::Held(HeldReason::Problem(_) | HeldReason::Off) => {}
        }
        let run = self
            .stored(move |store| {
                let run = store.newest_asked(&id)?;
                let stopped = store.get(&id)?.problem.is_some();
                Ok(run.map(|run| run.to_wire(stopped)))
            })
            .await?;
        run.map(RoutineRunResponse::new)
            .ok_or_else(|| RpcError::new(ErrorCode::InternalError, "the run was removed meanwhile"))
    }

    /// The routine and its terms now, which must be those `agree` stands
    /// for, or with `None` those a person agreed to before.
    async fn agreed_terms(
        &self,
        id: &RoutineId,
        agree: Option<&str>,
    ) -> Result<(StoredRoutine, RoutineTerms), RpcError> {
        let id = id.clone();
        let routine = self.stored(move |store| store.get(&id)).await?;
        let terms = self
            .terms(&routine)
            .await
            .map_err(|missing| RpcError::new(ErrorCode::RoutineInvalid, missing))?;
        let agreed = match agree {
            Some(agree) => digest(&terms) == agree,
            None => routine.agreed_to(&terms),
        };
        if !agreed {
            let why = match (agree, &routine.agreed) {
                (None, None) => "nobody agreed to what the routine does yet",
                (Some(_), _) | (None, Some(_)) => "what the routine does changed",
            };
            return Err(RpcError::new(ErrorCode::RoutineNotAgreed, why));
        }
        Ok((routine, terms))
    }

    async fn agree(
        &self,
        id: &RoutineId,
        terms: RoutineTerms,
        turn_on: bool,
    ) -> Result<(), RpcError> {
        let id = id.clone();
        self.stored(move |store| store.agree(&id, &terms, turn_on))
            .await
    }

    /// Opens a session as a run's opens, and drops it: a missing sign-in,
    /// setting or MCP server shows to the person who turns the routine on,
    /// not later to nobody.
    async fn check_opens(&self, routine: &StoredRoutine) -> Result<(), RpcError> {
        let environment = self
            .environment(&routine.definition.trust)
            .await
            .map_err(|text| RpcError::new(ErrorCode::SessionOpenFailed, text))?;
        let mut in_folder = routine.clone();
        // The folder decides all a worktree of it would.
        in_folder.definition.worktree = false;
        let run = rho_protocol::RoutineRunId::new("check");
        let tag = RoutineTag::new(routine.id.clone(), run);
        let opened = self.open(&in_folder, tag, environment).await?;
        let needed = &routine.definition.mcp_servers;
        let problem = self.not_ready_in(&opened.session, needed).await;
        self.sessions.drop_unprompted(&opened).await;
        match problem? {
            Some(problem) => Err(RpcError::new(ErrorCode::RoutineInvalid, problem.text)),
            None => Ok(()),
        }
    }

    /// Answers a change of routine `id`, and tells the clients that follow.
    async fn changed(&self, id: RoutineId) -> Result<RoutineChangeResponse, RpcError> {
        self.publish().await;
        // What waited for it may start now.
        self.poked.notify_one();
        let summary = self.stored(move |store| store.summary(&id)).await?;
        Ok(RoutineChangeResponse::new(summary))
    }
}
