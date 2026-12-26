use std::{env, ffi::OsStr, fs, path::PathBuf, process::Stdio, sync::mpsc::Sender};

mod markdown_ops;

use katana_acp_client::{
    AcpError, AiIntent, AiProvider, AiRequest, AiStreamEvent, ChatRole, ChatTurn, DocumentContext,
    ollama::OllamaProvider,
};
use katana_chat_ui::{ChatOutputKind, VendorUiState};
#[cfg(test)]
use katana_chat_ui::{
    DiffCandidateOutput, FileCandidateOutput, PermissionRequestOutput, ToolResultOutput,
};
#[cfg(test)]
use markdown_ops::MarkdownFileContent;
use markdown_ops::{AgentFileRequest, AgentMarkdownOperation};
use serde::Deserialize;

const KATANAGENT_ID: &str = "katanagent";
const CLAUDE_CODE_ID: &str = "claude-code";
const CODEX_CLI_ID: &str = "codex-cli";
const OPENCODE_ID: &str = "opencode";
const DEFAULT_OLLAMA_ENDPOINT: &str = "http://localhost:11434";
const KCU_OLLAMA_ENDPOINT_ENV: &str = "KCU_OLLAMA_ENDPOINT";
const KCU_OLLAMA_MODEL_ENV: &str = "KCU_OLLAMA_MODEL";
const OLLAMA_MODEL_PREFIX: &str = "ollama:";
const SAMPLE_MARKDOWN_PATH: &str = "tmp/sample.md";

#[derive(Clone)]
pub(crate) struct ManualProviderRegistry {
    providers: Vec<ManualProviderDescriptor>,
}

#[derive(Clone)]
struct ManualProviderDescriptor {
    vendor_id: String,
    endpoint: Option<String>,
    model_options: Vec<String>,
    thinking_options: Vec<String>,
    permission_options: Vec<String>,
    execution: ManualProviderExecution,
    unavailable_reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ManualProviderExecution {
    KatanAgentOllamaAgent,
    Unavailable,
    #[cfg(test)]
    MockAgent,
}

struct OllamaRuntimeCatalog {
    endpoint: String,
    model_options: Vec<String>,
}

mod configuration;
use configuration::CodexCliConfig;

#[derive(Clone)]
pub(crate) struct ManualProviderJob {
    pub(crate) assistant_message_id: u64,
    pub(crate) vendor_id: String,
    pub(crate) execution: ManualProviderExecution,
    pub(crate) endpoint: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) thinking: Option<String>,
    pub(crate) permission: Option<String>,
    pub(crate) prompt: String,
    pub(crate) cwd: String,
}

#[derive(Clone)]
pub(crate) enum ManualProviderEvent {
    Chunk {
        assistant_message_id: u64,
        vendor_id: String,
        content: String,
    },
    ThinkingChunk {
        assistant_message_id: u64,
        vendor_id: String,
        content: String,
    },
    Output {
        assistant_message_id: u64,
        vendor_id: String,
        kind: ChatOutputKind,
    },
    Finished {
        assistant_message_id: u64,
        vendor_id: String,
    },
    Failed {
        assistant_message_id: u64,
        vendor_id: String,
        error: String,
    },
}

pub(crate) struct ManualProviderExecutor;

struct KatanAgentOllamaAgent {
    endpoint: String,
    model: String,
    thinking: Option<String>,
}

mod models;
use models::{
    agent_system_prompt, list_ollama_models, ollama_endpoint, ollama_model_option, raw_ollama_model,
};

mod discovery;
use discovery::{codex_config_path, opencode_models, unique_values};

pub(super) fn current_working_dir() -> Result<String, String> {
    env::current_dir()
        .map_err(|error| error.to_string())?
        .into_os_string()
        .into_string()
        .map_err(|path| invalid_utf8_path(&path))
}

fn invalid_utf8_path(path: &OsStr) -> String {
    format!("current directory is not UTF-8: {path:?}")
}
mod agent;
mod catalog;
mod descriptor;
mod executor;
mod registry;

#[cfg(test)]
mod mock;

#[cfg(test)]
mod tests;
