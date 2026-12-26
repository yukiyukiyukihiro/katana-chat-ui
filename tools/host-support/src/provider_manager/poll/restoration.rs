use super::{
    ChatHostError, ChatHostState, ProviderManager, ProviderPollEvent, ProviderPollKind, event,
};

impl ProviderManager {
    pub(super) fn confirm_restored_model(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        config_id: &str,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        if self.active_vendor_id.as_deref() != Some(vendor_id) {
            events.push(event(vendor_id, ProviderPollKind::IgnoredFromInactive));
            return Ok(());
        }
        let Some((expected_config, expected_model)) = self.restored_model_confirmation(vendor_id)
        else {
            events.push(event(vendor_id, ProviderPollKind::AppliedToActive));
            return Ok(());
        };
        if config_id != expected_config {
            events.push(event(vendor_id, ProviderPollKind::AppliedToActive));
            return Ok(());
        }

        self.complete_restored_model_confirmation(
            host,
            vendor_id,
            &expected_config,
            &expected_model,
            events,
        )
    }

    pub(super) fn complete_restored_model_confirmation(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        expected_config: &str,
        expected_model: &str,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        let models = self.inventory.ready_models(vendor_id).unwrap_or_default();
        let selected_model = models
            .iter()
            .find(|model| model.config_id == expected_config && model.selected);
        if selected_model.is_some_and(|model| model.id == expected_model) {
            self.clear_restored_model();
            host.provider_ready(vendor_id, &models, false);
            events.push(event(vendor_id, ProviderPollKind::AppliedToActive));
            return Ok(());
        }

        let reason = match selected_model {
            Some(model) => format!(
                "restored model confirmation mismatch: requested {expected_model}, agent selected {}",
                model.id
            ),
            None => format!(
                "restored model confirmation missing: agent did not select {expected_model}"
            ),
        };
        self.block_restored_model(reason.clone());
        host.session_mut().set_provider_missing(reason.clone());
        host.persist()?;
        Err(ChatHostError::Provider(reason))
    }

    pub(super) fn reject_restored_model(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        message: String,
    ) -> Result<(), ChatHostError> {
        let (_, model_id) = self
            .restored_model_confirmation(vendor_id)
            .ok_or_else(|| ChatHostError::Provider("restored model state disappeared".into()))?;
        let reason = format!("restored model {model_id} was rejected: {message}");
        self.block_restored_model(reason.clone());
        host.session_mut().set_provider_missing(reason.clone());
        host.persist()?;
        Err(ChatHostError::Provider(reason))
    }

    pub(in crate::provider_manager) fn set_restored_model_ready_state(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
    ) {
        let Some(models) = self.inventory.ready_models(vendor_id) else {
            return;
        };
        match self.restored_model_ready(vendor_id, &models) {
            Some(Ok(_)) => host
                .session_mut()
                .set_provider_missing("restored model is being applied"),
            Some(Err(reason)) => host.session_mut().set_provider_missing(reason),
            None => {}
        }
    }

    pub(in crate::provider_manager) async fn flush_restored_model_application(
        &mut self,
        host: &mut ChatHostState,
    ) -> Result<(), ChatHostError> {
        let Some((vendor_id, model_id)) = self.restored_model_application() else {
            return Ok(());
        };
        if self.active_vendor_id.as_deref() != Some(vendor_id.as_str()) {
            return Ok(());
        }
        match self.select_model(host, &model_id).await {
            Ok(()) => {}
            Err(error) => {
                let reason = format!("restored model could not be applied: {model_id}: {error}");
                self.block_restored_model(reason.clone());
                host.session_mut().set_provider_missing(reason);
            }
        }
        host.persist()
    }
}
