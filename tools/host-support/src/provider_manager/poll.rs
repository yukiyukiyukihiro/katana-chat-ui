use crate::{AcpProviderProjection, ChatHostError, ChatHostState};

use super::{
    PendingCancellation, ProviderManager, ProviderPollEvent, ProviderPollKind, ProviderSlot,
    ProviderSlotEvent, event,
    routing::{ProjectionRoute, route},
};

impl ProviderManager {
    pub(super) fn handle_slot_event(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        event: ProviderSlotEvent,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        match event {
            ProviderSlotEvent::Acp(projection) => {
                self.handle_projection(host, vendor_id, projection, events)
            }
            ProviderSlotEvent::Katan(event) => self.handle_katan_event(host, event, events),
        }
    }

    pub(super) fn handle_projection(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        projection: AcpProviderProjection,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        if let AcpProviderProjection::ConfigUpdated { config_id } = &projection {
            return self.confirm_restored_model(host, vendor_id, config_id, events);
        }
        if let AcpProviderProjection::ConfigRejected { config_id, message } = &projection
            && self
                .restored_model_confirmation(vendor_id)
                .is_some_and(|(expected_config, _)| expected_config == *config_id)
        {
            return self.reject_restored_model(host, vendor_id, message.clone());
        }
        match route(self.active_vendor_id.as_deref(), vendor_id, &projection) {
            ProjectionRoute::Ready => self.record_ready(host, vendor_id, projection, events),
            ProjectionRoute::ApplyActive => self.apply_active(host, vendor_id, projection, events),
            ProjectionRoute::IgnoreInactive => {
                self.ignore_inactive(host, vendor_id, projection, events)
            }
            ProjectionRoute::CancelInactivePermission => {
                self.stop_inactive_permission(host, vendor_id, projection, events)
            }
        }
    }

    fn record_ready(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        projection: AcpProviderProjection,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        let AcpProviderProjection::Ready { models } = projection else {
            return Ok(());
        };
        self.inventory.ready(vendor_id, models.clone());
        if self.active_vendor_id.as_deref() == Some(vendor_id) {
            self.apply_ready_to_active(host, vendor_id, models)?;
        }
        self.set_restored_model_ready_state(host, vendor_id);
        self.sync_inventory(host);
        events.push(event(vendor_id, ProviderPollKind::Ready));
        Ok(())
    }

    fn apply_active(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        projection: AcpProviderProjection,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        let unavailable = unavailable_reason(&projection);
        self.apply_to_active(host, vendor_id, projection)?;
        if let Some(reason) = unavailable {
            self.inventory.unavailable(vendor_id, reason);
            self.sync_inventory(host);
            events.push(event(vendor_id, ProviderPollKind::Unavailable));
        } else {
            events.push(event(vendor_id, ProviderPollKind::AppliedToActive));
        }
        Ok(())
    }

    fn ignore_inactive(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        projection: AcpProviderProjection,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        if let Some(reason) = unavailable_reason(&projection) {
            self.inventory.unavailable(vendor_id, reason);
            self.sync_inventory(host);
            events.push(event(vendor_id, ProviderPollKind::Unavailable));
        } else {
            events.push(event(vendor_id, ProviderPollKind::IgnoredFromInactive));
        }
        Ok(())
    }

    fn stop_inactive_permission(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        projection: AcpProviderProjection,
        events: &mut Vec<ProviderPollEvent>,
    ) -> Result<(), ChatHostError> {
        let AcpProviderProjection::Permission { request_id, .. } = projection else {
            return Ok(());
        };
        self.pending_cancellations.push(PendingCancellation {
            vendor_id: vendor_id.to_string(),
            request_id,
        });
        self.inventory
            .stopped(vendor_id, "non-active ACP permission request");
        self.sync_inventory(host);
        events.push(event(
            vendor_id,
            ProviderPollKind::InactivePermissionPending,
        ));
        Ok(())
    }

    pub(super) fn apply_to_active(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        projection: AcpProviderProjection,
    ) -> Result<(), ChatHostError> {
        let slot = self
            .slots
            .get_mut(vendor_id)
            .ok_or_else(|| ChatHostError::Provider(format!("ACP slot disappeared: {vendor_id}")))?;
        let ProviderSlot::Acp(slot) = slot else {
            return Err(ChatHostError::Provider(format!(
                "ACP projection sent to direct provider: {vendor_id}"
            )));
        };
        slot.bridge.apply_projection(host, projection)
    }

    fn apply_ready_to_active(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
        models: Vec<crate::AcpProviderModel>,
    ) -> Result<(), ChatHostError> {
        let preserve_restored_model = self.should_preserve_restored_model(vendor_id);
        let slot = self
            .slots
            .get_mut(vendor_id)
            .ok_or_else(|| ChatHostError::Provider(format!("ACP slot disappeared: {vendor_id}")))?;
        let ProviderSlot::Acp(slot) = slot else {
            return Err(ChatHostError::Provider(format!(
                "ACP projection sent to direct provider: {vendor_id}"
            )));
        };
        if preserve_restored_model {
            slot.bridge.apply_restored_ready_projection(host, models)
        } else {
            slot.bridge
                .apply_projection(host, AcpProviderProjection::Ready { models })
        }
    }

    pub(super) fn sync_inventory(&self, host: &mut ChatHostState) {
        let mut vendor = host.session.vendor_ui_state().clone();
        vendor.available_vendor_ids = self.inventory.available_vendor_ids();
        host.session.set_vendor_ui_state(vendor);
    }
}

fn unavailable_reason(projection: &AcpProviderProjection) -> Option<String> {
    match projection {
        AcpProviderProjection::Unavailable(reason) | AcpProviderProjection::Failed(reason) => {
            Some(reason.clone())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;

mod restoration;
