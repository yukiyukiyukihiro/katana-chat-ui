use super::*;

impl ManualFloemState {
    #[cfg(test)]
    pub(crate) fn attach_sample(&mut self) {
        self.session
            .draft_mut()
            .add_attachment(Attachment::text("sample.md", "# sample"));
        self.last_event = "添付を追加しました".to_string();
        self.persist_history();
    }

    pub(crate) fn attach_selected_paths(&mut self, paths: Vec<PathBuf>) {
        match self.attach_paths(paths) {
            Ok(count) => self.last_event = format!("添付を追加しました: {count} 件"),
            Err(error) => self.last_event = format!("添付失敗: {error}"),
        }
        self.persist_history();
    }

    pub(crate) fn attach_dialog_opening(&mut self) {
        self.last_event = "添付ファイルを選択中です".to_string();
    }

    pub(crate) fn remove_attachment(&mut self, index: usize) {
        match self.session.draft_mut().remove_attachment(index) {
            Some(_) => self.last_event = "添付を削除しました".to_string(),
            None => self.last_event = format!("添付削除失敗: index {index}"),
        }
        self.persist_history();
    }

    pub(crate) fn start_new_chat(&mut self) {
        self.hide_history();
        let providers = self.providers.clone();
        let session = match ChatSession::with_config(manual_host_config()) {
            Ok(session) => session,
            Err(error) => {
                self.last_event = format!("新しい会話の開始失敗: {error}");
                return;
            }
        };
        self.session = session;
        self.session
            .set_context_usage(ContextUsageSnapshot::new(0, CONTEXT_WINDOW));
        configure_provider_state(&mut self.session, &providers);
        self.active_assistant_message_id = None;
        self.title_updated = false;
        self.session_id = ManualHistoryStore::new_session_id();
        self.last_event = "新しい会話を開始しました".to_string();
        self.persist_history();
    }

    pub(crate) fn open_history(&mut self) {
        match self.history.list_sessions() {
            Ok(records) => {
                self.history_entries = records.iter().map(Self::history_entry).collect();
                self.history_visible = true;
                self.last_event = format!("履歴を開きました: {} 件", self.history_entries.len());
            }
            Err(error) => self.last_event = format!("履歴を開けませんでした: {error}"),
        }
    }

    pub(crate) fn restore_history_session(&mut self, session_id: String) {
        match self.restore_history_session_result(&session_id) {
            Ok(()) => self.last_event = "履歴から会話を復元しました".to_string(),
            Err(error) => self.last_event = format!("履歴復元失敗: {error}"),
        }
    }

    pub(crate) fn select_vendor(&mut self, vendor_id: String) {
        self.hide_history();
        let Some(state) = self.providers.vendor_state_for(&vendor_id) else {
            self.last_event = format!("利用できない provider です: {vendor_id}");
            return;
        };
        self.apply_provider_connection_state(&state);
        self.session.set_vendor_ui_state(state);
        self.last_event = format!("provider を {vendor_id} に変更しました");
        self.persist_history();
    }

    pub(crate) fn select_control(&mut self, key: String, value: String) {
        let mut state = self.session.vendor_ui_state().clone();
        match key.as_str() {
            "endpoint" => state.endpoint = Some(value.clone()),
            "model" => state.selected_model = Some(value.clone()),
            "mode" => state.selected_mode = Some(value.clone()),
            "thinking" => state.selected_thinking = Some(value.clone()),
            "permission" => state.selected_permission = Some(value.clone()),
            _ => {
                self.last_event = format!("未対応の control です: {key}");
                return;
            }
        }
        self.session.set_vendor_ui_state(state);
        self.last_event = format!("{key} を {value} に変更しました");
        self.persist_history();
    }

    pub(crate) fn stop(&mut self) {
        match self.session.finish_assistant_message() {
            Ok(()) => {
                self.active_assistant_message_id = None;
                self.last_event = "停止しました".to_string();
                self.persist_history();
            }
            Err(error) => self.last_event = format!("停止失敗: {error}"),
        }
    }

    pub(crate) fn surface(&self) -> ChatUiSurface {
        let mut surface = ChatUiSurface::from_render_model(&self.session.render_model());
        surface.history_panel.visible = self.history_visible;
        surface.history_panel.sessions = self.history_entries.clone();
        surface
    }

    pub(crate) fn draft_text(&self) -> String {
        self.session.draft().text.clone()
    }
}
