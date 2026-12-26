use super::*;

#[test]
fn katanagent_agent_provider_keeps_ollama_as_runtime_model_label()
-> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test_with_providers(
        ManualProviderRegistry::for_test_katanagent_agent(),
    )?;

    let job = start_required_job(&mut state, "README の下書きを作って")?;

    let surface = state.surface();
    assert_eq!(surface.vendor_bar.active_vendor_id, "katanagent");
    assert_eq!(surface.vendor_bar.active_vendor_label, "KatanAgent");
    assert_eq!(job.vendor_id, "katanagent");
    assert_eq!(job.model.as_deref(), Some("ollama:gemma4:e4b"));
    assert_eq!(job.permission.as_deref(), Some("default"));
    assert!(
        surface
            .vendor_bar
            .controls
            .iter()
            .any(|control| control.key == "permission")
    );
    assert_eq!(state.last_event, "送信しました: katanagent 応答待ち");
    Ok(())
}

#[test]
fn select_vendor_rejects_unavailable_provider() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;

    state.select_vendor("missing-provider".to_string());

    assert_eq!(
        state.session.vendor_ui_state().active_vendor_id,
        "katanagent".to_string()
    );
    assert_eq!(
        state.last_event,
        "利用できない provider です: missing-provider"
    );
    Ok(())
}

#[test]
fn model_dropdown_selection_updates_surface_control() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;

    state.select_control("model".to_string(), "ollama:llama3".to_string());

    let surface = state.surface();
    assert_eq!(control_value(&surface, "model"), Some("ollama:llama3"));
    assert_eq!(
        state.session.vendor_ui_state().selected_model.as_deref(),
        Some("ollama:llama3")
    );
    assert_eq!(state.last_event, "model を ollama:llama3 に変更しました");
    Ok(())
}

#[test]
fn thinking_dropdown_selection_updates_surface_control() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;

    state.select_control("thinking".to_string(), "high".to_string());

    let surface = state.surface();
    assert_eq!(control_value(&surface, "thinking"), Some("high"));
    assert_eq!(
        state.session.vendor_ui_state().selected_thinking.as_deref(),
        Some("high")
    );
    assert_eq!(state.last_event, "thinking を high に変更しました");
    Ok(())
}

#[test]
fn permission_dropdown_selection_updates_surface_control() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;

    state.select_control("permission".to_string(), "ask".to_string());

    let surface = state.surface();
    assert_eq!(control_value(&surface, "permission"), Some("ask"));
    assert_eq!(
        state
            .session
            .vendor_ui_state()
            .selected_permission
            .as_deref(),
        Some("ask")
    );
    assert_eq!(state.last_event, "permission を ask に変更しました");
    Ok(())
}

#[test]
fn unsupported_dropdown_key_does_not_mutate_vendor_state() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let before = state.session.vendor_ui_state().clone();

    state.select_control("unknown".to_string(), "value".to_string());

    assert_eq!(state.session.vendor_ui_state(), &before);
    assert_eq!(state.last_event, "未対応の control です: unknown");
    Ok(())
}

#[test]
fn empty_provider_registry_exposes_no_vendor_selector_options()
-> Result<(), super::ManualFloemError> {
    let state =
        ManualFloemState::new_for_test_with_providers(ManualProviderRegistry::empty_for_test())?;

    let surface = state.surface();
    assert!(surface.vendor_bar.active_vendor_id.is_empty());
    assert_eq!(surface.vendor_bar.active_vendor_label, "未選択");
    assert!(surface.vendor_bar.vendor_options.is_empty());
    assert!(!surface.composer.send_available);
    Ok(())
}

#[test]
fn unavailable_katanagent_ollama_catalog_disables_submit() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test_with_providers(
        ManualProviderRegistry::for_test_katanagent_unavailable(),
    )?;

    let job = state.start_submit("送信できないはず".to_string());

    let surface = state.surface();
    assert!(job.is_none());
    assert!(surface.vendor_bar.active_vendor_id.is_empty());
    assert!(!surface.composer.send_available);
    assert_eq!(state.last_event, "送信失敗: provider is not configured");
    Ok(())
}
