use super::*;

impl ManualFloemState {
    #[cfg(test)]
    pub(super) fn new_for_test() -> Result<Self, ManualFloemError> {
        Self::new_for_test_with_providers(ManualProviderRegistry::for_test_katanagent_agent())
    }

    #[cfg(test)]
    pub(super) fn new_for_test_with_providers(
        providers: ManualProviderRegistry,
    ) -> Result<Self, ManualFloemError> {
        Self::new_for_test_with_history(providers, ManualHistoryStore::new(test_history_root()))
    }

    #[cfg(test)]
    pub(super) fn new_for_test_with_history(
        providers: ManualProviderRegistry,
        history: ManualHistoryStore,
    ) -> Result<Self, ManualFloemError> {
        let mut session = ChatSession::new();
        session.apply_config(manual_host_config())?;
        session.set_context_usage(ContextUsageSnapshot::new(0, CONTEXT_WINDOW));
        configure_provider_state(&mut session, &providers);
        let mut session_id = ManualHistoryStore::new_session_id();
        let mut last_event = "起動しました".to_string();
        if let Some(record) = history.load_latest().map_err(ManualFloemError::History)? {
            session.restore_snapshot(record.snapshot);
            refresh_restored_provider_state(&mut session, &providers);
            session_id = record.session_id;
            last_event = "前回の会話を復元しました".to_string();
        }
        Ok(Self {
            session,
            providers,
            history,
            session_id,
            active_assistant_message_id: None,
            title_updated: false,
            history_visible: false,
            history_entries: Vec::new(),
            last_event,
        })
    }

    #[cfg(test)]
    pub(super) fn attach_selected_file_for_test(&mut self, path: PathBuf) {
        self.attach_selected_paths(vec![path]);
    }

    #[cfg(test)]
    pub(super) fn refresh_with_providers_for_test(&mut self, providers: ManualProviderRegistry) {
        self.providers = providers;
        self.last_event = configure_provider_state(&mut self.session, &self.providers);
        self.persist_history();
    }
}
