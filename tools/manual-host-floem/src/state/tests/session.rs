use super::*;

#[test]
fn initial_state_does_not_seed_manual_host_messages() -> Result<(), super::ManualFloemError> {
    let state = ManualFloemState::new_for_test()?;

    let surface = state.surface();
    assert!(surface.message_list.messages.is_empty());
    assert!(surface.output_handoff.outputs.is_empty());
    Ok(())
}

#[test]
fn attach_sample_preserves_messages_and_draft_text() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let before_messages = state.surface().message_list.messages;
    state.session.draft_mut().set_text("こんにちは");

    state.attach_sample();

    let surface = state.surface();
    assert_eq!(surface.message_list.messages, before_messages);
    assert_eq!(surface.composer.text, "こんにちは");
    assert_eq!(surface.composer.attachments.len(), 1);
    Ok(())
}

#[test]
fn submit_adds_user_turn_and_streaming_stop_state() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let before_count = state.surface().message_list.messages.len();

    let job = state.start_submit("送信確認".to_string());

    let surface = state.surface();
    assert_eq!(surface.message_list.messages.len(), before_count + 2);
    assert!(surface.composer.stop_enabled);
    assert!(job.is_some());
    assert_eq!(state.last_event, "送信しました: katanagent 応答待ち");
    Ok(())
}

#[test]
fn new_chat_clears_session_without_losing_provider() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    state.start_submit("古い会話".to_string());

    state.start_new_chat();

    let surface = state.surface();
    assert!(surface.message_list.messages.is_empty());
    assert_eq!(surface.vendor_bar.active_vendor_id, "katanagent");
    assert_eq!(state.last_event, "新しい会話を開始しました");
    Ok(())
}

#[test]
fn active_provider_result_after_stopped_result_is_applied() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let stopped_job = start_required_job(&mut state, "古い送信")?;
    state.stop();
    let active_job = start_required_job(&mut state, "新しい送信")?;

    apply_chunk(&mut state, &stopped_job, "古い応答");
    apply_chunk(&mut state, &active_job, "新しい応答");
    state.apply_provider_event(ManualProviderEvent::Finished {
        assistant_message_id: active_job.assistant_message_id,
        vendor_id: active_job.vendor_id,
    });

    let surface = state.surface();
    assert!(!surface.composer.stop_enabled);
    assert_eq!(last_message_body(&surface), Some("新しい応答"));
    Ok(())
}
