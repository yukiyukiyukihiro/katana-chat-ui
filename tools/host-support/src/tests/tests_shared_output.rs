use super::*;

pub(super) fn add_status_matrix(
    state: &mut ChatHostState,
    source_message_id: u64,
) -> Result<(), ChatHostError> {
    for status in [
        OutputStatus::Ready,
        OutputStatus::PendingHost,
        OutputStatus::Applied,
        OutputStatus::Reverted,
        OutputStatus::Rejected,
        OutputStatus::Failed("failed".to_string()),
    ] {
        let file_id = state
            .session_mut()
            .add_output(source_message_id, file_output())?;
        state
            .session_mut()
            .set_output_status(file_id, status.clone())?;
        let diff_id = state
            .session_mut()
            .add_output(source_message_id, diff_output())?;
        state.session_mut().set_output_status(diff_id, status)?;
    }
    Ok(())
}

pub(super) fn add_unimplemented_outputs(
    state: &mut ChatHostState,
    source_message_id: u64,
) -> Result<(), ChatHostError> {
    for kind in [
        ChatOutputKind::Text(TextOutput::new("text")),
        ChatOutputKind::Code(CodeOutput::new(None, "code")),
        ChatOutputKind::ToolResult(ToolResultOutput::new("tool", "result")),
        ChatOutputKind::PermissionRequest(PermissionRequestOutput::new("allow", "reason")),
    ] {
        state.session_mut().add_output(source_message_id, kind)?;
    }
    Ok(())
}

pub(super) fn assert_projection_actions(
    surface: &katana_chat_ui::ChatUiSurface,
    original: &katana_chat_ui::ChatUiSurface,
) -> Result<(), Box<dyn std::error::Error>> {
    for (outputs, source) in output_projections(surface)?
        .into_iter()
        .zip(output_projections(original)?)
    {
        let expected = source.iter().map(expected_actions).collect::<Vec<_>>();
        assert_action_projection(outputs, &expected);
    }
    Ok(())
}

pub(super) fn output_projections(
    surface: &katana_chat_ui::ChatUiSurface,
) -> Result<[&[katana_chat_ui::ChatUiOutputSurface]; 3], Box<dyn std::error::Error>> {
    let message = surface.messages.last().ok_or("message surface missing")?;
    let message_list = surface
        .message_list
        .messages
        .last()
        .ok_or("message list missing")?;
    Ok([
        &message.outputs,
        &message_list.outputs,
        &surface.output_handoff.outputs,
    ])
}

pub(super) fn assert_action_projection(
    outputs: &[katana_chat_ui::ChatUiOutputSurface],
    expected: &[Vec<HostActionKind>],
) {
    let actual = outputs
        .iter()
        .map(|output| {
            output
                .actions
                .iter()
                .map(|action| action.kind)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
}

pub(super) fn assert_projection_payloads(
    surface: &katana_chat_ui::ChatUiSurface,
    original: &katana_chat_ui::ChatUiSurface,
) -> Result<(), Box<dyn std::error::Error>> {
    for (outputs, source) in output_projections(surface)?
        .into_iter()
        .zip(output_projections(original)?)
    {
        assert_payload_projection(outputs, &expected_payloads(source));
    }
    Ok(())
}

pub(super) fn expected_payloads(
    outputs: &[katana_chat_ui::ChatUiOutputSurface],
) -> Vec<(u64, u64, ChatOutputKind, OutputStatus)> {
    outputs
        .iter()
        .map(|output| {
            (
                output.id,
                output.source_message_id,
                output.kind.clone(),
                output.status.clone(),
            )
        })
        .collect()
}

pub(super) fn assert_payload_projection(
    outputs: &[katana_chat_ui::ChatUiOutputSurface],
    expected: &[(u64, u64, ChatOutputKind, OutputStatus)],
) {
    let actual = outputs
        .iter()
        .map(|output| {
            (
                output.id,
                output.source_message_id,
                output.kind.clone(),
                output.status.clone(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
}
