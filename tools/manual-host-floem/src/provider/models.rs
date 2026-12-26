use super::*;

pub(super) fn ollama_endpoint() -> String {
    match env::var(KCU_OLLAMA_ENDPOINT_ENV) {
        Ok(endpoint) if !endpoint.trim().is_empty() => endpoint,
        _ => DEFAULT_OLLAMA_ENDPOINT.to_string(),
    }
}

pub(super) fn list_ollama_models(endpoint: &str) -> Result<Vec<String>, String> {
    let provider =
        OllamaProvider::new(Some(endpoint.to_string()), None).map_err(|error| error.to_string())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime
        .block_on(provider.list_models())
        .map(|models| models.into_iter().map(|model| model.id).collect())
        .map_err(|error| error.to_string())
}

pub(super) fn raw_ollama_model(model: &str) -> String {
    match model.strip_prefix(OLLAMA_MODEL_PREFIX) {
        Some(model) => model.to_string(),
        None => model.to_string(),
    }
}

pub(super) fn ollama_model_option(model: String) -> String {
    format!("{OLLAMA_MODEL_PREFIX}{model}")
}

pub(super) fn agent_system_prompt(permission: Option<&str>) -> String {
    let permission = permission.unwrap_or("default");
    [
        "あなたは katana-chat-ui の手動確認用 KatanAgent agent です。".to_string(),
        "ユーザーの指示に従い、必要なファイル本文を生成します。".to_string(),
        "ファイル作成が求められた場合は、説明ではなく対象ファイルの内容だけを返します。"
            .to_string(),
        "危険なパスや tmp 外の書き込み判断は host が行うため、本文には混ぜないでください。"
            .to_string(),
        format!("permission mode: {permission}"),
    ]
    .join("\n")
}
