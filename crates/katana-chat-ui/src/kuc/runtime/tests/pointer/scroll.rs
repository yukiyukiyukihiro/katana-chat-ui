use super::{
    ChatUiAction, ChatUiRuntime, ChatUiRuntimeEffect, ChatUiRuntimeFrame, ChatUiRuntimeInput,
    UiTreeRenderArea, VIEWPORT, find_node, permission_surface,
};

#[test]
fn permission_frame_shows_operation_and_keeps_long_details_scrollable()
-> Result<(), Box<dyn std::error::Error>> {
    let surface = long_permission_surface()?;
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let before = runtime.render(&surface, VIEWPORT)?;
    assert_long_context_tree(&before)?;
    let after = scroll_permission_context(&mut runtime, &surface, &before)?;
    assert_permission_allow_routes(&mut runtime, &after)
}

fn long_permission_surface() -> Result<crate::ChatUiSurface, Box<dyn std::error::Error>> {
    let mut surface = permission_surface();
    let request = surface
        .vendor_bar
        .permission_request
        .as_mut()
        .ok_or_else(|| std::io::Error::other("missing permission request"))?;
    request.details = vec![format!(
        "command: {}",
        "cat /workspace/private.txt && ".repeat(80)
    )];
    request.title = Some("Run the provided command".to_string());
    request.tool_call_id = Some("tool-long".to_string());
    request
        .details
        .push("literal: <script>must remain plain text</script>".to_string());
    Ok(surface)
}

fn assert_long_context_tree(frame: &ChatUiRuntimeFrame) -> Result<(), Box<dyn std::error::Error>> {
    let operation = find_node(frame.tree.root(), "chat.permission.context.detail.0")
        .ok_or_else(|| std::io::Error::other("missing operation detail in KUC tree"))?;
    assert!(operation.props().label.contains("/workspace/private.txt"));
    let literal = find_node(frame.tree.root(), "chat.permission.context.detail.1")
        .ok_or_else(|| std::io::Error::other("missing literal operation text"))?;
    assert_eq!(
        literal.props().label,
        "literal: <script>must remain plain text</script>"
    );
    let detail_area = find_node(frame.tree.root(), "chat.permission.details-scroll")
        .ok_or_else(|| std::io::Error::other("missing permission detail viewport"))?;
    assert!(
        detail_area.props().scroll_area.content_height
            > detail_area.props().scroll_area.viewport_height
    );
    assert!(
        frame
            .action_hits
            .iter()
            .any(|hit| hit.action.target.as_str() == "chat.permission.option.0")
    );
    Ok(())
}

fn scroll_permission_context(
    runtime: &mut ChatUiRuntime,
    surface: &crate::ChatUiSurface,
    frame: &ChatUiRuntimeFrame,
) -> Result<ChatUiRuntimeFrame, Box<dyn std::error::Error>> {
    assert_backdrop_wheel_is_consumed(runtime, frame)?;
    let (x, y) = visible_permission_title_center(runtime, frame)?;
    let _ = runtime.dispatch(
        frame,
        ChatUiRuntimeInput::Scroll {
            x,
            y,
            delta_x: 0,
            delta_y: 48,
        },
    )?;
    let after = runtime.render(surface, VIEWPORT)?;
    assert_permission_context_scrolled(frame, &after)?;
    Ok(after)
}

fn assert_backdrop_wheel_is_consumed(
    runtime: &mut ChatUiRuntime,
    frame: &ChatUiRuntimeFrame,
) -> Result<(), Box<dyn std::error::Error>> {
    let _ = runtime.dispatch(
        frame,
        ChatUiRuntimeInput::Scroll {
            x: 4.0,
            y: 4.0,
            delta_x: 0,
            delta_y: 48,
        },
    )?;
    assert_eq!(
        runtime.tree_scroll_y, 0,
        "modal backdrop wheel must not scroll the thread"
    );
    assert_eq!(
        runtime.permission_scroll_y, 0,
        "modal backdrop wheel must not scroll hidden details"
    );
    Ok(())
}

fn visible_permission_title_center(
    runtime: &ChatUiRuntime,
    frame: &ChatUiRuntimeFrame,
) -> Result<(f32, f32), Box<dyn std::error::Error>> {
    let document_hits = runtime.renderer.document_node_hit_rects(
        frame.tree.root(),
        UiTreeRenderArea {
            x: 0,
            y: 0,
            width: VIEWPORT.width as usize,
            height: VIEWPORT.height as usize,
            scroll_y: 0.0,
        },
    );
    let area_hit = document_hits
        .iter()
        .find(|hit| hit.node_id.as_str() == "chat.permission.title")
        .ok_or_else(|| std::io::Error::other("missing visible permission context hit area"))?;
    Ok(area_hit.rect.center_point())
}

fn assert_permission_context_scrolled(
    before: &ChatUiRuntimeFrame,
    after: &ChatUiRuntimeFrame,
) -> Result<(), Box<dyn std::error::Error>> {
    let detail_area = find_node(after.tree.root(), "chat.permission.details-scroll")
        .ok_or_else(|| std::io::Error::other("missing scrolled permission viewport"))?;
    assert!(detail_area.props().scroll_area.offset_y > 0);
    assert_ne!(
        before.rgba.pixels, after.rgba.pixels,
        "scroll must change the rendered frame"
    );
    Ok(())
}

fn assert_permission_allow_routes(
    runtime: &mut ChatUiRuntime,
    frame: &ChatUiRuntimeFrame,
) -> Result<(), Box<dyn std::error::Error>> {
    let approval = frame
        .action_hits
        .iter()
        .find(|hit| hit.action.target.as_str() == "chat.permission.option.0")
        .ok_or_else(|| std::io::Error::other("approval action was clipped"))?;
    let (x, y) = approval.center_point();
    let effects = runtime.dispatch(
        frame,
        ChatUiRuntimeInput::PointerPress {
            x,
            y,
            extend_selection: false,
        },
    )?;
    assert!(effects.iter().any(|effect| matches!(
        effect,
        ChatUiRuntimeEffect::Action(ChatUiAction::RespondPermission {
            request_id: 7,
            option_id: Some(option_id),
        }) if option_id == "allow"
    )));
    Ok(())
}
