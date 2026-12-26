use super::*;

impl ManualFloemState {
    pub(super) fn update_title_from_response(&mut self, content: &str) {
        if self.title_updated {
            return;
        }
        let title = Self::title_from_response(content);
        if !title.is_empty() {
            self.session.set_title(title);
            self.title_updated = true;
        }
    }

    pub(super) fn title_from_response(content: &str) -> String {
        content
            .lines()
            .find(|line| !line.trim().is_empty())
            .map(str::trim)
            .map_or_else(String::new, ToString::to_string)
            .chars()
            .take(TITLE_CHARS)
            .collect()
    }

    pub(super) fn persist_history(&mut self) {
        if let Err(error) = self.persist_history_result() {
            self.last_event = format!("履歴保存失敗: {error}");
        }
    }

    pub(super) fn persist_history_result(&self) -> Result<(), String> {
        self.history.save(
            &self.session.vendor_ui_state().active_vendor_id,
            &self.session_id,
            self.session.snapshot(),
        )
    }

    pub(super) fn restore_history_session_result(
        &mut self,
        session_id: &str,
    ) -> Result<(), String> {
        let record = self
            .history
            .load_session(session_id)?
            .ok_or_else(|| format!("session is not found: {session_id}"))?;
        self.session.restore_snapshot(record.snapshot);
        refresh_restored_provider_state(&mut self.session, &self.providers);
        self.session_id = record.session_id;
        self.active_assistant_message_id = None;
        self.title_updated = !self.session.snapshot().title.is_empty();
        self.hide_history();
        self.persist_history_result()
    }

    pub(super) fn hide_history(&mut self) {
        self.history_visible = false;
        self.history_entries.clear();
    }

    pub(super) fn history_entry(record: &ManualHistoryRecord) -> ChatUiHistorySessionSurface {
        ChatUiHistorySessionSurface {
            session_id: record.session_id.clone(),
            title: history_title(record),
            provider_id: record.provider_id.clone(),
            provider_label: provider_label(&record.provider_id),
            updated_at_label: format!("updated: {}", record.updated_at_unix_millis),
            preview: history_preview(record),
        }
    }
}
