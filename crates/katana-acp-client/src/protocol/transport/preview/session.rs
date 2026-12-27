use super::{AcpError, Agent, Command, ConnectionTo, Error, Event, mpsc, wire};
use agent_client_protocol::{
    schema::ProtocolVersion,
    v2::{ActiveSession, InitializeOutcome},
};
use std::{path::PathBuf, sync::OnceLock};

#[cfg(test)]
mod tests;

async fn initialize(cx: &ConnectionTo<Agent>) -> Result<(), Error> {
    let request = wire::InitializeRequest::new(
        ProtocolVersion::V2,
        wire::Implementation::new("katana-acp-client", env!("CARGO_PKG_VERSION")),
    );
    let version = cx.send_initialize(request).block_task().await?;
    if !matches!(version, InitializeOutcome::Initialized(_)) {
        return Err(Error::internal_error().data("ACP v2 was not negotiated"));
    }
    Ok(())
}

pub(super) async fn drive(
    cx: ConnectionTo<Agent>,
    cwd: PathBuf,
    commands: mpsc::Receiver<Command>,
    events: mpsc::Sender<Event>,
    active: &OnceLock<wire::SessionId>,
) -> Result<(), Error> {
    initialize(&cx).await?;
    let opened = cx.build_session(cwd).start_session().block_task().await?;
    let session = opened.session;
    active.get_or_init(|| session.session_id().clone());
    let event = Event::Opened {
        session_id: session.session_id().to_string(),
        setup: serde_json::to_value(opened.response).map_err(Error::into_internal_error)?,
    };
    events
        .send(event)
        .await
        .map_err(Error::into_internal_error)?;
    dispatch(&session, commands).await?;
    session.close().block_task().await?;
    Ok(())
}

async fn dispatch(
    session: &ActiveSession<Agent>,
    mut commands: mpsc::Receiver<Command>,
) -> Result<(), Error> {
    while let Some(command) = commands.recv().await {
        match command {
            Command::Prompt { text, receipt } => {
                /* WHY: 受付の保留中でも権限要求や取り消しを処理できるようにする。 */
                let pending = session.send_prompt(text);
                session.connection().spawn(async move {
                    let result = pending
                        .block_task()
                        .await
                        .map(|accepted| accepted.message_id.to_string())
                        .map_err(|error| AcpError::Protocol(error.to_string()));
                    let _ = receipt.send(result);
                    Ok(())
                })?;
            }
            Command::Cancel => session.cancel_active_work()?,
            Command::Close => break,
        }
    }
    Ok(())
}
