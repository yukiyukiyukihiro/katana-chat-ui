use super::{ChatHostError, ChatHostState, KATANAGENT_ID, ProviderManager, no_active_provider};

impl ProviderManager {
    pub async fn select_model(
        &mut self,
        host: &mut ChatHostState,
        model_id: &str,
    ) -> Result<(), ChatHostError> {
        let restored_model_pending = self.restored_model_is_pending();
        let is_katanagent = self.active_vendor_id.as_deref() == Some(KATANAGENT_ID);
        if !is_katanagent
            && self
                .active_vendor_id
                .as_deref()
                .is_some_and(|vendor_id| self.restored_model_confirmation(vendor_id).is_some())
        {
            return Err(ChatHostError::Provider(
                "restored model selection is awaiting agent confirmation".into(),
            ));
        }
        let result = if is_katanagent {
            self.katan_slot_mut()?.select_model(model_id)
        } else {
            self.active_bridge()?.select_model_id(model_id).await
        };
        if result.is_ok() {
            self.model_selection_queued(host, model_id, restored_model_pending, is_katanagent)?;
        }
        result
    }

    pub(super) fn model_selection_queued(
        &mut self,
        host: &mut ChatHostState,
        model_id: &str,
        restored_model_pending: bool,
        is_katanagent: bool,
    ) -> Result<(), ChatHostError> {
        if restored_model_pending && !is_katanagent {
            let vendor_id = self
                .active_vendor_id
                .clone()
                .ok_or_else(no_active_provider)?;
            let model = self
                .inventory
                .ready_models(&vendor_id)
                .and_then(|models| models.into_iter().find(|model| model.id == model_id));
            let Some(model) = model else {
                let reason = format!("restored model selection cannot be confirmed: {model_id}");
                self.block_restored_model(reason.clone());
                host.session_mut().set_provider_missing(reason.clone());
                host.persist()?;
                return Err(ChatHostError::Provider(reason));
            };
            self.await_restored_model_confirmation(&vendor_id, model.config_id, model_id.into());
            host.session_mut().set_provider_missing(format!(
                "model selection is awaiting agent confirmation: {model_id}"
            ));
            host.persist()?;
        } else {
            self.clear_restored_model();
            if restored_model_pending {
                self.restore_connection_after_model_selection(host);
                host.persist()?;
            }
        }
        Ok(())
    }

    pub(super) fn restore_connection_after_model_selection(&self, host: &mut ChatHostState) {
        if let Some(vendor_id) = self.active_vendor_id.as_deref() {
            host.session_mut().set_provider_configured(vendor_id);
        }
    }
}
