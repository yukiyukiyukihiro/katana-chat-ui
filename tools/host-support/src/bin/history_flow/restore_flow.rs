use super::remote_roundtrip::continuity_token;
use super::trace_validation::{
    expected_surface, first_remote_turn, require_clean_trace, require_trace_evidence,
    restored_remote_turns, same_saved_snapshot, surface_signature, wait_for_ack,
};
use crate::{
    CODEX, ChatHistoryStore, ChatUiAction, ChatUiSurface, DEADLINE, Error, Instant,
    ManagedChatHost, ManagedHostCommand, POLL_INTERVAL, Path, time,
};

pub(crate) struct HistoryProbe;
impl HistoryProbe {
    pub(crate) async fn run() -> Result<(), Box<dyn Error>> {
        require_empty_trace()?;
        require_clean_trace()?;
        let root = tempfile::tempdir()?;
        let token = continuity_token();
        first_remote_turn(root.path(), &token).await?;
        managed_history_selection(root.path()).await?;
        restored_remote_turns(root.path(), &token).await?;
        require_clean_trace()?;
        require_trace_evidence()?;
        println!("ACP history restore probe passed");
        Ok(())
    }
}

async fn managed_history_selection(root: &Path) -> Result<(), Box<dyn Error>> {
    let history = ChatHistoryStore::new(root.into());
    let record = history
        .list()?
        .into_iter()
        .next()
        .ok_or("saved ACP history is unavailable")?;
    let session_id = record.session_id;
    let raw_snapshot = record.snapshot;
    exercise_boundaries(root, &session_id, &raw_snapshot).await?;
    let restored = history
        .load(&session_id)?
        .ok_or("selected history disappeared")?;
    let expected_raw = snapshot_with_draft(raw_snapshot, "draft before Managed NewChat");
    if !same_saved_snapshot(&expected_raw, &restored.snapshot) {
        return Err("Managed SelectHistory changed saved snapshot fields".into());
    }
    require_clean_trace()?;
    Ok(())
}

async fn exercise_boundaries(
    root: &Path,
    session_id: &str,
    raw_snapshot: &katana_chat_ui::ChatSessionSnapshot,
) -> Result<(), Box<dyn Error>> {
    let expected = expected_surface(raw_snapshot);
    let host = ManagedChatHost::spawn(root)?;
    let seq = host.send(ManagedHostCommand::Action(ChatUiAction::SelectHistory {
        session_id: session_id.to_string(),
    }))?;
    let update = wait_for_ack(&host, seq).await?;
    require_restored_messages(&expected, &update)?;
    require_model(&raw_snapshot.vendor_state.selected_model, &update)?;
    if !codex_ready(&update) {
        wait_codex_ready(&host).await?;
    }
    prepare_new_chat_draft(&host).await?;
    let new_chat = host.send(ManagedHostCommand::Action(ChatUiAction::NewChat))?;
    let update = wait_for_ack(&host, new_chat).await?;
    require_model(&raw_snapshot.vendor_state.selected_model, &update)?;
    if !update.surface.message_list.messages.is_empty() || !update.surface.composer.text.is_empty()
    {
        return Err("Managed NewChat did not separate messages and draft".into());
    }
    restore_selected_history(&host, session_id.to_string(), &expected, raw_snapshot).await?;
    Ok(())
}

async fn prepare_new_chat_draft(host: &ManagedChatHost) -> Result<(), Box<dyn Error>> {
    let seq = host.send(ManagedHostCommand::DraftChanged(
        "draft before Managed NewChat".into(),
    ))?;
    let update = wait_for_ack(host, seq).await?;
    if update.surface.composer.text == "draft before Managed NewChat" {
        Ok(())
    } else {
        Err("Managed draft update was not acknowledged".into())
    }
}

async fn restore_selected_history(
    host: &ManagedChatHost,
    session_id: String,
    expected: &ChatUiSurface,
    raw: &katana_chat_ui::ChatSessionSnapshot,
) -> Result<(), Box<dyn Error>> {
    let seq = host.send(ManagedHostCommand::Action(ChatUiAction::SelectHistory {
        session_id,
    }))?;
    let update = wait_for_ack(host, seq).await?;
    require_restored_messages(expected, &update)?;
    require_model(&raw.vendor_state.selected_model, &update)
}

fn snapshot_with_draft(
    mut snapshot: katana_chat_ui::ChatSessionSnapshot,
    draft: &str,
) -> katana_chat_ui::ChatSessionSnapshot {
    snapshot.draft.set_text(draft);
    snapshot
}

fn require_model(
    expected: &Option<String>,
    update: &kcu_host_support::ManagedHostUpdate,
) -> Result<(), Box<dyn Error>> {
    let actual = update
        .surface
        .vendor_controls
        .model
        .as_ref()
        .and_then(|model| model.selected_value.as_ref());
    if actual == expected.as_ref() {
        Ok(())
    } else {
        Err(format!(
            "Managed boundary changed selected model: expected={expected:?}, actual={actual:?}"
        )
        .into())
    }
}

fn require_restored_messages(
    expected: &ChatUiSurface,
    update: &kcu_host_support::ManagedHostUpdate,
) -> Result<(), Box<dyn Error>> {
    if update.error.is_some()
        || !same_messages(
            &expected.message_list.messages,
            &update.surface.message_list.messages,
        )
    {
        return Err(format!(
            "Managed SelectHistory restore mismatch: error={:?}, expected={:?}, actual={:?}",
            update.error,
            surface_signature(&expected.message_list.messages),
            surface_signature(&update.surface.message_list.messages),
        )
        .into());
    }
    Ok(())
}

async fn wait_codex_ready(host: &ManagedChatHost) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        if let Some(update) = host.try_recv()?
            && codex_ready(&update)
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("Codex did not become ready after Managed SelectHistory".into());
        }
        time::sleep(POLL_INTERVAL).await;
    }
}

fn codex_ready(update: &kcu_host_support::ManagedHostUpdate) -> bool {
    update
        .surface
        .vendor_bar
        .vendor_options
        .iter()
        .any(|option| option.id == CODEX)
}

fn same_messages(
    expected: &[katana_chat_ui::ChatUiMessageSurface],
    actual: &[katana_chat_ui::ChatUiMessageSurface],
) -> bool {
    expected == actual
}

fn require_empty_trace() -> Result<(), Box<dyn Error>> {
    let directory = std::env::var_os("KCU_ACP_RPC_TRACE_DIR")
        .ok_or("KCU_ACP_RPC_TRACE_DIR is required for the Managed history probe")?;
    if std::fs::read_dir(directory)?.next().is_some() {
        return Err("KCU_ACP_RPC_TRACE_DIR must be empty before the probe".into());
    }
    Ok(())
}
