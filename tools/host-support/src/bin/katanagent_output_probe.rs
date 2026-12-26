use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use katana_chat_ui::{
    ChatOutput, ChatOutputKind, ChatSession, ChatUiAction, HostActionKind, MessageRole,
    MessageStatus,
};
use kcu_host_support::{ChatHistoryStore, ChatHostState, ChatOutputExecutor, ProviderManager};
use tokio::{runtime::Builder, time};

const KATANAGENT: &str = "katanagent";
const DEADLINE: Duration = Duration::from_secs(180);
const POLL_INTERVAL: Duration = Duration::from_millis(25);

fn main() -> Result<(), Box<dyn Error>> {
    Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(OutputProbe::run())
}

mod output_flow;
use output_flow::OutputProbe;
