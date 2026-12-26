use std::{
    error::Error,
    path::Path,
    time::{Duration, Instant},
};

use katana_chat_ui::{ChatSession, ChatUiAction, ChatUiSurface, MessageRole};
use kcu_host_support::{
    ChatHistoryStore, ChatHostState, ChatOutputExecutor, ManagedChatHost, ManagedHostCommand,
    ProviderManager,
};
use tokio::{runtime::Builder, time};

const CODEX: &str = "codex-cli";
const DEADLINE: Duration = Duration::from_secs(90);
const POLL_INTERVAL: Duration = Duration::from_millis(25);

fn main() -> Result<(), Box<dyn Error>> {
    Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(HistoryProbe::run())
}

mod history_flow;
use history_flow::HistoryProbe;
