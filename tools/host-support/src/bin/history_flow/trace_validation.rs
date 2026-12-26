use super::remote_roundtrip::{require_ack, require_contains, submit_and_wait, wait_ready};
use crate::{
    CODEX, ChatHistoryStore, ChatHostState, ChatOutputExecutor, ChatSession, ChatUiSurface,
    DEADLINE, Error, Instant, ManagedChatHost, POLL_INTERVAL, Path, ProviderManager, time,
};

pub(super) fn same_saved_snapshot(
    before: &katana_chat_ui::ChatSessionSnapshot,
    after: &katana_chat_ui::ChatSessionSnapshot,
) -> bool {
    before.version == after.version
        && before.title == after.title
        && before.messages == after.messages
        && before.outputs == after.outputs
        && before.draft == after.draft
        && before.context_usage == after.context_usage
        && before.account_usage == after.account_usage
        && before.next_message_id == after.next_message_id
        && before.next_output_id == after.next_output_id
        && same_saved_vendor_settings(&before.vendor_state, &after.vendor_state)
}

fn same_saved_vendor_settings(
    before: &katana_chat_ui::VendorUiState,
    after: &katana_chat_ui::VendorUiState,
) -> bool {
    /* WHY: 接続時に再探索される候補一覧は保存値ではないため比較対象から除く。 */
    before.active_vendor_id == after.active_vendor_id
        && before.endpoint == after.endpoint
        && before.selected_model == after.selected_model
        && before.selected_mode == after.selected_mode
        && before.selected_thinking == after.selected_thinking
        && before.selected_permission == after.selected_permission
        && before.pending_permission == after.pending_permission
}

pub(super) fn expected_surface(snapshot: &katana_chat_ui::ChatSessionSnapshot) -> ChatUiSurface {
    let mut session = ChatSession::new();
    session.restore_snapshot(snapshot.clone());
    ChatUiSurface::from_render_model(&session.render_model())
}

pub(super) fn surface_signature(
    messages: &[katana_chat_ui::ChatUiMessageSurface],
) -> Vec<(u64, usize)> {
    messages
        .iter()
        .map(|message| (message.id, message.body.len()))
        .collect()
}

pub(super) fn require_clean_trace() -> Result<(), Box<dyn Error>> {
    let Some(directory) = std::env::var_os("KCU_ACP_RPC_TRACE_DIR") else {
        return Err("KCU_ACP_RPC_TRACE_DIR is required for the Managed history probe".into());
    };
    let failed = std::fs::read_dir(directory)?.any(|entry| {
        entry
            .map(|entry| entry.file_name().to_string_lossy().ends_with(".failed"))
            .unwrap_or(true)
    });
    if failed {
        Err("ACP trace recorder reported a capture failure".into())
    } else {
        Ok(())
    }
}

pub(super) fn require_trace_evidence() -> Result<(), Box<dyn Error>> {
    const EXPECTED_PROMPTS: usize = 3;
    let methods = trace_methods()?;
    if methods
        .iter()
        .filter(|method| **method == "initialize")
        .count()
        < 1
        || methods
            .iter()
            .filter(|method| **method == "session/prompt")
            .count()
            != EXPECTED_PROMPTS
    {
        return Err("ACP trace did not prove three explicit Codex prompts without resend".into());
    }
    Ok(())
}

fn trace_methods() -> Result<Vec<String>, Box<dyn Error>> {
    let directory = std::env::var_os("KCU_ACP_RPC_TRACE_DIR")
        .ok_or("KCU_ACP_RPC_TRACE_DIR is required for the Managed history probe")?;
    std::fs::read_dir(directory)?.try_fold(Vec::new(), |mut methods, entry| {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("codex-acp-")
        {
            let text = std::fs::read_to_string(entry.path())?;
            for line in text.lines() {
                let event = serde_json::from_str::<serde_json::Value>(line)?;
                methods.push(
                    event["method"]
                        .as_str()
                        .ok_or("ACP trace event has no method")?
                        .to_string(),
                );
            }
        }
        Ok::<_, Box<dyn Error>>(methods)
    })
}

pub(super) async fn wait_for_ack(
    host: &ManagedChatHost,
    seq: u64,
) -> Result<kcu_host_support::ManagedHostUpdate, Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        if let Some(update) = host.try_recv()?
            && update.ack_seq >= seq
        {
            return Ok(update);
        }
        if Instant::now() >= deadline {
            return Err("Managed SelectHistory was not acknowledged before the deadline".into());
        }
        time::sleep(POLL_INTERVAL).await;
    }
}

pub(super) async fn first_remote_turn(root: &Path, token: &str) -> Result<(), Box<dyn Error>> {
    let (mut host, mut providers) = ready_manager(root, false).await?;
    providers.select(&mut host, CODEX)?;
    let response = submit_and_wait(
        &mut providers,
        &mut host,
        &format!("Reply exactly {token}. Do not use tools or add any other text."),
    )
    .await?;
    require_contains(
        &response,
        token,
        "first ACP response did not preserve the token",
    )?;
    Ok(())
}

pub(super) async fn restored_remote_turns(root: &Path, token: &str) -> Result<(), Box<dyn Error>> {
    let (mut host, mut providers) = ready_manager(root, true).await?;
    providers.select(&mut host, CODEX)?;
    providers.select(&mut host, CODEX)?;
    let restored = submit_and_wait(
        &mut providers,
        &mut host,
        "From the conversation history, return only the token that starts with KCU_HISTORY_.",
    )
    .await?;
    require_contains(&restored, token, "restored ACP session lost its history")?;
    providers.select(&mut host, CODEX)?;
    let continued = submit_and_wait(
        &mut providers,
        &mut host,
        "Reply exactly KCU_ACP_HISTORY_ACK. Do not mention an earlier token.",
    )
    .await?;
    require_ack(&continued, token)
}

async fn ready_manager(
    root: &Path,
    restored: bool,
) -> Result<(ChatHostState, ProviderManager), Box<dyn Error>> {
    let mut host = host(root)?;
    let mut providers = ProviderManager::new();
    providers.probe(root);
    if restored {
        providers.bind_session_identity(&mut host)?;
    }
    wait_ready(&mut providers, &mut host).await?;
    Ok((host, providers))
}

fn host(root: &Path) -> Result<ChatHostState, Box<dyn Error>> {
    Ok(ChatHostState::new(
        ChatSession::new(),
        ChatHistoryStore::new(root.into()),
        ChatOutputExecutor::new(root.into()),
    )?)
}
