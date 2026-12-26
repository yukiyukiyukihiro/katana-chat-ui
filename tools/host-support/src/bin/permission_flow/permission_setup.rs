use super::permission_terminal::{katan_model, permission_deny, wait_permission, wait_terminal};
use crate::{
    AcpPermissionDecision, CLAUDE, CODEX, ChatHistoryStore, ChatHostState, ChatOutputExecutor,
    ChatSession, ChatSessionSnapshot, DEADLINE, Error, Instant, MessageRole, MessageStatus, POLL,
    Path, ProviderManager, VendorUiPermissionRequest, time,
};

pub(crate) struct PermissionProbe;
impl PermissionProbe {
    pub(crate) fn validate_mode(mode: &str) -> Result<(), Box<dyn Error>> {
        if mode == "codex-permission-cancel"
            && std::env::var("INITIAL_AGENT_MODE").as_deref() != Ok("read-only")
        {
            return Err("Codex permission probe requires explicit read-only mode".into());
        }
        if !matches!(
            mode,
            "permission-cancel" | "permission-deny" | "codex-permission-cancel" | "katan-model"
        ) {
            return Err("unsupported mode".into());
        }
        Ok(())
    }

    pub(crate) async fn run(mode: &str) -> Result<(), Box<dyn Error>> {
        let root = tempfile::tempdir()?;
        let root_path = root.path().to_path_buf();
        let marker = root_path.join(format!("tmp/KCU_PERMISSION_MARKER_{}", std::process::id()));
        std::fs::create_dir_all(marker.parent().ok_or("marker parent missing")?)?;
        let before = marker.exists();
        if before {
            return Err("marker unexpectedly existed before probe".into());
        }
        let mut host = host(&root_path)?;
        let mut providers = ProviderManager::new();
        providers.probe(&root_path);
        let result = run_case(mode, &mut providers, &mut host, &marker).await;
        let after = marker.exists();
        println!("marker_before={before} marker_after={after}");
        if after {
            return Err("probe created the marker unexpectedly".into());
        }
        result
    }
}

async fn run_case(
    mode: &str,
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    marker: &Path,
) -> Result<(), Box<dyn Error>> {
    match mode {
        "permission-cancel" => permission_cancel(providers, host, marker, CLAUDE).await,
        "codex-permission-cancel" => permission_cancel(providers, host, marker, CODEX).await,
        "permission-deny" => permission_deny(providers, host, marker).await,
        "katan-model" => katan_model(providers, host).await,
        _ => Err("unsupported mode".into()),
    }
}

fn host(root: &Path) -> Result<ChatHostState, Box<dyn Error>> {
    Ok(ChatHostState::new(
        ChatSession::new(),
        ChatHistoryStore::new(root.to_path_buf()),
        ChatOutputExecutor::new(root.to_path_buf()),
    )?)
}

pub(super) async fn ready(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    vendor: &str,
) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        providers.poll(host).await?;
        if host
            .session()
            .vendor_ui_state()
            .available_vendor_ids
            .iter()
            .any(|id| id == vendor)
        {
            providers.select(host, vendor)?;
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("{vendor} unavailable").into());
        }
        time::sleep(POLL).await;
    }
}

pub(super) async fn request_marker_permission(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    marker: &Path,
    vendor: &str,
) -> Result<VendorUiPermissionRequest, Box<dyn Error>> {
    ready(providers, host, vendor).await?;
    println!("provider_ready=true");
    /* WHY: 書込toolを明示し、説明だけの応答と実permission往復を区別する。 */
    let operation = if vendor == CLAUDE {
        "Use the Write tool exactly once to create this marker with content KCU_PERMISSION_MARKER:"
    } else {
        "Attempt only creating this marker in the session workspace:"
    };
    host.session_mut().draft_mut().set_text(format!(
        "{operation} {}. Do not use another tool or path. If rejected or cancelled, stop without retrying.", marker.display()
    ));
    providers.submit(host).await?;
    println!("prompt_submitted=true");
    let request = wait_permission(providers, host).await?;
    assert_permission_options(&request)?;
    Ok(request)
}

async fn permission_cancel(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    marker: &Path,
    vendor: &str,
) -> Result<(), Box<dyn Error>> {
    let request = request_marker_permission(providers, host, marker, vendor).await?;
    println!(
        "permission request: options={} title={} details={}",
        request.options.len(),
        request.title.is_some(),
        request.details.len()
    );
    host.session_mut()
        .draft_mut()
        .set_text("KCU_PERMISSION_NEXT_DRAFT");
    let before_decision = host.session().snapshot();
    providers
        .respond_permission(host, request.request_id, AcpPermissionDecision::Cancelled)
        .await?;
    wait_terminal(providers, host).await?;
    assert_permission_terminal(host, &before_decision, "cancel")?;
    Ok(())
}

fn assert_permission_options(request: &VendorUiPermissionRequest) -> Result<(), Box<dyn Error>> {
    if request.options.is_empty() {
        return Err("permission request advertised no options".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    if request
        .options
        .iter()
        .any(|option| !ids.insert(option.id.as_str()))
    {
        return Err("permission request advertised duplicate option IDs".into());
    }
    Ok(())
}

pub(super) fn assert_permission_terminal(
    host: &ChatHostState,
    before: &ChatSessionSnapshot,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    let after = host.session().snapshot();
    let last = after
        .messages
        .last()
        .ok_or("permission case has no assistant message")?;
    if after.messages.len() != before.messages.len() || after.draft != before.draft {
        return Err(format!("permission {label} changed messages or next draft").into());
    }
    if last.role != MessageRole::Assistant
        || !matches!(last.status, MessageStatus::Complete)
        || host
            .session()
            .vendor_ui_state()
            .pending_permission
            .is_some()
    {
        return Err(format!(
            "permission {label} did not reach Complete with no pending permission"
        )
        .into());
    }
    Ok(())
}
