use super::*;

#[test]
fn cancelling_suppresses_residual_stream_and_permission_updates() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (runtime, mut bridge, mut host) = bridge_and_host(root.path())?;
    bridge.streaming = true;
    bridge.cancelling = true;
    let before = host.session().clone();

    for projection in residual_projections() {
        bridge
            .apply_projection(&mut host, projection)
            .map_err(|error| error.to_string())?;
    }

    assert_eq!(host.session(), &before);
    assert!(bridge.cancelling);
    assert!(host.session().render_model().input.can_cancel);
    runtime
        .block_on(bridge.stop(&mut host))
        .map_err(|error| error.to_string())?;
    assert!(bridge.cancelling);
    Ok(())
}

#[test]
fn cancelling_projects_confirmed_model_without_finishing_turn() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (_runtime, mut bridge, mut host) = bridge_and_host(root.path())?;
    bridge.streaming = true;
    bridge.cancelling = true;
    host.session_mut().set_vendor_ui_state(
        VendorUiState::for_vendor("codex-cli").with_models(vec!["old".into()], "old"),
    );
    let before = host.session().snapshot().messages;
    let models = vec![crate::AcpProviderModel {
        config_id: "model".into(),
        id: "confirmed".into(),
        name: "Confirmed".into(),
        selected: true,
    }];
    bridge
        .apply_projection(&mut host, AcpProviderProjection::Ready { models })
        .map_err(|error| error.to_string())?;
    assert_eq!(
        host.session().vendor_ui_state().selected_model.as_deref(),
        Some("confirmed")
    );
    assert!(bridge.cancelling && bridge.streaming);
    assert!(host.session().render_model().input.can_cancel);
    assert_eq!(host.session().snapshot().messages, before);
    assert_eq!(host.session().draft().text, "next draft");
    Ok(())
}

#[test]
fn cancelling_reports_configuration_rejection_without_finishing_turn() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (_runtime, mut bridge, mut host) = bridge_and_host(root.path())?;
    bridge.streaming = true;
    bridge.cancelling = true;
    let before = host.session().clone();
    let result = bridge.apply_projection(
        &mut host,
        AcpProviderProjection::ConfigRejected {
            config_id: "model".into(),
            message: "denied config".into(),
        },
    );
    assert!(
        matches!(result, Err(crate::ChatHostError::Provider(reason)) if reason.contains("denied config"))
    );
    assert!(bridge.cancelling && bridge.streaming);
    assert_eq!(host.session(), &before);
    Ok(())
}

#[test]
fn finished_projection_releases_cancellation_and_completes_stream() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (_runtime, mut bridge, mut host) = bridge_and_host(root.path())?;
    bridge.streaming = true;
    bridge.cancelling = true;
    bridge
        .apply_projection(&mut host, AcpProviderProjection::Finished)
        .map_err(|error| error.to_string())?;

    assert!(!bridge.cancelling);
    assert!(!bridge.streaming);
    assert!(!host.session().render_model().input.can_cancel);
    assert!(bridge.ensure_not_cancelling().is_ok());
    assert!(host.dispatch(ChatUiAction::Submit).is_ok());
    assert!(host.session().draft().text.is_empty());
    assert_eq!(
        host.session()
            .snapshot()
            .messages
            .last()
            .map(|message| message.content.as_str()),
        Some("next draft")
    );
    Ok(())
}

#[test]
fn failed_projection_releases_cancellation_and_fails_stream() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (_runtime, mut bridge, mut host) = bridge_and_host(root.path())?;
    bridge.streaming = true;
    bridge.cancelling = true;
    bridge
        .apply_projection(&mut host, AcpProviderProjection::Failed("cancelled".into()))
        .map_err(|error| error.to_string())?;

    assert!(!bridge.cancelling);
    assert!(!bridge.streaming);
    assert!(!host.session().render_model().input.can_cancel);
    Ok(())
}

#[test]
fn direct_submit_is_rejected_without_session_mutation_while_cancelling()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let (runtime, mut bridge, mut host) = bridge_and_host(root.path())?;
    bridge.cancelling = true;
    let before = host.session().clone();
    assert!(host.session().render_model().input.can_cancel);
    assert!(host.dispatch(ChatUiAction::Submit).is_err());
    assert_eq!(host.session(), &before);
    let result = runtime.block_on(bridge.submit(&mut host));

    assert!(result.is_err());
    assert_eq!(host.session(), &before);
    Ok(())
}
