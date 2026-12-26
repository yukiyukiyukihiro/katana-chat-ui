use crate::{AcpPermissionDecision, AcpProviderModel, ChatHostError, ChatHostState};

use super::{ProviderInventory, ProviderManager, RestoredModelSelection};

impl ProviderManager {
    /// 現在の会話に属する provider transport と未処理 event を破棄する。
    pub async fn begin_session_boundary(
        &mut self,
        host: &mut ChatHostState,
    ) -> Result<(), ChatHostError> {
        self.cancel_active_work(host).await?;
        self.discard_slots();
        self.probe(self.workspace_root.clone());
        self.sync_inventory(host);
        host.persist()
    }

    pub fn bind_session_identity(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        let vendor_id = host.session().vendor_ui_state().active_vendor_id.clone();
        self.active_vendor_id = self
            .slots
            .contains_key(&vendor_id)
            .then_some(vendor_id.clone());
        self.restore_model_selection(host, &vendor_id);
        self.install_history_context(host);
        self.set_restored_connection_state(host, &vendor_id);
        self.sync_inventory(host);
        host.persist()
    }

    async fn cancel_active_work(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        if let Some(request) = host.session().vendor_ui_state().pending_permission.clone() {
            self.respond_permission(host, request.request_id, AcpPermissionDecision::Cancelled)
                .await?;
        }
        if host.session().render_model().input.can_cancel {
            self.stop(host).await?;
        }
        Ok(())
    }

    pub(super) fn discard_slots(&mut self) {
        self.slots.clear();
        self.inventory = ProviderInventory::default();
        self.restored_model = None;
        self.pending_cancellations.clear();
    }

    pub(super) fn install_history_context(&mut self, host: &ChatHostState) {
        let Some(vendor_id) = self.active_vendor_id.clone() else {
            return;
        };
        let Some(super::ProviderSlot::Acp(slot)) = self.slots.get_mut(&vendor_id) else {
            return;
        };
        slot.bridge.set_history_context(host);
    }

    fn set_restored_connection_state(&self, host: &mut ChatHostState, vendor_id: &str) {
        let reason = if self.active_vendor_id.is_some() {
            "provider is reconnecting".into()
        } else if vendor_id.is_empty() {
            "provider is not configured".into()
        } else {
            format!("restored provider is unavailable: {vendor_id}")
        };
        host.session_mut().set_provider_missing(reason);
    }

    fn restore_model_selection(&mut self, host: &ChatHostState, vendor_id: &str) {
        self.restored_model =
            host.session()
                .vendor_ui_state()
                .selected_model
                .clone()
                .map(|model_id| RestoredModelSelection::Waiting {
                    vendor_id: vendor_id.into(),
                    model_id,
                });
    }
}

#[cfg(test)]
mod tests;

mod restored;
