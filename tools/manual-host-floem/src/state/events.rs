use super::*;

impl ManualFloemState {
    pub(crate) fn apply_provider_event(&mut self, event: ManualProviderEvent) {
        match event {
            ManualProviderEvent::Chunk {
                assistant_message_id,
                vendor_id,
                content,
            } => self.apply_provider_chunk(assistant_message_id, vendor_id, content),
            ManualProviderEvent::ThinkingChunk {
                assistant_message_id,
                vendor_id,
                content,
            } => self.apply_provider_thinking(assistant_message_id, vendor_id, content),
            ManualProviderEvent::Output {
                assistant_message_id,
                vendor_id,
                kind,
            } => self.apply_provider_output(assistant_message_id, vendor_id, kind),
            ManualProviderEvent::Finished {
                assistant_message_id,
                vendor_id,
            } => self.finish_provider_response(assistant_message_id, vendor_id),
            ManualProviderEvent::Failed {
                assistant_message_id,
                vendor_id,
                error,
            } => self.fail_provider_response(assistant_message_id, vendor_id, error),
        }
        self.persist_history();
    }

    pub(super) fn apply_provider_chunk(
        &mut self,
        assistant_id: u64,
        vendor_id: String,
        content: String,
    ) {
        if self.reject_inactive(assistant_id, &vendor_id) {
            return;
        }
        self.update_title_from_response(&content);
        match self.session.append_assistant_chunk(content) {
            Ok(()) => self.last_event = format!("{vendor_id} 応答受信中"),
            Err(error) => self.last_event = format!("{vendor_id} 応答反映失敗: {error}"),
        }
    }

    pub(super) fn apply_provider_thinking(
        &mut self,
        assistant_id: u64,
        vendor_id: String,
        content: String,
    ) {
        if self.reject_inactive(assistant_id, &vendor_id) {
            return;
        }
        match self.session.append_assistant_thinking("Thinking", content) {
            Ok(()) => self.last_event = format!("{vendor_id} 考慮ログ受信中"),
            Err(error) => self.last_event = format!("{vendor_id} 考慮ログ反映失敗: {error}"),
        }
    }

    pub(super) fn apply_provider_output(
        &mut self,
        assistant_id: u64,
        vendor_id: String,
        kind: katana_chat_ui::ChatOutputKind,
    ) {
        if self.reject_inactive(assistant_id, &vendor_id) {
            return;
        }
        let candidate = super::outputs::ManualOutputCandidate::from_kind(&kind);
        match self.session.add_output(assistant_id, kind) {
            Ok(output_id) => {
                self.apply_output_candidate(output_id, candidate);
                self.last_event = format!("{vendor_id} output を受信しました");
            }
            Err(error) => self.last_event = format!("{vendor_id} output 反映失敗: {error}"),
        }
    }

    pub(super) fn finish_provider_response(&mut self, assistant_id: u64, vendor_id: String) {
        if self.reject_inactive(assistant_id, &vendor_id) {
            return;
        }
        match self.finish_active_response(assistant_id) {
            Ok(()) => {
                self.active_assistant_message_id = None;
                self.last_event = format!("{vendor_id} 応答を受信しました");
            }
            Err(error) => {
                self.active_assistant_message_id = None;
                self.last_event = format!("{vendor_id} 応答反映失敗: {error}");
            }
        }
    }

    pub(super) fn fail_provider_response(
        &mut self,
        assistant_id: u64,
        vendor_id: String,
        error: String,
    ) {
        if self.reject_inactive(assistant_id, &vendor_id) {
            return;
        }
        if let Err(error) = self
            .session
            .fail_assistant_message(format!("応答失敗: {error}"))
        {
            self.last_event = format!("{vendor_id} 応答失敗反映失敗: {error}");
            return;
        }
        self.active_assistant_message_id = None;
        self.last_event = format!("{vendor_id} 応答失敗: {error}");
    }

    pub(super) fn finish_active_response(&mut self, _assistant_id: u64) -> Result<(), String> {
        self.session
            .finish_assistant_message()
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub(super) fn apply_provider_connection_state(&mut self, state: &VendorUiState) {
        apply_provider_connection_state(&mut self.session, &self.providers, state);
    }

    pub(super) fn reject_inactive(&mut self, assistant_id: u64, vendor_id: &str) -> bool {
        if self.active_assistant_message_id == Some(assistant_id) {
            return false;
        }
        self.last_event = format!("{vendor_id} 応答を破棄しました: inactive request");
        true
    }
}
