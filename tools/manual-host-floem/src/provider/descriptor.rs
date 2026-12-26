use super::*;

impl ManualProviderDescriptor {
    pub(super) fn from_detected_command(vendor_id: &str) -> Self {
        match vendor_id {
            KATANAGENT_ID => Self::for_katanagent_from_environment(),
            CLAUDE_CODE_ID => Self::for_claude_code(),
            CODEX_CLI_ID => Self::for_codex_cli(),
            OPENCODE_ID => Self::for_opencode(),
            _ => Self::unknown(vendor_id),
        }
    }

    pub(super) fn for_katanagent_from_environment() -> Self {
        let endpoint = ollama_endpoint();
        match OllamaRuntimeCatalog::from_environment(endpoint.clone()) {
            Ok(catalog) => Self::for_katanagent_with_catalog(catalog),
            Err(error) => Self::for_unavailable_katanagent(endpoint, error),
        }
    }

    pub(super) fn for_katanagent_with_catalog(catalog: OllamaRuntimeCatalog) -> Self {
        Self {
            vendor_id: KATANAGENT_ID.to_string(),
            endpoint: Some(catalog.endpoint),
            model_options: catalog.model_options,
            thinking_options: vec![
                "false".to_string(),
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
            ],
            permission_options: vec!["default".to_string(), "ask".to_string(), "auto".to_string()],
            execution: ManualProviderExecution::KatanAgentOllamaAgent,
            unavailable_reason: None,
        }
    }

    pub(super) fn for_unavailable_katanagent(
        endpoint: String,
        reason: impl Into<String>,
    ) -> ManualProviderDescriptor {
        Self {
            vendor_id: KATANAGENT_ID.to_string(),
            endpoint: Some(endpoint),
            model_options: Vec::new(),
            thinking_options: vec!["false".to_string()],
            permission_options: vec!["default".to_string()],
            execution: ManualProviderExecution::Unavailable,
            unavailable_reason: Some(reason.into()),
        }
    }

    #[cfg(test)]
    pub(super) fn for_katanagent_with_models(
        endpoint: String,
        models: Vec<String>,
        requested_model: Option<String>,
    ) -> Self {
        Self::for_katanagent_with_catalog(OllamaRuntimeCatalog::from_models(
            endpoint,
            models,
            requested_model,
        ))
    }

    pub(super) fn for_claude_code() -> Self {
        Self {
            vendor_id: CLAUDE_CODE_ID.to_string(),
            endpoint: None,
            model_options: vec![
                "claude-sonnet-4-6".to_string(),
                "claude-haiku-4-5".to_string(),
            ],
            thinking_options: vec![
                "default".to_string(),
                "low".to_string(),
                "medium".to_string(),
                "high".to_string(),
                "xhigh".to_string(),
                "max".to_string(),
            ],
            permission_options: vec![
                "default".to_string(),
                "auto".to_string(),
                "plan".to_string(),
            ],
            execution: ManualProviderExecution::Unavailable,
            unavailable_reason: Some("v0.1.0 harness uses KatanAgent + Ollama runtime".to_string()),
        }
    }

    pub(super) fn for_codex_cli() -> Self {
        let config = match CodexCliConfig::load() {
            Ok(config) => config,
            Err(reason) => return Self::discovery_failed(CODEX_CLI_ID, reason),
        };
        let model_options = config.model.clone().into_iter().collect::<Vec<_>>();
        let thinking_options = config
            .model_reasoning_effort
            .clone()
            .into_iter()
            .collect::<Vec<_>>();
        let permission_options = config
            .approval_policy
            .clone()
            .into_iter()
            .chain([
                "untrusted".to_string(),
                "on-request".to_string(),
                "never".to_string(),
            ])
            .collect::<Vec<_>>();
        Self {
            vendor_id: CODEX_CLI_ID.to_string(),
            endpoint: None,
            model_options: unique_values(model_options),
            thinking_options: unique_values(thinking_options),
            permission_options: unique_values(permission_options),
            execution: ManualProviderExecution::Unavailable,
            unavailable_reason: Some("v0.1.0 harness uses KatanAgent + Ollama runtime".to_string()),
        }
    }

    fn discovery_failed(id: &str, reason: String) -> Self {
        Self {
            vendor_id: id.to_string(),
            endpoint: None,
            model_options: Vec::new(),
            thinking_options: Vec::new(),
            permission_options: Vec::new(),
            execution: ManualProviderExecution::Unavailable,
            unavailable_reason: Some(reason),
        }
    }

    pub(super) fn for_opencode() -> Self {
        let model_options = match opencode_models() {
            Ok(values) => values,
            Err(reason) => return Self::discovery_failed(OPENCODE_ID, reason),
        };
        Self {
            vendor_id: OPENCODE_ID.to_string(),
            endpoint: None,
            model_options,
            thinking_options: vec!["false".to_string(), "true".to_string()],
            permission_options: Vec::new(),
            execution: ManualProviderExecution::Unavailable,
            unavailable_reason: Some("v0.1.0 harness uses KatanAgent + Ollama runtime".to_string()),
        }
    }

    pub(super) fn unknown(vendor_id: &str) -> Self {
        Self {
            vendor_id: vendor_id.to_string(),
            endpoint: None,
            model_options: Vec::new(),
            thinking_options: Vec::new(),
            permission_options: Vec::new(),
            execution: ManualProviderExecution::Unavailable,
            unavailable_reason: Some("unknown provider".to_string()),
        }
    }

    pub(super) fn selected_model(&self) -> Option<String> {
        self.model_options.first().cloned()
    }

    pub(super) fn selected_thinking(&self) -> Option<String> {
        self.thinking_options.first().cloned()
    }

    pub(super) fn selected_permission(&self) -> Option<String> {
        self.permission_options.first().cloned()
    }

    pub(super) fn validate_model(&self, model: Option<&str>) -> Result<(), String> {
        let Some(model) = model else {
            return Err(format!("model is not configured for {}", self.vendor_id));
        };
        if self.model_options.iter().any(|it| it == model) {
            return Ok(());
        }
        Err(format!(
            "model is not available for {}: {}",
            self.vendor_id, model
        ))
    }
}
