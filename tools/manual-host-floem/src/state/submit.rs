use super::*;

impl ManualFloemState {
    pub(crate) fn start_submit(&mut self, text: String) -> Option<ManualProviderJob> {
        match self.try_start_submit(text) {
            Ok(job) => {
                self.last_event = format!("送信しました: {} 応答待ち", job.vendor_id);
                self.persist_history();
                Some(job)
            }
            Err(error) => {
                self.last_event = format!("送信失敗: {error}");
                None
            }
        }
    }

    pub(super) fn try_start_submit(&mut self, text: String) -> Result<ManualProviderJob, String> {
        self.ensure_submit_can_start()?;
        let vendor_state = self.session.vendor_ui_state().clone();
        self.ensure_provider_available(&vendor_state.active_vendor_id)?;
        self.providers.validate_model(
            &vendor_state.active_vendor_id,
            vendor_state.selected_model.as_deref(),
        )?;
        let execution = self.provider_execution(&vendor_state.active_vendor_id)?;
        self.session.draft_mut().set_text(text);
        let prompt = Self::provider_prompt(self.session.draft());
        self.session
            .submit_draft()
            .map_err(|error| error.to_string())?;
        let assistant_id = self.start_assistant_response(&vendor_state)?;
        self.active_assistant_message_id = Some(assistant_id);
        Self::provider_job(assistant_id, vendor_state, execution, prompt)
    }

    pub(super) fn ensure_submit_can_start(&self) -> Result<(), String> {
        if self.active_assistant_message_id.is_some() {
            return Err("provider response is already running".to_string());
        }
        Ok(())
    }

    pub(super) fn ensure_provider_available(&self, vendor_id: &str) -> Result<(), String> {
        if vendor_id.is_empty() {
            return Err("provider is not configured".to_string());
        }
        if let Some(reason) = self.providers.unavailable_reason_for(vendor_id) {
            return Err(reason);
        }
        if self.providers.contains(vendor_id) {
            return Ok(());
        }
        Err(format!("provider is not available: {vendor_id}"))
    }

    pub(super) fn provider_execution(
        &self,
        vendor_id: &str,
    ) -> Result<ManualProviderExecution, String> {
        self.providers
            .execution_for(vendor_id)
            .ok_or_else(|| format!("provider execution is not configured: {vendor_id}"))
    }

    pub(super) fn start_assistant_response(
        &mut self,
        vendor_state: &VendorUiState,
    ) -> Result<u64, String> {
        match Self::thinking_log_start(vendor_state) {
            Some(thinking) => self
                .session
                .start_assistant_stream_with_thinking(String::new(), thinking),
            None => self.session.start_assistant_stream(String::new()),
        }
        .map_err(|error| error.to_string())
    }

    pub(super) fn provider_job(
        assistant_id: u64,
        vendor_state: VendorUiState,
        execution: ManualProviderExecution,
        prompt: String,
    ) -> Result<ManualProviderJob, String> {
        Ok(ManualProviderJob {
            assistant_message_id: assistant_id,
            vendor_id: vendor_state.active_vendor_id,
            execution,
            endpoint: vendor_state.endpoint,
            model: vendor_state.selected_model,
            thinking: vendor_state.selected_thinking,
            permission: vendor_state.selected_permission,
            prompt,
            cwd: current_working_dir()?,
        })
    }

    pub(super) fn thinking_log_start(state: &VendorUiState) -> Option<ThinkingLog> {
        if thinking_is_disabled(state) {
            return None;
        }
        Some(ThinkingLog::running("Thinking", Vec::new()))
    }
}
