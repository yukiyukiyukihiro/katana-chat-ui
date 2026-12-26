use super::{
    ChatHistoryIssue, ChatHistoryRecord, ChatHistoryStore, ChatHostEffect, ChatHostError,
    ChatHostState, ChatSession, PreparedHistorySave, history_entry,
};

impl ChatHostState {
    pub(super) fn restore_latest(
        session: &mut ChatSession,
        history: &ChatHistoryStore,
    ) -> Result<(String, Vec<ChatHistoryIssue>), ChatHostError> {
        let (record, issues) = history
            .load_latest_with_diagnostics()
            .map_err(ChatHostError::History)?;
        let Some(record) = record else {
            return Ok((ChatHistoryStore::new_session_id(), issues));
        };
        session.restore_snapshot(record.snapshot);
        Ok((record.session_id, issues))
    }

    pub(crate) fn toggle_history(&mut self) -> Result<ChatHostEffect, ChatHostError> {
        self.history_visible = !self.history_visible;
        if self.history_visible {
            self.refresh_history_entries()?;
        }
        Ok(ChatHostEffect::None)
    }

    pub(crate) fn select_history(
        &mut self,
        session_id: &str,
    ) -> Result<ChatHostEffect, ChatHostError> {
        let (record, issues) = self
            .history
            .load_with_diagnostics(session_id)
            .map_err(ChatHostError::History)?;
        self.remember_history_issues(issues);
        let record = record
            .ok_or_else(|| ChatHostError::History(format!("session is not found: {session_id}")))?;
        self.restore_record(record);
        Ok(ChatHostEffect::None)
    }

    pub(super) fn refresh_history_entries(&mut self) -> Result<(), ChatHostError> {
        let listing = self
            .history
            .list_with_diagnostics()
            .map_err(ChatHostError::History)?;
        self.remember_history_issues(listing.issues);
        self.history_entries = listing.records.iter().map(history_entry).collect();
        Ok(())
    }

    pub(super) fn remember_history_issues(&mut self, issues: Vec<ChatHistoryIssue>) {
        for issue in issues {
            if !self.history_issues.contains(&issue) {
                self.history_issues.push(issue);
            }
        }
    }

    pub(crate) fn remember_history_issues_for_boundary(&mut self, issues: Vec<ChatHistoryIssue>) {
        self.remember_history_issues(issues);
    }

    pub(crate) fn take_history_diagnostics(&mut self) -> Option<String> {
        let fresh = self
            .history_issues
            .iter()
            .filter_map(|issue| {
                let key = format!("{}: {}", issue.path.display(), issue.reason);
                self.reported_history_issues
                    .insert(key.clone())
                    .then_some(key)
            })
            .collect::<Vec<_>>();
        (!fresh.is_empty()).then(|| format!("history records skipped: {}", fresh.join("; ")))
    }

    pub(super) fn restore_record(&mut self, record: ChatHistoryRecord) {
        self.session.restore_snapshot(record.snapshot);
        self.session_id = record.session_id;
        self.history_visible = false;
        self.history_entries.clear();
    }

    pub(crate) fn persist(&self) -> Result<(), ChatHostError> {
        self.prepare_persist()?
            .commit()
            .map_err(ChatHostError::History)
    }

    pub(crate) fn prepare_persist(&self) -> Result<PreparedHistorySave, ChatHostError> {
        self.prepare_session_persist(&self.session)
    }

    pub(crate) fn prepare_session_persist(
        &self,
        session: &ChatSession,
    ) -> Result<PreparedHistorySave, ChatHostError> {
        let provider_id = &session.vendor_ui_state().active_vendor_id;
        self.history
            .prepare_save(provider_id, &self.session_id, session.snapshot())
            .map_err(ChatHostError::History)
    }
}
