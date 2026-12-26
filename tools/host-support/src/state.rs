mod history;
use std::collections::BTreeSet;

use katana_chat_ui::{ChatSession, ChatUiHistorySessionSurface, ChatUiSurface, VendorUiState};

use crate::{
    ChatHistoryIssue, ChatHistoryRecord, ChatHistoryStore, ChatHostError, ChatOutputExecutor,
    PreparedHistorySave,
    surface::{history_entry, restrict_output_actions},
};

pub struct ChatHostState {
    pub(crate) session: ChatSession,
    pub(crate) history: ChatHistoryStore,
    pub(crate) output: ChatOutputExecutor,
    pub(crate) session_id: String,
    pub(crate) history_visible: bool,
    pub(crate) history_entries: Vec<ChatUiHistorySessionSurface>,
    history_issues: Vec<ChatHistoryIssue>,
    reported_history_issues: BTreeSet<String>,
}

pub struct ChatProviderPoll {
    pub state: VendorUiState,
    pub unavailable_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatHostEffect {
    None,
    RequestAttachment,
    ProviderSelectionRequired { vendor_id: String },
    Submitted { message_id: u64 },
    OutputApplied { output_id: u64 },
    OutputReverted { output_id: u64 },
}

impl ChatHostState {
    pub fn new(
        mut session: ChatSession,
        history: ChatHistoryStore,
        output: ChatOutputExecutor,
    ) -> Result<Self, ChatHostError> {
        let (session_id, history_issues) = Self::restore_latest(&mut session, &history)?;
        Ok(Self {
            session,
            history,
            output,
            session_id,
            history_visible: false,
            history_entries: Vec::new(),
            history_issues,
            reported_history_issues: BTreeSet::new(),
        })
    }

    pub fn session(&self) -> &ChatSession {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut ChatSession {
        &mut self.session
    }

    pub fn surface(&self) -> ChatUiSurface {
        let mut surface = ChatUiSurface::from_render_model(&self.session.render_model());
        surface.history_panel.visible = self.history_visible;
        surface.history_panel.sessions = self.history_entries.clone();
        restrict_output_actions(&mut surface);
        surface
    }

    pub fn apply_provider_poll(&mut self, poll: ChatProviderPoll) {
        let provider_id = poll.state.active_vendor_id.clone();
        self.session.set_vendor_ui_state(poll.state);
        match poll.unavailable_reason {
            Some(reason) => self.session.set_provider_missing(reason),
            None if provider_id.is_empty() => self
                .session
                .set_provider_missing("provider is not configured"),
            None => self.session.set_provider_configured(provider_id),
        }
    }

    pub(crate) fn new_chat(&mut self) -> ChatHostEffect {
        let provider = self.session.render_model().provider;
        let vendor_state = self.session.vendor_ui_state().clone();
        self.session = ChatSession::new();
        match provider {
            katana_chat_ui::ProviderConnectionState::Configured(label) => {
                self.session.set_provider_configured(label);
            }
            katana_chat_ui::ProviderConnectionState::Missing(reason) => {
                self.session.set_provider_missing(reason);
            }
        }
        self.session.set_vendor_ui_state(vendor_state);
        self.session_id = ChatHistoryStore::new_session_id();
        self.history_visible = false;
        self.history_entries.clear();
        ChatHostEffect::None
    }

    pub(crate) fn submit(&mut self) -> Result<ChatHostEffect, ChatHostError> {
        if self.session.render_model().input.can_cancel {
            return Err(ChatHostError::Provider(
                "Stop the active provider before submitting another message".into(),
            ));
        }
        let message_id = self.session.submit_draft()?;
        Ok(ChatHostEffect::Submitted { message_id })
    }

    pub(crate) fn stop(&mut self) -> Result<ChatHostEffect, ChatHostError> {
        self.session.finish_assistant_message()?;
        Ok(ChatHostEffect::None)
    }
}
