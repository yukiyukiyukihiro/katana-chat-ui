use super::*;

pub(super) fn state(root: &Path) -> Result<ChatHostState, Box<dyn std::error::Error>> {
    let mut session = ChatSession::new();
    session.set_provider_configured("KatanAgent");
    session.set_vendor_ui_state(VendorUiState::for_vendor("katanagent"));
    Ok(ChatHostState::new(
        session,
        ChatHistoryStore::new(root.to_path_buf()),
        ChatOutputExecutor::new(root.to_path_buf()),
    )?)
}

pub(super) fn first_history_session(
    state: &mut ChatHostState,
) -> Result<String, Box<dyn std::error::Error>> {
    state.dispatch(ChatUiAction::ToggleHistory)?;
    Ok(state
        .surface()
        .history_panel
        .sessions
        .first()
        .ok_or("saved history is missing")?
        .session_id
        .clone())
}

pub(super) fn state_with_outputs(
    root: &Path,
) -> Result<(ChatHostState, u64, u64), Box<dyn std::error::Error>> {
    let mut state = state(root)?;
    let assistant_id = state.session_mut().start_assistant_stream("response")?;
    let file_id = state
        .session_mut()
        .add_output(assistant_id, file_output())?;
    let diff_id = state
        .session_mut()
        .add_output(assistant_id, diff_output())?;
    Ok((state, file_id, diff_id))
}

pub(super) fn output_action(output_id: u64, kind: katana_chat_ui::HostActionKind) -> ChatUiAction {
    ChatUiAction::Output { output_id, kind }
}

pub(super) fn file_output() -> ChatOutputKind {
    ChatOutputKind::FileCandidate(FileCandidateOutput::new(
        "tmp/generated.md",
        "text/markdown",
        "# generated",
    ))
}

pub(super) fn diff_output() -> ChatOutputKind {
    ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
        "tmp/edited.md",
        "before",
        "after",
        "diff",
        "edit",
    ))
}

pub(super) fn test_root(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "kcu-host-support-{label}-{}",
        ChatHistoryStore::new_session_id()
    ))
}

pub(super) fn cleanup(path: PathBuf) -> Result<(), std::io::Error> {
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}
