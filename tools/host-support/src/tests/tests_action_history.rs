use super::*;

#[test]
fn typed_actions_persist_restore_and_select_history() -> Result<(), Box<dyn std::error::Error>> {
    let root = test_root("history");
    let mut state = state(&root)?;
    state
        .session_mut()
        .draft_mut()
        .set_text("persisted message");

    assert!(matches!(
        state.dispatch(ChatUiAction::Submit)?,
        ChatHostEffect::Submitted { .. }
    ));
    assert!(
        root.join("tmp/harness-katanagent/last-session.json")
            .is_file()
    );
    let restored = self::state(&root)?;
    assert_eq!(restored.session().render_model().messages.len(), 1);

    let mut state = restored;
    let session_id = first_history_session(&mut state)?;
    state.dispatch(ChatUiAction::NewChat)?;
    state.dispatch(ChatUiAction::SelectHistory { session_id })?;
    assert_eq!(state.session().render_model().messages.len(), 1);
    cleanup(root)?;
    Ok(())
}

#[test]
fn file_and_diff_actions_write_and_undo_only_under_tmp() -> Result<(), Box<dyn std::error::Error>> {
    let root = test_root("output");
    fs::create_dir_all(root.join("tmp"))?;
    fs::write(root.join("tmp/edited.md"), "before")?;
    let (mut state, file_id, diff_id) = state_with_outputs(&root)?;

    dispatch_visible_action(&mut state, file_id, HostActionKind::CreateFile)?;
    assert_eq!(
        fs::read_to_string(root.join("tmp/generated.md"))?,
        "# generated"
    );
    dispatch_visible_action(&mut state, diff_id, HostActionKind::ApplyDiff)?;
    assert_eq!(fs::read_to_string(root.join("tmp/edited.md"))?, "after");
    dispatch_visible_action(&mut state, diff_id, HostActionKind::UndoChange)?;
    assert_eq!(fs::read_to_string(root.join("tmp/edited.md"))?, "before");
    dispatch_visible_action(&mut state, file_id, HostActionKind::UndoChange)?;
    assert!(!root.join("tmp/generated.md").exists());
    cleanup(root)?;
    Ok(())
}
