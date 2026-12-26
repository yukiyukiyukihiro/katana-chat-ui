use super::{ChatUiRuntime, ChatUiRuntimeFrame, VIEWPORT, permission_surface};

#[test]
fn four_permission_options_and_cancel_remain_inside_the_viewport()
-> Result<(), Box<dyn std::error::Error>> {
    let surface = four_option_permission_surface()?;
    let mut runtime = ChatUiRuntime::light(&surface)?;
    let frame = runtime.render(&surface, VIEWPORT)?;
    for index in 0..4 {
        assert_action_inside_viewport(&frame, &format!("chat.permission.option.{index}"))?;
    }
    assert_action_inside_viewport(&frame, "chat.permission.cancel")
}

fn four_option_permission_surface() -> Result<crate::ChatUiSurface, Box<dyn std::error::Error>> {
    let mut surface = permission_surface();
    let request = surface
        .vendor_bar
        .permission_request
        .as_mut()
        .ok_or_else(|| std::io::Error::other("missing permission request"))?;
    let template = request
        .options
        .first()
        .cloned()
        .ok_or_else(|| std::io::Error::other("missing permission option template"))?;
    request.options = (0..4)
        .map(|index| {
            let mut option = template.clone();
            option.id = format!("option-{index}");
            option.label = format!("選択肢 {index} を許可");
            option
        })
        .collect();
    Ok(surface)
}

fn assert_action_inside_viewport(
    frame: &ChatUiRuntimeFrame,
    target: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let hit = frame
        .action_hits
        .iter()
        .find(|hit| hit.action.target.as_str() == target)
        .ok_or_else(|| {
            std::io::Error::other(format!("missing visible permission action {target}"))
        })?;
    assert!(hit.rect.y.saturating_add(hit.rect.height) <= VIEWPORT.height as usize);
    Ok(())
}
