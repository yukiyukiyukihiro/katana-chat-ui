use super::*;

pub(super) fn expected_actions(
    output: &katana_chat_ui::ChatUiOutputSurface,
) -> Vec<HostActionKind> {
    match &output.kind {
        ChatOutputKind::FileCandidate(_) | ChatOutputKind::DiffCandidate(_) => {
            candidate_actions(&output.kind, &output.status)
        }
        _ => Vec::new(),
    }
}

pub(super) fn candidate_actions(
    kind: &ChatOutputKind,
    status: &OutputStatus,
) -> Vec<HostActionKind> {
    match (kind, status) {
        (ChatOutputKind::FileCandidate(_), OutputStatus::Applied)
        | (ChatOutputKind::DiffCandidate(_), OutputStatus::Applied) => {
            vec![HostActionKind::UndoChange]
        }
        (ChatOutputKind::FileCandidate(_), OutputStatus::Reverted)
        | (ChatOutputKind::FileCandidate(_), OutputStatus::Rejected)
        | (ChatOutputKind::FileCandidate(_), OutputStatus::Failed(_))
        | (ChatOutputKind::DiffCandidate(_), OutputStatus::Reverted)
        | (ChatOutputKind::DiffCandidate(_), OutputStatus::Rejected)
        | (ChatOutputKind::DiffCandidate(_), OutputStatus::Failed(_)) => Vec::new(),
        (ChatOutputKind::FileCandidate(_), OutputStatus::Ready)
        | (ChatOutputKind::FileCandidate(_), OutputStatus::PendingHost) => {
            vec![HostActionKind::CreateFile]
        }
        (ChatOutputKind::DiffCandidate(_), OutputStatus::Ready)
        | (ChatOutputKind::DiffCandidate(_), OutputStatus::PendingHost) => {
            vec![HostActionKind::ApplyDiff]
        }
        _ => Vec::new(),
    }
}

pub(super) fn assert_public_preview_intents(snapshot: &katana_chat_ui::ChatSessionSnapshot) {
    for output in &snapshot.outputs {
        if matches!(
            output.kind,
            ChatOutputKind::FileCandidate(_) | ChatOutputKind::DiffCandidate(_)
        ) {
            assert!(
                output
                    .host_actions()
                    .iter()
                    .any(|action| action.kind == HostActionKind::OpenPreview)
            );
        }
    }
}

pub(super) fn dispatch_visible_action(
    state: &mut ChatHostState,
    output_id: u64,
    kind: HostActionKind,
) -> Result<(), ChatHostError> {
    let surface = state.surface();
    assert!(surface.output_handoff.outputs.iter().any(|output| {
        output.id == output_id && output.actions.iter().any(|action| action.kind == kind)
    }));
    state.dispatch(output_action(output_id, kind))?;
    Ok(())
}
