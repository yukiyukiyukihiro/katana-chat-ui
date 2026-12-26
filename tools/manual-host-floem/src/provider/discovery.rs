use super::*;

pub(super) fn opencode_models() -> Result<Vec<String>, String> {
    let output = kcu_host_support::system::ProcessService::command("opencode")
        .arg("models")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|error| format!("opencode models: {}", error.kind()))?;
    if !output.status.success() {
        return Err(format!("opencode models: {}", output.status));
    }
    let text = String::from_utf8(output.stdout)
        .map_err(|_| "opencode models: invalid UTF-8".to_string())?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|it| !it.is_empty())
        .map(ToString::to_string)
        .collect())
}

pub(super) fn unique_values(values: Vec<String>) -> Vec<String> {
    values.into_iter().fold(Vec::new(), |mut unique, value| {
        if !unique.contains(&value) {
            unique.push(value);
        }
        unique
    })
}

pub(super) fn codex_config_path() -> Option<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .map(|home| home.join(".codex").join("config.toml"))
}
