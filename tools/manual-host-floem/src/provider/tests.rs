use super::{
    AgentFileRequest, AgentMarkdownOperation, DEFAULT_OLLAMA_ENDPOINT, KatanAgentOllamaAgent,
    ManualProviderEvent, ManualProviderExecution, ManualProviderExecutor, ManualProviderJob,
    ManualProviderRegistry, MarkdownFileContent, OllamaRuntimeCatalog, SAMPLE_MARKDOWN_PATH,
};
use katana_chat_ui::ChatOutputKind;
use std::sync::mpsc::channel;

fn test_job(assistant_message_id: u64, prompt: &str) -> ManualProviderJob {
    test_job_with_cwd(assistant_message_id, prompt, "/tmp/kcu")
}

fn test_job_with_cwd(assistant_message_id: u64, prompt: &str, cwd: &str) -> ManualProviderJob {
    ManualProviderJob {
        assistant_message_id,
        vendor_id: "claude-code".to_string(),
        execution: ManualProviderExecution::MockAgent,
        endpoint: None,
        model: Some("claude-sonnet-4-6".to_string()),
        thinking: Some("default".to_string()),
        permission: Some("auto".to_string()),
        prompt: prompt.to_string(),
        cwd: cwd.to_string(),
    }
}

fn has_output_kind(events: &[ManualProviderEvent], kind: &str) -> bool {
    events.iter().any(|event| match event {
        ManualProviderEvent::Output {
            kind: ChatOutputKind::FileCandidate(_),
            ..
        } => kind == "file",
        ManualProviderEvent::Output {
            kind: ChatOutputKind::DiffCandidate(_),
            ..
        } => kind == "diff",
        ManualProviderEvent::Output {
            kind: ChatOutputKind::ToolResult(_),
            ..
        } => kind == "tool",
        ManualProviderEvent::Output {
            kind: ChatOutputKind::PermissionRequest(_),
            ..
        } => kind == "permission",
        _ => false,
    })
}

mod model_catalog;

mod markdown;

mod execution;
