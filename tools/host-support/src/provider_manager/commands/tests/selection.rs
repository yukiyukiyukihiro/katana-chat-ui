use super::*;

#[test]
fn active_stream_or_permission_blocks_provider_switch() {
    assert!(selection_is_blocked(
        Some("codex-cli"),
        "claude-code",
        true,
        false
    ));
    assert!(selection_is_blocked(
        Some("codex-cli"),
        "claude-code",
        false,
        true
    ));
    assert!(!selection_is_blocked(
        Some("codex-cli"),
        "codex-cli",
        true,
        true
    ));
}

#[test]
fn switching_acp_provider_preserves_unreceived_history_context()
-> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let _guard = runtime.enter();
    let root = tempfile::tempdir()?;
    let mut host = history_host(root.path())?;
    let mut manager = acp_slots(root.path())?;
    manager.bind_session_identity(&mut host)?;
    assert!(pending_context(&manager, "codex-cli")?.contains("previous answer"));

    complete_active_history_for_test(&mut manager, &host)?;
    manager.select(&mut host, "claude-code")?;

    let context = pending_context(&manager, "claude-code")?;
    assert!(context.contains("previous answer"));
    assert!(context.contains("previous attachment text"));
    assert!(context.contains("previous saved file"));
    Ok(())
}

#[test]
fn same_acp_provider_selection_does_not_duplicate_history_context()
-> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let _guard = runtime.enter();
    let root = tempfile::tempdir()?;
    let mut host = history_host(root.path())?;
    let mut manager = acp_slots(root.path())?;
    manager.bind_session_identity(&mut host)?;
    complete_active_history_for_test(&mut manager, &host)?;
    manager.select(&mut host, "codex-cli")?;

    assert!(pending_context(&manager, "codex-cli").is_err());
    Ok(())
}

#[test]
fn switching_back_sends_only_new_history_messages() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let _guard = runtime.enter();
    let root = tempfile::tempdir()?;
    let mut host = history_host(root.path())?;
    let mut manager = acp_slots(root.path())?;
    manager.bind_session_identity(&mut host)?;
    complete_active_history_for_test(&mut manager, &host)?;
    manager.select(&mut host, "claude-code")?;
    host.session_mut()
        .draft_mut()
        .add_attachment(katana_chat_ui::Attachment::text(
            "new notes",
            "new attachment text",
        ));
    append_turn(&mut host, "new question", "new answer")?;
    complete_active_history_for_test(&mut manager, &host)?;
    manager.select(&mut host, "codex-cli")?;

    let context = pending_context(&manager, "codex-cli")?;
    assert!(context.contains("new answer"));
    assert!(context.contains("new attachment text"));
    assert!(!context.contains("previous answer"));
    assert!(!context.contains("previous attachment text"));
    assert!(!context.contains("previous saved file"));
    Ok(())
}
