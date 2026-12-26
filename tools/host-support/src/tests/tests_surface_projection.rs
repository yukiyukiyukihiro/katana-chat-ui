use super::*;

#[test]
fn standard_host_surfaces_filter_unimplemented_output_actions_consistently()
-> Result<(), Box<dyn std::error::Error>> {
    let root = test_root("standard-actions");
    let mut state = state(&root)?;
    let assistant_id = state.session_mut().start_assistant_stream("response")?;
    add_status_matrix(&mut state, assistant_id)?;
    add_unimplemented_outputs(&mut state, assistant_id)?;
    let before = state.session().snapshot();
    assert_public_preview_intents(&before);
    let original =
        katana_chat_ui::ChatUiSurface::from_render_model(&state.session().render_model());
    let surface = state.surface();
    assert_projection_actions(&surface, &original)?;
    assert_projection_payloads(&surface, &original)?;
    assert_eq!(state.session().snapshot(), before);
    cleanup(root)?;
    Ok(())
}

#[test]
fn standard_host_projection_filter_covers_populated_message_views()
-> Result<(), Box<dyn std::error::Error>> {
    let root = test_root("populated-output-views");
    let mut state = state(&root)?;
    let assistant_id = state.session_mut().start_assistant_stream("response")?;
    add_status_matrix(&mut state, assistant_id)?;
    add_unimplemented_outputs(&mut state, assistant_id)?;
    let mut surface =
        katana_chat_ui::ChatUiSurface::from_render_model(&state.session().render_model());
    let outputs = surface.output_handoff.outputs.clone();
    surface
        .messages
        .last_mut()
        .ok_or("message missing")?
        .outputs = outputs.clone();
    surface
        .message_list
        .messages
        .last_mut()
        .ok_or("message list missing")?
        .outputs = outputs;
    let original = surface.clone();
    crate::surface::restrict_output_actions(&mut surface);
    assert_projection_actions(&surface, &original)?;
    assert_projection_payloads(&surface, &original)?;
    cleanup(root)?;
    Ok(())
}
