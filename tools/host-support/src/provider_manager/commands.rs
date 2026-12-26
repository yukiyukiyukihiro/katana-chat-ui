use crate::{AcpProviderProjection, ChatHostError, ChatHostState};

use super::{KATANAGENT_ID, ProviderManager, ProviderSlot};

impl ProviderManager {
    pub fn select(
        &mut self,
        host: &mut ChatHostState,
        vendor_id: &str,
    ) -> Result<(), ChatHostError> {
        if selection_is_blocked(
            self.active_vendor_id.as_deref(),
            vendor_id,
            host.session().render_model().input.can_cancel,
            host.session()
                .vendor_ui_state()
                .pending_permission
                .is_some(),
        ) {
            return Err(ChatHostError::Provider(
                "Stop or respond to the active provider before selecting another provider".into(),
            ));
        }
        let models = self.inventory.ready_models(vendor_id).ok_or_else(|| {
            ChatHostError::Provider(format!("ACP provider is unavailable: {vendor_id}"))
        })?;
        if vendor_id == KATANAGENT_ID {
            self.select_katan(host, models)?;
        } else {
            self.apply_to_active(host, vendor_id, AcpProviderProjection::Ready { models })?;
        }
        self.active_vendor_id = Some(vendor_id.to_string());
        self.clear_restored_model();
        self.install_history_context(host);
        self.sync_inventory(host);
        host.persist()
    }

    pub async fn submit(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        if host.session().render_model().input.can_cancel {
            return Err(ChatHostError::Provider(
                "Stop the active provider before submitting another message".into(),
            ));
        }
        if self.restored_model_is_pending() {
            return Err(ChatHostError::Provider(
                "restored model is still reconnecting".into(),
            ));
        }
        if self.active_vendor_id.as_deref() == Some(KATANAGENT_ID) {
            self.submit_katan(host).await
        } else {
            self.active_bridge_mut()?.submit(host).await
        }
    }

    pub async fn stop(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        if self.active_vendor_id.as_deref() == Some(KATANAGENT_ID) {
            self.stop_katan(host).await
        } else {
            self.active_bridge_mut()?.stop(host).await
        }
    }

    pub async fn respond_permission(
        &mut self,
        host: &mut ChatHostState,
        request_id: u64,
        decision: crate::AcpPermissionDecision,
    ) -> Result<(), ChatHostError> {
        self.active_bridge_mut()?
            .respond_permission(host, request_id, decision)
            .await
    }

    pub(super) async fn flush_pending_cancellations(
        &mut self,
    ) -> Result<Vec<super::ProviderPollEvent>, ChatHostError> {
        let mut pending = std::mem::take(&mut self.pending_cancellations);
        let mut events = Vec::new();
        while let Some(request) = pending.pop() {
            let result = match self.slots.get(&request.vendor_id) {
                Some(ProviderSlot::Acp(slot)) => {
                    slot.bridge.cancel_permission(request.request_id).await
                }
                Some(ProviderSlot::Katan(_)) => Err(ChatHostError::Provider(
                    "KatanAgent does not use ACP permissions".into(),
                )),
                None => Err(ChatHostError::Provider(format!(
                    "ACP slot disappeared: {}",
                    request.vendor_id
                ))),
            };
            if let Err(error) = result {
                pending.push(request);
                self.pending_cancellations = pending;
                return Err(error);
            }
            self.slots.remove(&request.vendor_id);
            events.push(super::event(
                &request.vendor_id,
                super::ProviderPollKind::CancelledInactivePermission,
            ));
        }
        Ok(events)
    }

    fn active_bridge_mut(&mut self) -> Result<&mut crate::AcpHostBridge, ChatHostError> {
        let vendor_id = self
            .active_vendor_id
            .clone()
            .ok_or_else(no_active_provider)?;
        self.slots
            .get_mut(&vendor_id)
            .and_then(|slot| match slot {
                ProviderSlot::Acp(slot) => Some(&mut slot.bridge),
                ProviderSlot::Katan(_) => None,
            })
            .ok_or_else(no_active_provider)
    }

    fn active_bridge(&self) -> Result<&crate::AcpHostBridge, ChatHostError> {
        let vendor_id = self
            .active_vendor_id
            .as_deref()
            .ok_or_else(no_active_provider)?;
        self.slots
            .get(vendor_id)
            .and_then(|slot| match slot {
                ProviderSlot::Acp(slot) => Some(&slot.bridge),
                ProviderSlot::Katan(_) => None,
            })
            .ok_or_else(no_active_provider)
    }
}

fn no_active_provider() -> ChatHostError {
    ChatHostError::Provider("No active ACP provider is ready".into())
}

fn selection_is_blocked(
    active_vendor_id: Option<&str>,
    requested_vendor_id: &str,
    is_streaming: bool,
    has_pending_permission: bool,
) -> bool {
    active_vendor_id.is_some_and(|active| active != requested_vendor_id)
        && (is_streaming || has_pending_permission)
}

mod model;
#[cfg(test)]
mod tests;
