use super::{complete, config_rejected, connecting, fail};
use crate::{AcpProviderModel, ChatHistoryStore, ChatHostState, ChatOutputExecutor};
use katana_acp_client::protocol::{AcpPermissionContext, AcpPermissionOption};
use katana_chat_ui::{ChatSession, ProviderConnectionState, VendorUiState};

use super::super::permission;

fn host() -> Result<ChatHostState, Box<dyn std::error::Error>> {
    let root = std::env::temp_dir().join(ChatHistoryStore::new_session_id());
    let mut session = ChatSession::new();
    session.set_provider_configured("codex-cli");
    session.set_vendor_ui_state(VendorUiState::for_vendor("codex-cli"));
    Ok(ChatHostState::new(
        session,
        ChatHistoryStore::new(root.clone()),
        ChatOutputExecutor::new(root),
    )?)
}

fn active_host_with_permission() -> Result<ChatHostState, Box<dyn std::error::Error>> {
    let mut host = host()?;
    host.session_mut().set_provider_configured("codex-cli");
    host.session_mut().set_vendor_ui_state(
        VendorUiState::for_vendor("codex-cli")
            .with_models(vec!["model-a".into(), "model-b".into()], "model-a"),
    );
    host.session_mut().start_assistant_stream(String::new())?;
    project(&mut host);
    Ok(host)
}

fn project(host: &mut ChatHostState) {
    let mut queue = permission::PendingPermissionQueue::default();
    permission::enqueue(
        host,
        &mut queue,
        super::super::TEST_PERMISSION_ID,
        context(),
        options(),
    );
}

fn assert_active_state(host: &ChatHostState) {
    assert_eq!(
        host.session().render_model().provider,
        ProviderConnectionState::Configured("codex-cli".into())
    );
    assert_eq!(
        host.session().vendor_ui_state().selected_model.as_deref(),
        Some("model-a")
    );
    assert!(
        host.session()
            .vendor_ui_state()
            .pending_permission
            .is_some()
    );
    assert!(host.session().render_model().input.can_cancel);
}

fn options() -> Vec<AcpPermissionOption> {
    vec![AcpPermissionOption {
        option_id: "allow".to_string(),
        name: "Allow".to_string(),
    }]
}

fn context() -> AcpPermissionContext {
    AcpPermissionContext {
        tool_call_id: "tool-7".into(),
        title: Some("Run command".into()),
        details: vec!["command: cat ./README.md".into()],
    }
}

fn model() -> AcpProviderModel {
    AcpProviderModel {
        config_id: "model".to_string(),
        id: "model-a".to_string(),
        name: "Model A".to_string(),
        selected: true,
    }
}

mod lifecycle_model_tests;
mod lifecycle_permission_tests;
