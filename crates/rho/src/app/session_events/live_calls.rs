//! The updates of the calls a run reports: each call's wire id and state,
//! and what its progress and result show.

use std::path::Path;

use rho_protocol::{
    display::Presentation, Location, SessionEvent as WireEvent, ToolCallId, ToolCallUpdate,
    ToolContent, ToolKind, ToolStatus,
};
use rho_sdk::{tool::ToolMetadata, ToolCompletion};

use super::{AnnouncedCall, CallState, LiveEvents};
use crate::app::{
    interactive_presenter::hosted_activity_card,
    session_events::{
        call_content::finished_status, named_call, status_update, text_content, tools,
        UNNAMED_TOOL_TITLE,
    },
};

/// What a progress or result update shows of a call.
pub(super) struct CallUpdate {
    pub(super) status: ToolStatus,
    pub(super) content: Vec<ToolContent>,
    /// Replace the call's earlier locations when given.
    pub(super) locations: Option<Vec<Location>>,
    /// The call's card as the TUI draws it at this point.
    pub(super) display: Presentation,
}

impl LiveEvents {
    /// A progress or result update for a call, sent as a full card when
    /// clients have not seen the call yet. Progress that arrives after a
    /// call finished is dropped, so it cannot reopen the call.
    pub(super) fn tool_update(
        &mut self,
        call_id: &rho_sdk::ToolCallId,
        next: CallState,
        shown: CallUpdate,
    ) -> Option<WireEvent> {
        let id = call_id.as_str();
        let update = move |call: ToolCallUpdate| ToolCallUpdate {
            status: Some(shown.status),
            content: Some(shown.content),
            locations: shown.locations,
            display: Some(shown.display),
            ..call
        };
        let (wire_id, streamed) = match self.announced.get_mut(id) {
            // Opened by its streamed arguments and never started: this is
            // the first clients hear of the call as proposed.
            Some(call) if call.state == CallState::Pending => {
                call.state = next;
                (call.id.clone(), true)
            }
            Some(call) => {
                if call.state == CallState::Finished && next == CallState::Open {
                    return None;
                }
                call.state = next;
                let mut event = update(status_update(call.id.clone(), /*status*/ None));
                if call.post.is_some() {
                    event.display = None;
                    if next == CallState::Finished {
                        let post = call.post.take();
                        if event.status == Some(ToolStatus::Completed) {
                            event.raw_input = post;
                        }
                    }
                }
                return Some(WireEvent::tool_call(event));
            }
            None => (self.announce(id, next).0, false),
        };
        let proposed = self.proposed.remove(id);
        let post = proposed
            .as_ref()
            .is_some_and(|call| call.name == crate::tools::message_channel::TOOL_NAME);
        let card = match proposed {
            // Titled as replay titles a call whose tool reports nothing.
            Some(call) => named_call(
                wire_id,
                &call.name,
                Some(call.arguments),
                &ToolMetadata::default(),
                &self.workspace,
                &self.mcp_tools,
            ),
            // Its streamed open already named it.
            None if streamed => status_update(wire_id, /*status*/ None),
            None => ToolCallUpdate {
                title: Some(UNNAMED_TOOL_TITLE.to_owned()),
                kind: Some(ToolKind::Other),
                ..status_update(wire_id, /*status*/ None)
            },
        };
        let mut event = update(card);
        if post {
            event.display = None;
            if next == CallState::Open {
                // Progress can open a proposal without a ToolStarted event.
                self.announced.get_mut(id)?.post = event.raw_input.take();
            } else if event.status != Some(ToolStatus::Completed) {
                event.raw_input = None;
            }
        }
        Some(WireEvent::tool_call(event))
    }

    /// Closes as failed the calls streamed arguments opened that never
    /// started, and forgets the step's streamed previews.
    pub(super) fn fail_pending(&mut self) -> Vec<WireEvent> {
        self.previews.clear();
        self.announced
            .values_mut()
            .filter(|call| call.state == CallState::Pending)
            .map(|call| {
                call.state = CallState::Finished;
                WireEvent::tool_call(status_update(call.id.clone(), Some(ToolStatus::Failed)))
            })
            .collect()
    }

    /// Opens a call under provider id `provider`: its wire id, and the
    /// event closing a call still open under that id, which it supersedes,
    /// as replay closes it.
    pub(super) fn announce(
        &mut self,
        provider: &str,
        state: CallState,
    ) -> (ToolCallId, Option<WireEvent>) {
        let id = self.call_ids.open(provider);
        let call = AnnouncedCall {
            id: id.clone(),
            state,
            post: None,
            attached: true,
        };
        let superseded = self
            .announced
            .insert(provider.to_owned(), call)
            .filter(|call| call.state != CallState::Finished)
            .map(|call| WireEvent::tool_call(status_update(call.id, Some(ToolStatus::Failed))));
        (id, superseded)
    }

    /// Hands the presenter the proposal held for `provider`, as the TUI's
    /// presenter sees it, so the call's card shows its arguments.
    pub(super) fn present_proposal(&mut self, provider: &str) {
        if let Some(call) = self.proposed.get(provider) {
            self.presenter.proposed(call.clone());
        }
    }
}

/// A finished call's status, `content` ([`finished_content`](super::finished_content)), the files
/// its output points at, and `display`, its final presentation.
pub(super) fn finished_update(
    result: &ToolCompletion,
    cwd: &Path,
    display: Presentation,
    content: Vec<ToolContent>,
) -> CallUpdate {
    CallUpdate {
        status: finished_status(result),
        content,
        locations: result
            .output()
            .and_then(|output| tools::finished_locations(output, cwd)),
        display,
    }
}

/// Hosted tool `name`'s activity, which the provider ran itself, as a call
/// that opens finished with `detail` and the card the TUI draws for it. Its
/// id is fresh: no provider call or saved row has one like it, and the run
/// never updates it.
pub(super) fn hosted_activity(name: &str, detail: &str) -> WireEvent {
    let kind = match name {
        "web_search" | "x_search" => ToolKind::Search,
        _ => ToolKind::Other,
    };
    let id = ToolCallId::new(format!("hosted-{}", uuid::Uuid::new_v4()));
    let text = detail.trim();
    WireEvent::tool_call(ToolCallUpdate {
        title: Some(name.to_owned()),
        kind: Some(kind),
        status: Some(ToolStatus::Completed),
        content: (!text.is_empty()).then(|| vec![text_content(text)]),
        display: Some(Presentation::Card(hosted_activity_card(name, detail))),
        ..status_update(id, /*status*/ None)
    })
}
