use std::path::Path;

use katana_acp_client::protocol::{AcpPermissionContext, AcpPermissionOption};
use katana_chat_ui::{ChatSession, ChatUiAction, VendorUiState};

use super::{AcpHostBridge, AcpProviderProjection};
use crate::{
    AcpProviderExecutor, AcpProviderProfile, ChatHistoryStore, ChatHostState, ChatOutputExecutor,
};

fn add_generated_output(host: &mut ChatHostState) -> Result<(), Box<dyn std::error::Error>> {
    use katana_chat_ui::{ChatOutputKind, FileCandidateOutput};
    let id = host.session().snapshot().messages[0].id;
    host.session_mut().add_output(
        id,
        ChatOutputKind::FileCandidate(FileCandidateOutput::new(
            "tmp/generated.md",
            "text/markdown",
            "generated </message>&",
        )),
    )?;
    finish_fixture_stream(host)
}

fn add_edited_output(host: &mut ChatHostState) -> Result<(), Box<dyn std::error::Error>> {
    use katana_chat_ui::{ChatOutputKind, DiffCandidateOutput};
    add_streaming_turn(host, "edit document", "")?;
    let id = host
        .session()
        .snapshot()
        .messages
        .last()
        .ok_or("missing assistant")?
        .id;
    host.session_mut().add_output(
        id,
        ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
            "tmp/generated.md",
            "original",
            "updated </conversation-history>&",
            "saved diff",
            "summary",
        )),
    )?;
    Ok(())
}

fn seed_committed_history(
    bridge: &mut AcpHostBridge,
    host: &mut ChatHostState,
) -> Result<(), Box<dyn std::error::Error>> {
    finish_fixture_stream(host)?;
    add_turn(host, "old token", "old answer")?;
    bridge.set_history_context(host);
    bridge.complete_history_context_for_test(host);
    Ok(())
}

fn finish_fixture_stream(host: &mut ChatHostState) -> Result<(), Box<dyn std::error::Error>> {
    host.session_mut().finish_assistant_message()?;
    Ok(())
}

fn add_streaming_turn(
    host: &mut ChatHostState,
    user: &str,
    answer: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    host.session_mut().draft_mut().set_text(user);
    host.session_mut()
        .draft_mut()
        .add_attachment(katana_chat_ui::Attachment::text(
            "saved notes",
            format!("{user} attachment"),
        ));
    host.session_mut().submit_draft()?;
    host.session_mut().start_assistant_stream(answer)?;
    Ok(())
}

fn add_turn(
    host: &mut ChatHostState,
    user: &str,
    answer: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    host.session_mut().draft_mut().set_text(user);
    host.session_mut()
        .draft_mut()
        .add_attachment(katana_chat_ui::Attachment::text(
            "saved notes",
            format!("{user} attachment"),
        ));
    host.session_mut().submit_draft()?;
    host.session_mut().start_assistant_stream(answer)?;
    host.session_mut().finish_assistant_message()?;
    Ok(())
}

fn bridge_and_host(
    root: &Path,
) -> Result<(tokio::runtime::Runtime, AcpHostBridge, ChatHostState), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let result = runtime.block_on(async {
        let profile = AcpProviderProfile::new("codex-cli", "/bin/cat", root);
        let executor = AcpProviderExecutor::connect(profile).map_err(|error| error.to_string())?;
        let bridge = AcpHostBridge::new(executor);
        let mut session = ChatSession::new();
        session.set_provider_configured("codex-cli");
        let mut host = ChatHostState::new(
            session,
            ChatHistoryStore::new(root.to_path_buf()),
            ChatOutputExecutor::new(root.to_path_buf()),
        )
        .map_err(|error| error.to_string())?;
        host.session_mut()
            .start_assistant_stream(String::new())
            .map_err(|error| error.to_string())?;
        host.session_mut().draft_mut().set_text("next draft");
        Ok::<_, String>((bridge, host))
    })?;
    Ok((runtime, result.0, result.1))
}

const RESIDUAL_EVENT_COUNT: usize = 4;

fn residual_projections() -> [AcpProviderProjection; RESIDUAL_EVENT_COUNT] {
    [
        AcpProviderProjection::Text("late text".into()),
        AcpProviderProjection::Thinking("late thinking".into()),
        AcpProviderProjection::Activity(katana_chat_ui::AgentActivityKind::Generating),
        AcpProviderProjection::Permission {
            request_id: super::TEST_PERMISSION_ID,
            context: AcpPermissionContext {
                tool_call_id: "tool-7".into(),
                title: Some("late permission".into()),
                details: vec!["late".into()],
            },
            options: vec![AcpPermissionOption {
                option_id: "allow".into(),
                name: "Allow".into(),
            }],
        },
    ]
}

mod provider_cancellation_tests;
mod provider_history_tests;
mod provider_state_tests;
