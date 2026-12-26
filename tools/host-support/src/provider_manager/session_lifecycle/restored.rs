use super::{AcpProviderModel, ProviderManager, RestoredModelSelection};

impl ProviderManager {
    pub(in crate::provider_manager) fn restored_model_ready(
        &mut self,
        vendor_id: &str,
        models: &[AcpProviderModel],
    ) -> Option<Result<String, String>> {
        if let Some(reason) = self.restored_model_block_reason(vendor_id) {
            return Some(Err(reason));
        }
        if self.restored_model_is_applying(vendor_id)
            || self.restored_model_is_awaiting_confirmation(vendor_id)
        {
            return Some(Err("restored model is awaiting agent confirmation".into()));
        }
        let model_id = self.restored_model_waiting_id(vendor_id)?;
        if let Some(model) = models.iter().find(|model| model.id == model_id) {
            self.restored_model = Some(RestoredModelSelection::Applying {
                vendor_id: vendor_id.into(),
                model_id: model_id.clone(),
                config_id: model.config_id.clone(),
            });
            Some(Ok(model_id))
        } else {
            let reason = format!("restored model is unavailable: {model_id}");
            self.restored_model = Some(RestoredModelSelection::Blocked {
                vendor_id: vendor_id.into(),
                reason: reason.clone(),
            });
            Some(Err(reason))
        }
    }

    pub(super) fn restored_model_block_reason(&self, vendor_id: &str) -> Option<String> {
        match self.restored_model.as_ref()? {
            RestoredModelSelection::Blocked {
                vendor_id: restored,
                reason,
            } if restored == vendor_id => Some(reason.clone()),
            _ => None,
        }
    }

    pub(super) fn restored_model_waiting_id(&self, vendor_id: &str) -> Option<String> {
        match self.restored_model.as_ref()? {
            RestoredModelSelection::Waiting {
                vendor_id: restored,
                model_id,
            } if restored == vendor_id => Some(model_id.clone()),
            _ => None,
        }
    }

    pub(super) fn restored_model_is_applying(&self, vendor_id: &str) -> bool {
        matches!(
            self.restored_model.as_ref(),
            Some(RestoredModelSelection::Applying { vendor_id: restored, .. })
                if restored == vendor_id
        )
    }

    pub(in crate::provider_manager) fn restored_model_application(
        &self,
    ) -> Option<(String, String)> {
        match self.restored_model.as_ref()? {
            RestoredModelSelection::Applying {
                vendor_id,
                model_id,
                ..
            } => Some((vendor_id.clone(), model_id.clone())),
            _ => None,
        }
    }

    pub(in crate::provider_manager) fn restored_model_confirmation(
        &self,
        vendor_id: &str,
    ) -> Option<(String, String)> {
        match self.restored_model.as_ref()? {
            RestoredModelSelection::AwaitingConfirmation {
                vendor_id: restored,
                model_id,
                config_id,
            } if restored == vendor_id => Some((config_id.clone(), model_id.clone())),
            _ => None,
        }
    }

    pub(in crate::provider_manager) fn await_restored_model_confirmation(
        &mut self,
        vendor_id: &str,
        config_id: String,
        model_id: String,
    ) {
        self.restored_model = Some(RestoredModelSelection::AwaitingConfirmation {
            vendor_id: vendor_id.into(),
            model_id,
            config_id,
        });
    }

    pub(in crate::provider_manager) fn block_restored_model(&mut self, reason: String) {
        let vendor_id = match self.restored_model.as_ref() {
            Some(RestoredModelSelection::Applying { vendor_id, .. })
            | Some(RestoredModelSelection::AwaitingConfirmation { vendor_id, .. }) => {
                vendor_id.clone()
            }
            _ => return,
        };
        self.restored_model = Some(RestoredModelSelection::Blocked { vendor_id, reason });
    }

    pub(in crate::provider_manager) fn should_preserve_restored_model(
        &self,
        vendor_id: &str,
    ) -> bool {
        matches!(
            self.restored_model.as_ref(),
            Some(RestoredModelSelection::Waiting { vendor_id: restored, .. }
                | RestoredModelSelection::Applying { vendor_id: restored, .. }
                | RestoredModelSelection::AwaitingConfirmation { vendor_id: restored, .. }
                | RestoredModelSelection::Blocked { vendor_id: restored, .. })
                if restored == vendor_id
        )
    }

    pub(super) fn restored_model_is_awaiting_confirmation(&self, vendor_id: &str) -> bool {
        matches!(
            self.restored_model.as_ref(),
            Some(RestoredModelSelection::AwaitingConfirmation { vendor_id: restored, .. })
                if restored == vendor_id
        )
    }

    pub(in crate::provider_manager) fn clear_restored_model(&mut self) {
        self.restored_model = None;
    }

    pub(in crate::provider_manager) fn restored_model_is_pending(&self) -> bool {
        self.restored_model.is_some()
    }
}
