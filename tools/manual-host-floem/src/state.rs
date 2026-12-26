use std::{
    fmt, fs,
    path::{Path, PathBuf},
};

use katana_chat_ui::{
    Attachment, ChatOutputKind, ChatSession, ChatSessionError, ChatSettingsError, ChatUiConfig,
    ChatUiHistorySessionSurface, ChatUiSurface, ContextUsageSnapshot, DiffCandidateOutput,
    FileCandidateOutput, FileResource, MessageRole, OutputStatus, ThinkingLog, VendorFactRegistry,
    VendorUiState,
};

use crate::history::{ManualHistoryRecord, ManualHistoryStore};
use crate::provider::{
    ManualProviderEvent, ManualProviderExecution, ManualProviderJob, ManualProviderRegistry,
    current_working_dir,
};

#[derive(Debug)]
pub(crate) enum ManualFloemError {
    Session(ChatSessionError),
    Settings(ChatSettingsError),
    History(String),
}

impl fmt::Display for ManualFloemError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session(error) => write!(formatter, "{error}"),
            Self::Settings(error) => write!(formatter, "{error}"),
            Self::History(error) => write!(formatter, "{error}"),
        }
    }
}

impl From<ChatSessionError> for ManualFloemError {
    fn from(error: ChatSessionError) -> Self {
        Self::Session(error)
    }
}

impl From<ChatSettingsError> for ManualFloemError {
    fn from(error: ChatSettingsError) -> Self {
        Self::Settings(error)
    }
}

const MAX_ATTACHMENT_PROMPT_CHARS: usize = 12_000;
const ATTACHMENT_TRUNCATED_NOTICE: &str = "\n\n[attachment truncated for local provider request]";

#[derive(Clone)]
pub(crate) struct ManualFloemState {
    session: ChatSession,
    providers: ManualProviderRegistry,
    history: ManualHistoryStore,
    session_id: String,
    active_assistant_message_id: Option<u64>,
    title_updated: bool,
    history_visible: bool,
    history_entries: Vec<ChatUiHistorySessionSurface>,
    pub(crate) last_event: String,
}

fn manual_host_config() -> ChatUiConfig {
    ChatUiConfig::default()
}

fn configure_provider_state(
    session: &mut ChatSession,
    providers: &ManualProviderRegistry,
) -> String {
    match providers.first_vendor_state() {
        Some(state) => {
            match providers.unavailable_reason_for(&state.active_vendor_id) {
                Some(reason) => session.set_provider_missing(reason),
                None => session.set_provider_configured(state.active_vendor_id.clone()),
            }
            session.set_vendor_ui_state(state);
            "起動しました: 利用可能 provider を検出しました".to_string()
        }
        None => {
            session.set_provider_missing("利用可能な ACP provider がありません");
            session.set_vendor_ui_state(VendorUiState::without_vendor());
            "起動しました: 利用可能な provider がありません".to_string()
        }
    }
}

fn refresh_restored_provider_state(session: &mut ChatSession, providers: &ManualProviderRegistry) {
    let restored = session.vendor_ui_state().clone();
    if restored.active_vendor_id.is_empty() {
        configure_provider_state(session, providers);
        return;
    }
    let state = restored.with_available_vendors(providers.available_vendor_ids());
    apply_provider_connection_state(session, providers, &state);
    session.set_vendor_ui_state(state);
}

fn apply_provider_connection_state(
    session: &mut ChatSession,
    providers: &ManualProviderRegistry,
    state: &VendorUiState,
) {
    if let Some(reason) = providers.unavailable_reason_for(&state.active_vendor_id) {
        session.set_provider_missing(reason);
        return;
    }
    if providers.contains(&state.active_vendor_id) {
        session.set_provider_configured(state.active_vendor_id.clone());
        return;
    }
    session.set_provider_missing(format!(
        "provider is not available: {}",
        state.active_vendor_id
    ));
}

#[cfg(test)]
fn test_history_root() -> PathBuf {
    std::env::temp_dir().join(format!(
        "kcu-manual-history-{}",
        ManualHistoryStore::new_session_id()
    ))
}

fn thinking_is_disabled(state: &VendorUiState) -> bool {
    matches!(
        state.selected_thinking.as_deref(),
        None | Some("false" | "default")
    )
}

fn provider_label(provider_id: &str) -> String {
    VendorFactRegistry::builtin()
        .get(provider_id)
        .map(|fact| fact.display_name.clone())
        .unwrap_or_else(|| provider_id.to_string())
}

fn history_title(record: &ManualHistoryRecord) -> String {
    let title = record.snapshot.title.trim();
    if title.is_empty() {
        return "Untitled".to_string();
    }
    title.chars().take(TITLE_CHARS).collect()
}

fn history_preview(record: &ManualHistoryRecord) -> String {
    record
        .snapshot
        .messages
        .iter()
        .rev()
        .find(|message| {
            !message.content.trim().is_empty()
                && matches!(message.role, MessageRole::User | MessageRole::Assistant)
        })
        .map(|message| message.content.trim().chars().take(PREVIEW_CHARS).collect())
        .unwrap_or_else(|| "(empty)".to_string())
}
mod attachments;
mod events;
mod history;
mod lifecycle;
mod outputs;
mod submit;

#[cfg(test)]
mod fixtures;

#[cfg(test)]
mod tests;

const TITLE_CHARS: usize = 42;
const PREVIEW_CHARS: usize = 80;
const CONTEXT_WINDOW: u64 = 200_000;
