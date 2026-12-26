use super::*;

impl ManualProviderRegistry {
    #[cfg(test)]
    pub(crate) fn for_test_agent() -> Self {
        Self {
            providers: vec![ManualProviderDescriptor::from_detected_command(
                CLAUDE_CODE_ID,
            )],
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test_katanagent_agent() -> Self {
        Self {
            providers: vec![ManualProviderDescriptor::for_katanagent_with_models(
                DEFAULT_OLLAMA_ENDPOINT.to_string(),
                vec!["gemma4:e4b".to_string(), "llama3".to_string()],
                None,
            )],
        }
    }

    #[cfg(test)]
    pub(crate) fn for_test_katanagent_unavailable() -> Self {
        Self {
            providers: vec![ManualProviderDescriptor::for_unavailable_katanagent(
                DEFAULT_OLLAMA_ENDPOINT.to_string(),
                "Ollama model catalog is unavailable",
            )],
        }
    }

    #[cfg(test)]
    pub(crate) fn empty_for_test() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    pub(crate) fn available_vendor_ids(&self) -> Vec<String> {
        self.providers
            .iter()
            .filter(|provider| provider.unavailable_reason.is_none())
            .map(|provider| provider.vendor_id.clone())
            .collect()
    }

    pub(crate) fn first_vendor_state(&self) -> Option<VendorUiState> {
        self.providers
            .iter()
            .find(|provider| provider.unavailable_reason.is_none())
            .map(|provider| self.vendor_state(provider))
    }

    pub(crate) fn vendor_state_for(&self, vendor_id: &str) -> Option<VendorUiState> {
        self.providers
            .iter()
            .find(|provider| {
                provider.vendor_id == vendor_id && provider.unavailable_reason.is_none()
            })
            .map(|provider| self.vendor_state(provider))
    }

    pub(crate) fn contains(&self, vendor_id: &str) -> bool {
        self.providers
            .iter()
            .any(|provider| provider.vendor_id == vendor_id)
    }

    pub(crate) fn unavailable_reason_for(&self, vendor_id: &str) -> Option<String> {
        self.providers
            .iter()
            .find(|provider| provider.vendor_id == vendor_id)
            .and_then(|provider| provider.unavailable_reason.clone())
    }

    pub(crate) fn execution_for(&self, vendor_id: &str) -> Option<ManualProviderExecution> {
        self.providers
            .iter()
            .find(|provider| provider.vendor_id == vendor_id)
            .map(|provider| provider.execution)
    }

    pub(crate) fn validate_model(
        &self,
        vendor_id: &str,
        model: Option<&str>,
    ) -> Result<(), String> {
        let Some(provider) = self
            .providers
            .iter()
            .find(|provider| provider.vendor_id == vendor_id)
        else {
            return Err(format!("provider is not available: {vendor_id}"));
        };
        if let Some(reason) = &provider.unavailable_reason {
            return Err(reason.clone());
        }
        provider.validate_model(model)
    }

    pub(super) fn vendor_state(&self, provider: &ManualProviderDescriptor) -> VendorUiState {
        let mut state = VendorUiState::for_vendor(provider.vendor_id.clone())
            .with_available_vendors(self.available_vendor_ids());
        if let Some(endpoint) = &provider.endpoint {
            state = state.with_endpoint(endpoint.clone());
        }
        if let Some(model) = provider.selected_model() {
            state = state.with_models(provider.model_options.clone(), model);
        }
        if let Some(thinking) = provider.selected_thinking() {
            state = state.with_thinking(provider.thinking_options.clone(), thinking);
        }
        if let Some(permission) = provider.selected_permission() {
            state = state.with_permission_modes(provider.permission_options.clone(), permission);
        }
        state
    }
}
