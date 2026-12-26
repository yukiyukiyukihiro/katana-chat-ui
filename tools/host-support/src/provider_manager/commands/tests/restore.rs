use super::*;

#[test]
fn failed_explicit_model_selection_keeps_a_blocked_connection_missing()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let mut host = host(root.path(), "katanagent")?;
    let mut manager = ProviderManager::new();
    manager.active_vendor_id = Some("katanagent".into());
    manager.restored_model = Some(RestoredModelSelection::Blocked {
        vendor_id: "katanagent".into(),
        reason: "restored model is unavailable: saved".into(),
    });

    host.session_mut()
        .set_provider_missing("restored model is unavailable: saved");

    let runtime = tokio::runtime::Builder::new_current_thread().build()?;
    assert!(
        runtime
            .block_on(manager.select_model(&mut host, "replacement"))
            .is_err()
    );
    assert!(manager.restored_model_is_pending());
    assert!(!host.session().render_model().provider.is_configured());
    Ok(())
}

#[test]
fn queued_restored_acp_selection_waits_for_agent_confirmation()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut manager, mut host, _root) = acp_restore_selection_fixture()?;
    manager.model_selection_queued(&mut host, "replacement", true, false)?;
    assert_acp_restore_waits(&manager, &host);
    Ok(())
}

fn acp_restore_selection_fixture()
-> Result<(ProviderManager, ChatHostState, tempfile::TempDir), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let mut host = host(root.path(), "codex-cli")?;
    host.session_mut().set_vendor_ui_state(
        VendorUiState::for_vendor("codex-cli")
            .with_models(vec!["saved".into(), "replacement".into()], "saved"),
    );
    host.session_mut().set_provider_missing("restoring model");
    let mut manager = ProviderManager::new();
    manager.active_vendor_id = Some("codex-cli".into());
    manager.restored_model = Some(RestoredModelSelection::Applying {
        vendor_id: "codex-cli".into(),
        model_id: "saved".into(),
        config_id: "model".into(),
    });
    manager.inventory.ready(
        "codex-cli",
        vec![AcpProviderModel {
            config_id: "model".into(),
            id: "replacement".into(),
            name: "Replacement".into(),
            selected: false,
        }],
    );
    Ok((manager, host, root))
}

fn assert_acp_restore_waits(manager: &ProviderManager, host: &ChatHostState) {
    assert!(matches!(
        &manager.restored_model,
        Some(RestoredModelSelection::AwaitingConfirmation {
            model_id,
            config_id,
            ..
        }) if model_id == "replacement" && config_id == "model"
    ));
    assert_eq!(
        host.session().vendor_ui_state().selected_model.as_deref(),
        Some("saved")
    );
    assert!(matches!(
        host.session().render_model().provider,
        ProviderConnectionState::Missing(_)
    ));
}

#[test]
fn katanagent_restored_selection_remains_synchronous() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let mut host = host(root.path(), "katanagent")?;
    host.session_mut().set_provider_missing("restoring model");
    let mut manager = ProviderManager::new();
    manager.active_vendor_id = Some("katanagent".into());
    manager.restored_model = Some(RestoredModelSelection::Applying {
        vendor_id: "katanagent".into(),
        model_id: "saved".into(),
        config_id: "model".into(),
    });

    manager.model_selection_queued(&mut host, "replacement", true, true)?;

    assert_eq!(manager.restored_model, None);
    assert_eq!(
        host.session().render_model().provider,
        ProviderConnectionState::Configured("katanagent".into())
    );
    Ok(())
}
