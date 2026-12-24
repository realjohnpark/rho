//! Decoding and running `rho/routine/*` calls: the [`RoutineService`] that
//! answers them, which [`crate::HostService::routines`] hands out. Neither
//! an agent's connection reaches one that changes a routine, nor a linked
//! machine's any (`Declared::permit`).

use std::{future::Future, sync::Arc};

use serde_json::Value;

use crate::methods::*;
use crate::{
    forward::{Forwarders, RoutineWatch},
    server_calls::{answer, Answer},
    server_codec::{decode_params, encode_result, unsupported},
    server_outbox::Responder,
    ErrorCode, RpcError,
};

/// Lists, shows, writes and runs the routines of the daemon's machine. Each
/// method answers [`ErrorCode::MethodNotFound`] unless overridden; a daemon
/// that serves them names [`DaemonFeature::Routines`].
pub trait RoutineService: Send + Sync {
    /// Answers `rho/routine/list`: every routine, published whole again each
    /// time one changes. The connection answers with the current list, and
    /// sends each later one when the call follows it.
    fn watch(&self) -> impl Future<Output = Result<RoutineWatch, RpcError>> + Send {
        unsupported(ROUTINE_LIST)
    }

    /// Answers `rho/routine/get`.
    fn get(
        &self,
        params: RoutineGetParams,
    ) -> impl Future<Output = Result<RoutineGetResponse, RpcError>> + Send {
        let _ = params;
        unsupported(ROUTINE_GET)
    }

    /// Handles `rho/routine/save`. An implementor writes both files or
    /// neither, and has what a routine was agreed to follow the change only
    /// when its terms were agreed to right before it.
    fn save(
        &self,
        params: RoutineSaveParams,
    ) -> impl Future<Output = Result<RoutineChangeResponse, RpcError>> + Send {
        let _ = params;
        unsupported(ROUTINE_SAVE)
    }

    /// Handles `rho/routine/turn_on`. An implementor turns on only terms
    /// that are, as it checks them, those the call agrees to.
    fn turn_on(
        &self,
        params: RoutineTurnOnParams,
    ) -> impl Future<Output = Result<RoutineChangeResponse, RpcError>> + Send {
        let _ = params;
        unsupported(ROUTINE_TURN_ON)
    }

    /// Handles `rho/routine/pause`.
    fn pause(
        &self,
        params: RoutinePauseParams,
    ) -> impl Future<Output = Result<RoutineChangeResponse, RpcError>> + Send {
        let _ = params;
        unsupported(ROUTINE_PAUSE)
    }

    /// Handles `rho/routine/run`, under the terms [`Self::turn_on`] is.
    fn run(
        &self,
        params: RoutineRunParams,
    ) -> impl Future<Output = Result<RoutineRunResponse, RpcError>> + Send {
        let _ = params;
        unsupported(ROUTINE_RUN)
    }

    /// Handles `rho/routine/remove`.
    fn remove(
        &self,
        params: RoutineRemoveParams,
    ) -> impl Future<Output = Result<RoutineRemoveResponse, RpcError>> + Send {
        let _ = params;
        unsupported(ROUTINE_REMOVE)
    }
}

/// A `rho/routine/*` request, other than the list, whose params decoded.
pub(crate) enum RoutineCall {
    Get(RoutineGetParams),
    Save(RoutineSaveParams),
    TurnOn(RoutineTurnOnParams),
    Pause(RoutinePauseParams),
    Run(RoutineRunParams),
    Remove(RoutineRemoveParams),
}

impl RoutineCall {
    /// What the methods' names start with.
    pub(crate) const PREFIX: &str = "rho/routine/";

    /// Decodes a request for a method named under [`Self::PREFIX`], or
    /// refuses one the protocol does not define.
    pub(crate) fn decode(method: &str, params: Option<Value>) -> Result<Self, RpcError> {
        match method {
            ROUTINE_GET => decode_params::<RoutineGet>(params).map(Self::Get),
            ROUTINE_SAVE => decode_params::<RoutineSave>(params).map(Self::Save),
            ROUTINE_TURN_ON => decode_params::<RoutineTurnOn>(params).map(Self::TurnOn),
            ROUTINE_PAUSE => decode_params::<RoutinePause>(params).map(Self::Pause),
            ROUTINE_RUN => decode_params::<RoutineRunNow>(params).map(Self::Run),
            ROUTINE_REMOVE => decode_params::<RoutineRemove>(params).map(Self::Remove),
            method => Err(RpcError::new(
                ErrorCode::MethodNotFound,
                format!("unknown method {method}"),
            )),
        }
    }

    /// The [`Answer`] to the call.
    pub(crate) fn run<Svc: RoutineService>(self, service: &Svc) -> Answer<'_> {
        match self {
            Self::Get(params) => answer::<RoutineGet, _>(|| service.get(params)),
            Self::Save(params) => answer::<RoutineSave, _>(|| service.save(params)),
            Self::TurnOn(params) => answer::<RoutineTurnOn, _>(|| service.turn_on(params)),
            Self::Pause(params) => answer::<RoutinePause, _>(|| service.pause(params)),
            Self::Run(params) => answer::<RoutineRunNow, _>(|| service.run(params)),
            Self::Remove(params) => answer::<RoutineRemove, _>(|| service.remove(params)),
        }
    }
}

/// Answers a `rho/routine/list` through `responder`, then, if it follows the
/// list, forwards its changes through `forwarders`.
pub(crate) async fn list<Svc: RoutineService>(
    service: &Svc,
    params: RoutineListParams,
    responder: Responder,
    forwarders: &Arc<Forwarders>,
) {
    let watch = match service.watch().await {
        Ok(watch) => watch,
        Err(error) => return responder.send(Err(error)),
    };
    if !params.follow {
        return responder.send(encode_result::<RoutineList>(&watch.current()));
    }
    let outbox = responder.outbox.clone();
    forwarders.watch_routines(watch, outbox, move |list| {
        responder.send(encode_result::<RoutineList>(list));
    });
}
