use super::permission_setup::{assert_permission_terminal, ready, request_marker_permission};
use crate::{
    AcpPermissionDecision, CLAUDE, CLAUDE_REJECT_OPTION_ID, ChatHostState, DEADLINE, Error,
    Instant, KATAN, POLL, Path, ProviderManager, VendorUiPermissionRequest, time,
};

pub(super) async fn wait_permission(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
) -> Result<VendorUiPermissionRequest, Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        providers.poll(host).await?;
        if let Some(request) = host.session().vendor_ui_state().pending_permission.clone() {
            return Ok(request);
        }
        if !host.session().render_model().input.can_cancel {
            return Err("prompt ended without a permission request".into());
        }
        if Instant::now() >= deadline {
            return Err("permission request not observed".into());
        }
        time::sleep(POLL).await;
    }
}

pub(super) async fn permission_deny(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    marker: &Path,
) -> Result<(), Box<dyn Error>> {
    let request = request_marker_permission(providers, host, marker, CLAUDE).await?;
    let option = request
        .options
        .iter()
        .find(|option| option.id == CLAUDE_REJECT_OPTION_ID)
        .ok_or("Claude ACP did not advertise the exact reject option")?;
    println!(
        "permission deny request: options={} reject_id_present=true",
        request.options.len()
    );
    host.session_mut()
        .draft_mut()
        .set_text("KCU_PERMISSION_NEXT_DRAFT");
    let before_decision = host.session().snapshot();
    providers
        .respond_permission(
            host,
            request.request_id,
            AcpPermissionDecision::Selected {
                option_id: option.id.clone(),
            },
        )
        .await?;
    wait_terminal(providers, host).await?;
    assert_permission_terminal(host, &before_decision, "deny")?;
    Ok(())
}

pub(super) async fn wait_terminal(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        providers.poll(host).await?;
        if !host.session().render_model().input.can_cancel
            && host
                .session()
                .vendor_ui_state()
                .pending_permission
                .is_none()
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("cancel did not reach terminal state".into());
        }
        time::sleep(POLL).await;
    }
}

pub(super) async fn katan_model(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
) -> Result<(), Box<dyn Error>> {
    ready(providers, host, KATAN).await?;
    let models = host.session().vendor_ui_state().model_options.clone();
    if models.len() < 2 {
        return Err(format!("advertised model count={} (need >=2)", models.len()).into());
    }
    /* WHY: 新しい検証sessionの初期モデルを明示し、catalog取得だけの暗黙選択とは区別する。 */
    let original = models[0].clone();
    providers.select_model(host, &original).await?;
    wait_model(providers, host, &original).await?;
    let second = &models[1];
    for model in [second, &original] {
        providers.select_model(host, model).await?;
        wait_model(providers, host, model).await?;
    }
    println!(
        "KatanAgent explicit initial selection/switch/restore host checks passed; options={}",
        models.len()
    );
    Ok(())
}

async fn wait_model(
    providers: &mut ProviderManager,
    host: &mut ChatHostState,
    model: &str,
) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        providers.poll(host).await?;
        if host.session().vendor_ui_state().selected_model.as_deref() == Some(model) {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("model confirmation timeout".into());
        }
        time::sleep(POLL).await;
    }
}
