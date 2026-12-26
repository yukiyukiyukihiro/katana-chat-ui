use super::*;

#[test]
fn fixed_test_registry_excludes_ollama_and_unavailable_providers() {
    let registry = ManualProviderRegistry::for_test_agent();

    assert!(registry.available_vendor_ids().is_empty());
    assert!(!registry.contains("ollama"));
}

#[test]
fn katanagent_agent_can_use_ollama_runtime_without_ollama_provider() {
    let registry = ManualProviderRegistry::for_test_katanagent_agent();
    let state = registry.first_vendor_state();

    assert!(state.is_some());
    if let Some(state) = state {
        assert_eq!(state.active_vendor_id, "katanagent");
        assert_eq!(state.selected_model.as_deref(), Some("ollama:gemma4:e4b"));
        assert_eq!(state.selected_thinking.as_deref(), Some("false"));
        assert_eq!(state.selected_permission.as_deref(), Some("default"));
    }
    assert_eq!(
        registry.execution_for("katanagent"),
        Some(ManualProviderExecution::KatanAgentOllamaAgent)
    );
    assert!(!registry.contains("ollama"));
}

#[test]
fn katanagent_thinking_false_configures_ollama_without_ui_thinking() {
    assert_eq!(
        KatanAgentOllamaAgent::ollama_thinking_option(Some("false")),
        Some("false".to_string())
    );
    assert_eq!(
        KatanAgentOllamaAgent::ollama_thinking_option(Some("default")),
        Some("false".to_string())
    );
    assert!(!KatanAgentOllamaAgent::thinking_enabled(Some("false")));
    assert!(!KatanAgentOllamaAgent::thinking_enabled(Some("default")));
    assert!(KatanAgentOllamaAgent::thinking_enabled(Some("low")));
}

#[test]
fn ollama_model_catalog_honors_requested_model_without_fallback() -> Result<(), String> {
    let catalog = OllamaRuntimeCatalog::try_from_models(
        DEFAULT_OLLAMA_ENDPOINT.to_string(),
        vec!["gemma4:e4b".to_string(), "llama3".to_string()],
        Some("llama3".to_string()),
    )?;

    assert_eq!(
        catalog.model_options,
        vec!["ollama:llama3".to_string(), "ollama:gemma4:e4b".to_string()]
    );
    assert!(
        OllamaRuntimeCatalog::try_from_models(
            DEFAULT_OLLAMA_ENDPOINT.to_string(),
            vec!["gemma4:e4b".to_string()],
            Some("missing".to_string()),
        )
        .is_err()
    );
    Ok(())
}
