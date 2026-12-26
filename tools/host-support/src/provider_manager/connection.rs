use super::{
    AcpHostBridge, AcpProviderExecutor, AcpProviderProfile, AcpSlot, KATANAGENT_ID, KatanSlot,
    Path, ProviderManager, ProviderPollEvent, ProviderPollKind, ProviderSlot, ProviderSlotEvent,
    event, provider_error,
};

impl ProviderManager {
    pub(super) fn connect(
        &mut self,
        vendor_id: &str,
        root: &Path,
        events: &mut Vec<ProviderPollEvent>,
    ) {
        let result = AcpProviderProfile::for_vendor(vendor_id, root.to_path_buf())
            .and_then(|profile| AcpProviderExecutor::connect(profile).map_err(provider_error));
        match result {
            Ok(executor) => {
                self.slots.insert(
                    vendor_id.to_string(),
                    ProviderSlot::Acp(Box::new(AcpSlot {
                        bridge: AcpHostBridge::new(executor),
                    })),
                );
                self.inventory.connecting(vendor_id);
            }
            Err(error) => {
                self.inventory.unavailable(vendor_id, error.to_string());
                events.push(event(vendor_id, ProviderPollKind::Unavailable));
            }
        }
    }

    pub(super) fn connect_katanagent(&mut self) {
        let endpoint = std::env::var("KCU_OLLAMA_ENDPOINT")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "http://localhost:11434".into());
        self.inventory.connecting(KATANAGENT_ID);
        self.slots.insert(
            KATANAGENT_ID.into(),
            ProviderSlot::Katan(KatanSlot::probe(endpoint)),
        );
    }

    pub(super) fn next_slot_event(&mut self, vendor_id: &str) -> Option<ProviderSlotEvent> {
        match self.slots.get_mut(vendor_id)? {
            ProviderSlot::Acp(slot) => slot
                .bridge
                .try_next_projection()
                .map(ProviderSlotEvent::Acp),
            ProviderSlot::Katan(slot) => slot.try_next_event().map(ProviderSlotEvent::Katan),
        }
    }
}
