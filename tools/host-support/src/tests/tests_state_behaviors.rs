use super::*;

#[test]
fn provider_poll_keeps_unavailable_provider_unconfigured() -> Result<(), Box<dyn std::error::Error>>
{
    let root = test_root("poll");
    let mut state = state(&root)?;
    state.apply_provider_poll(ChatProviderPoll {
        state: VendorUiState::for_vendor("codex-cli"),
        unavailable_reason: Some("not installed".to_string()),
    });

    assert!(!state.session().render_model().input.can_submit);
    cleanup(root)?;
    Ok(())
}

#[test]
fn busy_submit_preserves_host_snapshot_and_draft() -> Result<(), Box<dyn std::error::Error>> {
    let root = test_root("busy-submit");
    let mut state = state(&root)?;
    state.session_mut().start_assistant_stream("partial")?;
    state.session_mut().draft_mut().set_text("keep this draft");
    let before = state.session().snapshot();
    let error = match state.dispatch(ChatUiAction::Submit) {
        Err(error) => error,
        Ok(effect) => return Err(format!("busy submit unexpectedly succeeded: {effect:?}").into()),
    };
    assert!(
        matches!(error, ChatHostError::Provider(message) if message.contains("active provider"))
    );
    assert_eq!(state.session().snapshot(), before);
    cleanup(root)?;
    Ok(())
}

#[test]
fn corrupt_history_does_not_block_host_restore_or_valid_selection()
-> Result<(), Box<dyn std::error::Error>> {
    let root = test_root("corrupt-sibling");
    let store = ChatHistoryStore::new(root.clone());
    store.save("katanagent", "session-valid", ChatSession::new().snapshot())?;
    fs::write(
        root.join("tmp/harness-katanagent/sessions/bad.json"),
        "not json",
    )?;

    let mut state = state(&root)?;
    assert_eq!(state.session_id, "session-valid");
    assert!(state.take_history_diagnostics().is_some());
    state.dispatch(ChatUiAction::ToggleHistory)?;
    assert!(state.take_history_diagnostics().is_none());
    let session_id = state
        .surface()
        .history_panel
        .sessions
        .first()
        .ok_or("valid history is missing")?
        .session_id
        .clone();
    state.dispatch(ChatUiAction::SelectHistory { session_id })?;
    cleanup(root)?;
    Ok(())
}
