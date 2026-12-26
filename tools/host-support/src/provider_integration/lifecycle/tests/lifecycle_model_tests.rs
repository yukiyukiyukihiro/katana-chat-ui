use super::*;

#[test]
fn ready_keeps_the_restored_model_instead_of_using_provider_default()
-> Result<(), Box<dyn std::error::Error>> {
    let mut host = host()?;
    host.session_mut().set_vendor_ui_state(
        VendorUiState::for_vendor("codex-cli").with_models(vec!["saved".into()], "saved"),
    );

    host.provider_ready("codex-cli", &[model()], true);

    assert_eq!(
        host.session().vendor_ui_state().selected_model.as_deref(),
        Some("saved")
    );
    Ok(())
}

#[test]
fn ordinary_ready_uses_provider_selected_model() -> Result<(), Box<dyn std::error::Error>> {
    let mut host = host()?;
    host.session_mut().set_vendor_ui_state(
        VendorUiState::for_vendor("codex-cli").with_models(vec!["saved".into()], "saved"),
    );

    host.provider_ready("codex-cli", &[model()], false);

    assert_eq!(
        host.session().vendor_ui_state().selected_model.as_deref(),
        Some("model-a")
    );
    Ok(())
}

#[test]
fn agent_confirmed_model_is_persisted_and_restored() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(ChatHistoryStore::new_session_id());
    let mut session = ChatSession::new();
    session.set_provider_configured("codex-cli");
    session.set_vendor_ui_state(VendorUiState::for_vendor("codex-cli"));
    let mut host = ChatHostState::new(
        session,
        ChatHistoryStore::new(root.clone()),
        ChatOutputExecutor::new(root.clone()),
    )?;

    host.provider_ready("codex-cli", &[model()], false);
    host.persist()?;

    let restored = ChatHostState::new(
        ChatSession::new(),
        ChatHistoryStore::new(root.clone()),
        ChatOutputExecutor::new(root),
    )?;

    assert_eq!(
        restored
            .session()
            .vendor_ui_state()
            .selected_model
            .as_deref(),
        Some("model-a")
    );
    Ok(())
}
