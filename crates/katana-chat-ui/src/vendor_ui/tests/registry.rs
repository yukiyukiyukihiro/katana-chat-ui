use super::{VendorControlProvider, VendorFactRegistry, VendorUiState};

#[test]
fn registry_exposes_controls_through_interface() {
    let registry = VendorFactRegistry::builtin();
    let state = VendorUiState::for_vendor("claude-code")
        .with_available_vendors(vec![
            "claude-code".to_string(),
            "codex-cli".to_string(),
            "github-copilot".to_string(),
            "opencode".to_string(),
        ])
        .with_models(vec!["claude-sonnet-4-6".to_string()], "claude-sonnet-4-6")
        .with_thinking(vec!["default".to_string(), "high".to_string()], "default")
        .with_permission_modes(vec!["default".to_string(), "auto".to_string()], "default");

    let controls = registry.vendor_controls(&state);

    assert_eq!(controls.active_vendor_id, "claude-code");
    assert!(
        controls
            .vendor_options
            .iter()
            .any(|it| it.id == "claude-code")
    );
    assert!(controls.model.is_some());
    assert!(controls.thinking.is_some());
    assert!(controls.permission.is_some());
    assert!(controls.endpoint.is_none());
}

#[test]
fn default_state_does_not_select_direct_local_llm() {
    let state = VendorUiState::default();

    assert!(state.active_vendor_id.is_empty());
    assert!(state.available_vendor_ids.is_empty());
    assert!(state.endpoint.is_none());
}

#[test]
fn registry_does_not_fabricate_unknown_vendor_options() {
    let registry = VendorFactRegistry::builtin();
    let state = VendorUiState::for_vendor("codex-cli")
        .with_available_vendors(vec!["codex-cli".to_string(), "unknown-agent".to_string()]);

    let controls = registry.vendor_controls(&state);

    assert!(
        controls
            .vendor_options
            .iter()
            .any(|it| it.id == "codex-cli")
    );
    assert!(
        !controls
            .vendor_options
            .iter()
            .any(|it| it.id == "unknown-agent")
    );
}

#[test]
fn unselected_vendor_keeps_ready_agent_options_without_provider_controls() {
    let registry = VendorFactRegistry::builtin();
    let mut state = VendorUiState::without_vendor();
    state.available_vendor_ids = vec!["claude-code".to_string(), "codex-cli".to_string()];

    let controls = registry.vendor_controls(&state);

    assert_eq!(controls.active_vendor_id, "");
    assert_eq!(controls.active_vendor_label, "未選択");
    assert_eq!(
        controls
            .vendor_options
            .iter()
            .map(|it| &it.id)
            .collect::<Vec<_>>(),
        vec!["claude-code", "codex-cli"]
    );
    assert!(controls.endpoint.is_none());
    assert!(controls.model.is_none());
    assert!(controls.mode.is_none());
    assert!(controls.thinking.is_none());
    assert!(controls.permission.is_none());
}

#[test]
fn unknown_active_vendor_excludes_unknown_local_and_nonready_options() {
    let registry = VendorFactRegistry::builtin();
    let mut state = VendorUiState::without_vendor();
    state.active_vendor_id = "stale-provider".to_string();
    state.available_vendor_ids = vec![
        "codex-cli".to_string(),
        "unknown-agent".to_string(),
        "ollama".to_string(),
    ];

    let controls = registry.vendor_controls(&state);

    assert_eq!(controls.active_vendor_label, "stale-provider");
    assert_eq!(
        controls
            .vendor_options
            .iter()
            .map(|it| &it.id)
            .collect::<Vec<_>>(),
        vec!["codex-cli"]
    );
    assert!(
        !controls
            .vendor_options
            .iter()
            .any(|it| it.id == "github-copilot")
    );
}
