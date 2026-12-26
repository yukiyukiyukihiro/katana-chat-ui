use super::*;

#[test]
fn history_store_restores_latest_completed_session() -> Result<(), String> {
    let root = super::test_history_root();
    let history = ManualHistoryStore::new(root.clone());
    let providers = ManualProviderRegistry::for_test_katanagent_agent();
    let mut state = ManualFloemState::new_for_test_with_history(providers.clone(), history.clone())
        .map_err(|it| it.to_string())?;
    let job = start_required_job(&mut state, "履歴保存").map_err(|it| it.to_string())?;

    apply_chunk(&mut state, &job, "復元応答");
    state.apply_provider_event(ManualProviderEvent::Finished {
        assistant_message_id: job.assistant_message_id,
        vendor_id: job.vendor_id,
    });
    let restored = ManualFloemState::new_for_test_with_history(providers, history)
        .map_err(|it| it.to_string())?;
    let surface = restored.surface();

    assert_eq!(surface.message_list.messages.len(), 2);
    assert_eq!(last_message_body(&surface), Some("復元応答"));
    assert!(!surface.composer.stop_enabled);
    assert_eq!(surface.vendor_bar.active_vendor_id, "katanagent");
    assert_eq!(restored.last_event, "前回の会話を復元しました");
    fs::remove_dir_all(root).map_err(|it| it.to_string())?;
    Ok(())
}

#[test]
fn history_ui_opens_saved_sessions_and_restores_selected_session() -> Result<(), String> {
    let root = super::test_history_root();
    let history = ManualHistoryStore::new(root.clone());
    let providers = ManualProviderRegistry::for_test_katanagent_agent();
    let snapshot = snapshot_with_response(&providers, "履歴対象", "履歴から復元した応答")?;
    history.save("katanagent", "session-history", snapshot)?;
    let mut state = ManualFloemState::new_for_test_with_history(providers, history)
        .map_err(|it| it.to_string())?;
    state.start_new_chat();

    state.open_history();
    let visible_surface = state.surface();
    assert!(visible_surface.history_panel.visible);
    assert!(
        visible_surface
            .history_panel
            .sessions
            .iter()
            .any(|session| session.session_id == "session-history")
    );

    state.restore_history_session("session-history".to_string());
    let restored_surface = state.surface();

    assert!(!restored_surface.history_panel.visible);
    assert_eq!(
        last_message_body(&restored_surface),
        Some("履歴から復元した応答")
    );
    assert!(!restored_surface.composer.stop_enabled);
    assert_eq!(state.last_event, "履歴から会話を復元しました");
    fs::remove_dir_all(root).map_err(|it| it.to_string())?;
    Ok(())
}
