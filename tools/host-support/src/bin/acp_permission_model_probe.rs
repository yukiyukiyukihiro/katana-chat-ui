use katana_chat_ui::{
    ChatSession, ChatSessionSnapshot, MessageRole, MessageStatus, VendorUiPermissionRequest,
};
use kcu_host_support::{
    AcpPermissionDecision, ChatHistoryStore, ChatHostState, ChatOutputExecutor, ProviderManager,
};
use std::{
    error::Error,
    path::Path,
    time::{Duration, Instant},
};
use tokio::{runtime::Builder, time};

const CLAUDE: &str = "claude-code";
const CODEX: &str = "codex-cli";
const KATAN: &str = "katanagent";
const CLAUDE_REJECT_OPTION_ID: &str = "reject";
const DEADLINE: Duration = Duration::from_secs(90);
const POLL: Duration = Duration::from_millis(25);

fn main() -> Result<(), Box<dyn Error>> {
    let mode = std::env::args()
        .nth(1)
        .ok_or("permission-cancel|permission-deny|codex-permission-cancel|katan-model")?;
    PermissionProbe::validate_mode(&mode)?;
    Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(PermissionProbe::run(&mode))
}

mod permission_flow;
use permission_flow::PermissionProbe;
