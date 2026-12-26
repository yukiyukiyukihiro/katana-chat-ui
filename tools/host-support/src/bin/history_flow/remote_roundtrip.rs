use crate::{
    CODEX, ChatHostState, DEADLINE, Error, Instant, MessageRole, POLL_INTERVAL, ProviderManager,
    time,
};

pub(super) async fn wait_ready(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        providers.poll(host).await?;
        if host
            .session()
            .vendor_ui_state()
            .available_vendor_ids
            .iter()
            .any(|id| id == CODEX)
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("Codex ACP did not become ready before the deadline".into());
        }
        time::sleep(POLL_INTERVAL).await;
    }
}

pub(super) async fn submit_and_wait(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    prompt: &str,
) -> Result<String, Box<dyn Error>> {
    let first_new_message = host.session().snapshot().messages.len();
    host.session_mut().draft_mut().set_text(prompt);
    providers.submit(host).await?;
    wait_response(providers, host, first_new_message).await
}

async fn wait_response(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    first_new_message: usize,
) -> Result<String, Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        providers.poll(host).await?;
        if !host.session().render_model().input.can_cancel
            && let Some(message) = host
                .session()
                .snapshot()
                .messages
                .get(first_new_message + 1)
            && message.role == MessageRole::Assistant
        {
            return Ok(message.content.clone());
        }
        if Instant::now() >= deadline {
            return Err("Codex ACP prompt did not complete before the deadline".into());
        }
        time::sleep(POLL_INTERVAL).await;
    }
}

pub(super) fn continuity_token() -> String {
    format!("KCU_HISTORY_{}_{}", std::process::id(), elapsed_nanos())
}

fn elapsed_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos())
}

pub(super) fn require_contains(
    value: &str,
    token: &str,
    message: &str,
) -> Result<(), Box<dyn Error>> {
    if value.contains(token) {
        Ok(())
    } else {
        Err(message.into())
    }
}

pub(super) fn require_ack(value: &str, token: &str) -> Result<(), Box<dyn Error>> {
    if value.contains("KCU_ACP_HISTORY_ACK") && !value.contains(token) {
        Ok(())
    } else {
        Err("continued ACP prompt did not return the acknowledgement".into())
    }
}
