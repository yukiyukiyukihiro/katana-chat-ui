use super::{
    ATTACHMENT_TRUNCATED_NOTICE, MAX_ATTACHMENT_PROMPT_CHARS, ManualFloemState,
    ManualProviderRegistry, configure_provider_state,
};
use crate::history::ManualHistoryStore;
use crate::provider::{ManualProviderEvent, ManualProviderJob};
use katana_chat_ui::{
    Attachment, ChatOutputKind, ChatSession, ChatSessionError, ChatUiSurface, DiffCandidateOutput,
    FileCandidateOutput, OutputStatus,
};
use std::{fs, path::PathBuf};

fn start_required_job(
    state: &mut ManualFloemState,
    prompt: &str,
) -> Result<ManualProviderJob, super::ManualFloemError> {
    state
        .start_submit(prompt.to_string())
        .ok_or(super::ManualFloemError::Session(
            ChatSessionError::DraftEmpty,
        ))
}

fn apply_chunk(state: &mut ManualFloemState, job: &ManualProviderJob, content: &str) {
    state.apply_provider_event(ManualProviderEvent::Chunk {
        assistant_message_id: job.assistant_message_id,
        vendor_id: job.vendor_id.clone(),
        content: content.to_string(),
    });
}

fn snapshot_with_response(
    providers: &ManualProviderRegistry,
    user_text: &str,
    assistant_text: &str,
) -> Result<katana_chat_ui::ChatSessionSnapshot, String> {
    let mut session = ChatSession::new();
    configure_provider_state(&mut session, providers);
    session.draft_mut().set_text(user_text);
    session.submit_draft().map_err(|it| it.to_string())?;
    session
        .start_assistant_stream(assistant_text)
        .map_err(|it| it.to_string())?;
    session
        .finish_assistant_message()
        .map_err(|it| it.to_string())?;
    Ok(session.snapshot())
}

fn last_message_body(surface: &ChatUiSurface) -> Option<&str> {
    surface
        .message_list
        .messages
        .last()
        .map(|message| message.body.as_str())
}

fn last_message_outputs_empty(surface: &ChatUiSurface) -> Option<bool> {
    surface
        .message_list
        .messages
        .last()
        .map(|message| message.outputs.is_empty())
}

fn last_message_thinking_completed(surface: &ChatUiSurface) -> Option<bool> {
    surface
        .message_list
        .messages
        .last()
        .and_then(|message| message.thinking.as_ref())
        .map(|thinking| thinking.completed)
}

fn last_message_has_provider_dump(surface: &ChatUiSurface) -> Option<bool> {
    surface
        .message_list
        .messages
        .last()
        .and_then(|message| message.thinking.as_ref())
        .map(|thinking| {
            thinking
                .entries
                .iter()
                .any(|entry| entry == "provider: claude-code")
        })
}

fn control_value<'a>(surface: &'a ChatUiSurface, key: &str) -> Option<&'a str> {
    surface
        .vendor_bar
        .controls
        .iter()
        .find(|control| control.key == key)
        .map(|control| control.value.as_str())
}

fn temp_attachment_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

fn current_tmp_test_path(name: &str) -> Result<PathBuf, String> {
    let path = std::env::current_dir()
        .map_err(|it| it.to_string())?
        .join("tmp")
        .join(name);
    let Some(parent) = path.parent() else {
        return Err("missing tmp parent".to_string());
    };
    fs::create_dir_all(parent).map_err(|it| it.to_string())?;
    Ok(path)
}

fn remove_file_if_exists(path: &PathBuf) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    fs::remove_file(path).map_err(|it| it.to_string())
}

fn assert_file_content(path: &PathBuf, expected: &str) -> Result<(), String> {
    assert_eq!(
        fs::read_to_string(path).map_err(|it| it.to_string())?,
        expected
    );
    Ok(())
}

fn assert_output_reverted(state: &ManualFloemState, output_id: u64) -> Result<(), String> {
    assert_eq!(
        state
            .session
            .output(output_id)
            .map(|it| it.status.clone())
            .map_err(|it| it.to_string())?,
        OutputStatus::Reverted
    );
    Ok(())
}
use super::{ManualFloemError, test_history_root};

mod session;

mod vendor;

mod streaming;

mod history;

mod attachments;

mod outputs;
