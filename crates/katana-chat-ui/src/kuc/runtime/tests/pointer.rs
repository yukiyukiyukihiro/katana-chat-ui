use super::super::{ChatUiRuntime, ChatUiRuntimeEffect, ChatUiRuntimeFrame, ChatUiRuntimeInput};
use super::helpers::{VIEWPORT, find_node, focus, has_clipboard, permission_surface, surface};
use crate::ChatUiAction;
use katana_ui_core::raster_host::UiTreeRenderArea;

#[test]
fn pointer_drag_outside_composer_keeps_kuc_selection_anchor()
-> Result<(), Box<dyn std::error::Error>> {
    let surface = surface("hello");
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let _ = focus(&mut runtime, &surface)?;
    let frame = runtime.render(&surface, VIEWPORT)?;
    let bounds = frame.composer.bounds;
    let _ = runtime.dispatch(
        &frame,
        ChatUiRuntimeInput::PointerDrag {
            x: -32.0,
            y: bounds.y as f32 + 9.0,
        },
    )?;
    let _ = runtime.dispatch(&frame, ChatUiRuntimeInput::PointerRelease)?;
    let copied = runtime.dispatch(&frame, ChatUiRuntimeInput::ClipboardCopy)?;

    assert!(has_clipboard(&copied, "hello"));
    Ok(())
}

#[test]
fn permission_modal_routes_only_its_topmost_action() -> Result<(), Box<dyn std::error::Error>> {
    let surface = permission_surface();
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let frame = runtime.render(&surface, VIEWPORT)?;
    let permission = frame
        .action_hits
        .iter()
        .find(|hit| hit.action.target.as_str() == "chat.permission.option.0")
        .ok_or_else(|| std::io::Error::other("missing permission action"))?;
    let (x, y) = permission.center_point();
    let effects = runtime.dispatch(
        &frame,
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

#[test]
fn permission_modal_blocks_background_composer_actions() -> Result<(), Box<dyn std::error::Error>> {
    let surface = permission_surface();
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let frame = runtime.render(&surface, VIEWPORT)?;
    let submit = frame
        .action_hits
        .iter()
        .find(|hit| hit.action.target.as_str() == "chat.composer.submit")
        .ok_or_else(|| std::io::Error::other("missing submit action"))?;
    let (x, y) = submit.center_point();
    let effects = runtime.dispatch(
        &frame,
        ChatUiRuntimeInput::PointerPress {
            x,
            y,
            extend_selection: false,
        },
    )?;

    assert!(effects.is_empty());
    Ok(())
}

#[test]
fn permission_modal_blocks_background_composer_scrolling() -> Result<(), Box<dyn std::error::Error>>
{
    let draft = (0..32)
        .map(|line| format!("line {line:02}: hidden draft content"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut surface = permission_surface();
    surface.composer.text = draft;
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let before = runtime.render(&surface, VIEWPORT)?;
    let bounds = before.composer.bounds;
    let _ = runtime.dispatch(
        &before,
        ChatUiRuntimeInput::Scroll {
            x: bounds.x as f32 + 8.0,
            y: bounds.y as f32 + 8.0,
            delta_x: 0,
            delta_y: 48,
        },
    )?;
    let after = runtime.render(&surface, VIEWPORT)?;
    assert_eq!(
        before.composer.text_surface.viewport.scroll_y,
        after.composer.text_surface.viewport.scroll_y
    );
    assert_eq!(0, runtime.tree_scroll_y);
    Ok(())
}

#[test]
fn permission_frame_labels_missing_operation_details() -> Result<(), Box<dyn std::error::Error>> {
    let mut surface = permission_surface();
    let request = surface
        .vendor_bar
        .permission_request
        .as_mut()
        .ok_or_else(|| std::io::Error::other("missing permission request"))?;
    request.details.clear();
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let frame = runtime.render(&surface, VIEWPORT)?;
    let unavailable = find_node(frame.tree.root(), "chat.permission.details-unavailable")
        .ok_or_else(|| std::io::Error::other("missing unavailable operation warning"))?;
    assert!(unavailable.props().label.contains("提供されていません"));
    Ok(())
}

#[test]
fn long_permission_title_is_included_in_measured_context_height()
-> Result<(), Box<dyn std::error::Error>> {
    let mut surface = permission_surface();
    let request = surface
        .vendor_bar
        .permission_request
        .as_mut()
        .ok_or_else(|| std::io::Error::other("missing permission request"))?;
    request.details.clear();
    request.title = Some("Provided operation title ".repeat(40));
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let frame = runtime.render(&surface, VIEWPORT)?;
    let details = find_node(frame.tree.root(), "chat.permission.details-scroll")
        .ok_or_else(|| std::io::Error::other("missing permission detail viewport"))?;
    assert!(
        details.props().scroll_area.content_height > details.props().scroll_area.viewport_height
    );
    Ok(())
}
#[path = "pointer/scroll.rs"]
mod scroll;

#[path = "pointer/viewport.rs"]
mod viewport;
