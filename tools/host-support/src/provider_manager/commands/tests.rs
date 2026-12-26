use super::super::{AcpSlot, ProviderManager, ProviderSlot, RestoredModelSelection};
use super::selection_is_blocked;
use crate::{
    AcpHostBridge, AcpProviderExecutor, AcpProviderModel, AcpProviderProfile, ChatHistoryStore,
    ChatHostState, ChatOutputExecutor,
};
use katana_chat_ui::{ChatSession, ProviderConnectionState, VendorUiState};

fn complete_active_history_for_test(
    manager: &mut ProviderManager,
    host: &ChatHostState,
) -> Result<(), Box<dyn std::error::Error>> {
    let Some(vendor_id) = manager.active_vendor_id.clone() else {
        return Err("missing active provider".into());
    };
    let Some(ProviderSlot::Acp(slot)) = manager.slots.get_mut(&vendor_id) else {
        return Err("missing active ACP slot".into());
    };
    slot.bridge.complete_history_context_for_test(host);
    Ok(())
}

fn history_host(root: &std::path::Path) -> Result<ChatHostState, Box<dyn std::error::Error>> {
    let mut host = host(root, "codex-cli")?;
    host.session_mut().set_provider_configured("codex-cli");
    host.session_mut()
        .draft_mut()
        .add_attachment(katana_chat_ui::Attachment::text(
            "previous notes",
            "previous attachment text",
        ));
    host.session_mut()
        .draft_mut()
        .add_attachment(katana_chat_ui::Attachment::file(
            katana_chat_ui::FileResource::new(
                "file://tmp/previous.txt",
                "text/plain",
                "previous saved file",
                "previous saved file".len() as u64,
            ),
        ));
    append_turn(&mut host, "previous question", "previous answer")?;
    Ok(host)
}

fn append_turn(
    host: &mut ChatHostState,
    question: &str,
    answer: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    host.session_mut().draft_mut().set_text(question);
    host.session_mut().submit_draft()?;
    host.session_mut().start_assistant_stream(answer)?;
    host.session_mut().finish_assistant_message()?;
    Ok(())
}

fn acp_slots(root: &std::path::Path) -> Result<ProviderManager, Box<dyn std::error::Error>> {
    let mut manager = ProviderManager::new();
    for vendor_id in ["codex-cli", "claude-code"] {
        let profile = AcpProviderProfile::new(vendor_id, "/bin/cat", root);
        let bridge = AcpHostBridge::new(AcpProviderExecutor::connect(profile)?);
        manager.slots.insert(
            vendor_id.into(),
            ProviderSlot::Acp(Box::new(AcpSlot { bridge })),
        );
        manager
            .inventory
            .ready(vendor_id, vec![acp_model(vendor_id)]);
    }
    Ok(manager)
}

fn acp_model(vendor_id: &str) -> AcpProviderModel {
    AcpProviderModel {
        config_id: format!("{vendor_id}-config"),
        id: format!("{vendor_id}-model"),
        name: format!("{vendor_id} model"),
        selected: true,
    }
}

fn pending_context(
    manager: &ProviderManager,
    vendor_id: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    let Some(ProviderSlot::Acp(slot)) = manager.slots.get(vendor_id) else {
        return Err(format!("missing ACP slot: {vendor_id}").into());
    };
    slot.bridge
        .pending_history_text_for_test()
        .ok_or_else(|| format!("missing history context: {vendor_id}").into())
}

fn host(
    root: &std::path::Path,
    vendor_id: &str,
) -> Result<ChatHostState, Box<dyn std::error::Error>> {
    let mut session = ChatSession::new();
    session.set_vendor_ui_state(VendorUiState::for_vendor(vendor_id));
    ChatHostState::new(
        session,
        ChatHistoryStore::new(root.into()),
        ChatOutputExecutor::new(root.into()),
    )
    .map_err(Into::into)
}

mod selection;

mod restore;
