use super::*;

#[derive(Clone, Default, Deserialize)]
pub(super) struct CodexCliConfig {
    pub(super) model: Option<String>,
    pub(super) model_reasoning_effort: Option<String>,
    pub(super) approval_policy: Option<String>,
}

impl CodexCliConfig {
    pub(super) fn load() -> Result<Self, String> {
        let Some(path) = codex_config_path() else {
            return Ok(Self::default());
        };
        let content = match fs::read_to_string(path) {
            Ok(value) => value,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(format!("Codex configuration: {}", error.kind())),
        };
        toml::from_str(&content).map_err(|_| "invalid Codex configuration".to_string())
    }
}
