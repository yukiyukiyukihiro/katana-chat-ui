use super::*;

impl OllamaRuntimeCatalog {
    pub(super) fn from_environment(endpoint: String) -> Result<Self, String> {
        let models = list_ollama_models(&endpoint)?;
        Self::try_from_models(endpoint, models, env::var(KCU_OLLAMA_MODEL_ENV).ok())
    }

    #[cfg(test)]
    pub(super) fn from_models(
        endpoint: String,
        models: Vec<String>,
        requested_model: Option<String>,
    ) -> Self {
        let mut normalized = unique_values(models);
        if let Some(requested_model) = requested_model.map(|model| raw_ollama_model(&model))
            && let Some(index) = normalized.iter().position(|it| it == &requested_model)
        {
            let selected = normalized.remove(index);
            normalized.insert(0, selected);
        }
        let model_options = normalized.into_iter().map(ollama_model_option).collect();
        Self {
            endpoint,
            model_options,
        }
    }

    pub(super) fn try_from_models(
        endpoint: String,
        models: Vec<String>,
        requested_model: Option<String>,
    ) -> Result<Self, String> {
        let model_options = Self::try_select_model_options(models, requested_model)?;
        Ok(Self {
            endpoint,
            model_options,
        })
    }

    pub(super) fn try_select_model_options(
        models: Vec<String>,
        requested_model: Option<String>,
    ) -> Result<Vec<String>, String> {
        let mut normalized = unique_values(models);
        if normalized.is_empty() {
            return Err("Ollama model catalog is empty".to_string());
        }
        if let Some(requested_model) = requested_model {
            let requested_model = raw_ollama_model(&requested_model);
            if let Some(index) = normalized.iter().position(|it| it == &requested_model) {
                let selected = normalized.remove(index);
                normalized.insert(0, selected);
                return Ok(normalized.into_iter().map(ollama_model_option).collect());
            }
            return Err(format!(
                "{KCU_OLLAMA_MODEL_ENV} is not installed in Ollama: {requested_model}"
            ));
        }
        Ok(normalized.into_iter().map(ollama_model_option).collect())
    }
}
