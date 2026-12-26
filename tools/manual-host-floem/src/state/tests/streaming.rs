use super::*;

#[test]
fn provider_events_finish_streaming_state() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let job = start_required_job(&mut state, "送信確認")?;
    let before_messages = state.surface().message_list.messages;

    apply_chunk(&mut state, &job, "応答しました");
    state.apply_provider_event(ManualProviderEvent::Finished {
        assistant_message_id: job.assistant_message_id,
        vendor_id: job.vendor_id,
    });

    let surface = state.surface();
    assert_eq!(surface.message_list.messages.len(), before_messages.len());
    assert_eq!(last_message_outputs_empty(&surface), Some(true));
    assert!(!surface.composer.stop_enabled);
    assert_eq!(last_message_body(&surface), Some("応答しました"));
    assert_eq!(last_message_thinking_completed(&surface), None);
    Ok(())
}

#[test]
fn thinking_false_does_not_create_thinking_surface() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;

    state.start_submit("考慮ログなし".to_string());

    assert!(
        state
            .surface()
            .message_list
            .messages
            .last()
            .and_then(|it| it.thinking.as_ref())
            .is_none()
    );
    Ok(())
}

#[test]
fn provider_event_marks_error_state() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let job = start_required_job(&mut state, "送信確認")?;

    state.apply_provider_event(ManualProviderEvent::Failed {
        assistant_message_id: job.assistant_message_id,
        vendor_id: job.vendor_id,
        error: "connection failed".to_string(),
    });

    let surface = state.surface();
    assert!(!surface.composer.stop_enabled);
    assert_eq!(
        surface.message_list.messages.last().map(|it| &it.status),
        Some(&katana_chat_ui::MessageStatus::Error(
            "応答失敗: connection failed".to_string()
        ))
    );
    assert_eq!(state.last_event, "katanagent 応答失敗: connection failed");
    Ok(())
}

#[test]
fn refresh_provider_registry_keeps_standard_send_icon() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let before = state.surface().composer.send.icon.svg;

    state.refresh_with_providers_for_test(ManualProviderRegistry::for_test_agent());

    assert_eq!(state.surface().composer.send.icon.svg, before);
    assert!(!state.surface().composer.send.icon.svg.contains("send-alt"));
    Ok(())
}

#[test]
fn stopped_provider_result_is_not_applied_to_next_message() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let stopped_job = start_required_job(&mut state, "古い送信")?;
    state.stop();
    let active_job = start_required_job(&mut state, "新しい送信")?;

    apply_chunk(&mut state, &stopped_job, "古い応答");

    let surface = state.surface();
    assert!(surface.composer.stop_enabled);
    assert_eq!(
        surface.message_list.messages.last().map(|it| it.id),
        Some(active_job.assistant_message_id)
    );
    assert_eq!(last_message_body(&surface), Some(""));
    assert_eq!(last_message_has_provider_dump(&surface), None);
    Ok(())
}
