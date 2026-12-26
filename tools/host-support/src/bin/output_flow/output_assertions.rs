use crate::{
    ChatHostState, ChatOutput, ChatOutputKind, ChatUiAction, DEADLINE, Error, HostActionKind,
    Instant, MessageRole, MessageStatus, POLL_INTERVAL, ProviderManager, time,
};

pub(super) async fn submit_and_wait(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
) -> Result<ChatOutput, Box<dyn Error>> {
    let output_count = host.session().snapshot().outputs.len();
    let message_count = host.session().snapshot().messages.len();
    providers.submit(host).await?;
    let deadline = Instant::now() + DEADLINE;
    loop {
        providers.poll(host).await?;
        let snapshot = host.session().snapshot();
        if !host.session().render_model().input.can_cancel
            && let Some(message) = snapshot.messages.get(message_count + 1)
            && message.role == MessageRole::Assistant
        {
            return match &message.status {
                MessageStatus::Complete => snapshot
                    .outputs
                    .get(output_count)
                    .cloned()
                    .ok_or_else(|| "KatanAgent completed without a Markdown candidate".into()),
                MessageStatus::Error(reason) => Err(reason.clone().into()),
                _ => Err("KatanAgent stopped without completing its response".into()),
            };
        }
        if Instant::now() >= deadline {
            return Err("KatanAgent Markdown prompt did not complete".into());
        }
        time::sleep(POLL_INTERVAL).await;
    }
}

pub(super) fn output_id(
    host: &ChatHostState,
    matches_output: impl Fn(&ChatOutputKind) -> bool,
) -> Result<u64, Box<dyn Error>> {
    host.session()
        .snapshot()
        .outputs
        .iter()
        .find(|output| matches_output(&output.kind))
        .map(|output| output.id)
        .ok_or_else(|| "generated Markdown output is missing".into())
}

fn output_action(output_id: u64, kind: HostActionKind) -> ChatUiAction {
    ChatUiAction::Output { output_id, kind }
}

pub(super) fn dispatch_visible_output(
    host: &mut ChatHostState,
    output_id: u64,
    kind: HostActionKind,
) -> Result<(), Box<dyn Error>> {
    assert_supported_surface(host)?;
    let surface = host.surface();
    let visible = surface.output_handoff.outputs.iter().any(|output| {
        output.id == output_id && output.actions.iter().any(|action| action.kind == kind)
    });
    if !visible {
        return Err("Markdown action is unavailable in the standard host surface".into());
    }
    host.dispatch(output_action(output_id, kind))?;
    assert_supported_surface(host)
}

fn assert_supported_surface(host: &ChatHostState) -> Result<(), Box<dyn Error>> {
    let surface = host.surface();
    let supported = surface
        .messages
        .iter()
        .chain(surface.message_list.messages.iter())
        .flat_map(|message| message.outputs.iter())
        .chain(surface.output_handoff.outputs.iter())
        .flat_map(|output| output.actions.iter())
        .all(|action| {
            matches!(
                action.kind,
                HostActionKind::CreateFile | HostActionKind::ApplyDiff | HostActionKind::UndoChange
            )
        });
    if supported {
        Ok(())
    } else {
        Err("Standard host advertised an unsupported output action".into())
    }
}
