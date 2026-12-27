//! Explicit ACP v2 Preview stdio connection. Stable v1 is unchanged.
//!
//! Drive the command sender and the event receiver concurrently. A prompt reply
//! is an insertion receipt, even when a state update arrives before that reply.
//! Only the foreground state identifies idle work. Other updates are delivered
//! as SDK-decoded ACP v2 JSON, including message IDs.
use super::{AcpPermissionDecision, AcpStdioTransportConfig, connection::validate_config};
use crate::AcpError;
use agent_client_protocol::{
    AcpAgent, AcpAgentConfig, Agent, Client, Error,
    v2::{ConnectionTo, Responder, schema as wire},
};
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use tokio::sync::{mpsc, oneshot};

mod session;

#[cfg(test)]
mod tests;

#[derive(Debug)]
pub enum Command {
    /// Successful insertion returns the message ID. Never implies end of turn.
    Prompt {
        text: String,
        receipt: oneshot::Sender<Result<String, AcpError>>,
    },
    Cancel,
    Close,
}

#[derive(Debug)]
pub enum Event {
    /// Initial configuration and commands. Earlier updates remain in effect.
    Opened {
        session_id: String,
        setup: Value,
    },
    Update {
        session_id: String,
        update: Value,
    },
    /// Drop the prompt when `decision.closed()` resolves. An unoffered ID,
    /// a dropped decision or a withdrawn request gives a cancelled outcome.
    Permission {
        request: Value,
        decision: oneshot::Sender<AcpPermissionDecision>,
    },
}

async fn permission(
    request: wire::RequestPermissionRequest,
    responder: Responder<wire::RequestPermissionResponse>,
    events: &mpsc::Sender<Event>,
    active: Option<&wire::SessionId>,
) -> Result<(), Error> {
    if active != Some(&request.session_id) {
        return responder.respond(wire::RequestPermissionResponse::new(
            wire::RequestPermissionOutcome::Cancelled(wire::CancelledPermissionOutcome::new()),
        ));
    }
    let (decision, response) = oneshot::channel();
    let event = Event::Permission {
        request: serde_json::to_value(&request).map_err(Error::into_internal_error)?,
        decision,
    };
    let cancellation = responder.cancellation();
    let choice = cancellation
        .run_until_cancelled(async move {
            let _ = events.send(event).await;
            Ok(response.await.ok())
        })
        .await;
    let outcome = match choice {
        Ok(Some(AcpPermissionDecision::Selected { option_id })) if !cancellation.is_cancelled() => {
            offered_option(request, &option_id)
        }
        _ => wire::RequestPermissionOutcome::Cancelled(wire::CancelledPermissionOutcome::new()),
    };
    responder.respond(wire::RequestPermissionResponse::new(outcome))
}

fn offered_option(
    request: wire::RequestPermissionRequest,
    option_id: &str,
) -> wire::RequestPermissionOutcome {
    let selected = request
        .options
        .into_iter()
        .find(|opt| opt.option_id.to_string() == option_id);
    match selected {
        Some(option) => wire::RequestPermissionOutcome::Selected(
            wire::SelectedPermissionOutcome::new(option.option_id),
        ),
        None => wire::RequestPermissionOutcome::Cancelled(wire::CancelledPermissionOutcome::new()),
    }
}

async fn notify(
    events: &mpsc::Sender<Event>,
    notice: wire::UpdateSessionNotification,
) -> Result<(), Error> {
    let event = Event::Update {
        session_id: notice.session_id.to_string(),
        update: serde_json::to_value(notice.update).map_err(Error::into_internal_error)?,
    };
    events.send(event).await.map_err(Error::into_internal_error)
}

fn agent(config: AcpStdioTransportConfig) -> (AcpAgent, std::path::PathBuf) {
    let command = AcpAgentConfig::new(config.command)
        .args(config.args)
        .envs(config.env);
    (AcpAgent::new(command), config.cwd)
}

/// One ACP v2 connection. Consumed by `run` so a peer cannot be replayed.
pub struct StdioTransport {
    config: AcpStdioTransportConfig,
}

impl StdioTransport {
    pub fn new(config: AcpStdioTransportConfig) -> Result<Self, AcpError> {
        validate_config(&config)?;
        Ok(Self { config })
    }

    /// Starts one text session. A peer selecting v1 must be opened separately with
    /// `AcpStdioTransport::spawn`. There is no implicit reconnect or prompt replay.
    pub async fn run(
        self,
        commands: mpsc::Receiver<Command>,
        events: mpsc::Sender<Event>,
    ) -> Result<(), AcpError> {
        let updates = events.clone();
        let approvals = events.clone();
        let active = Arc::new(OnceLock::new());
        let permission_session = active.clone();
        let (agent, cwd) = agent(self.config);
        Client
            .v2()
            .on_receive_notification(
                async move |notice, _: ConnectionTo<Agent>| notify(&updates, notice).await,
                agent_client_protocol::on_receive_notification!(),
            )
            .on_receive_request(
                async move |request, responder, cx: ConnectionTo<Agent>| {
                    /* WHY: 受信処理を保留すると、同じ接続の要求取り消しを受け取れない。 */
                    let events = approvals.clone();
                    let session = permission_session.get().cloned();
                    cx.spawn(async move {
                        permission(request, responder, &events, session.as_ref()).await
                    })
                },
                agent_client_protocol::on_receive_request!(),
            )
            .connect_with(agent, async move |cx: ConnectionTo<Agent>| {
                session::drive(cx, cwd, commands, events, &active).await
            })
            .await
            .map_err(|error| AcpError::Transport(error.to_string()))
    }
}
