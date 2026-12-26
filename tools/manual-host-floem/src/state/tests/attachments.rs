use super::*;

#[test]
fn submit_truncates_large_attachment_prompt() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let large_text = "あ".repeat(MAX_ATTACHMENT_PROMPT_CHARS + 1);
    state
        .session
        .draft_mut()
        .add_attachment(Attachment::text("large.md", large_text));

    let job = start_required_job(&mut state, "添付確認")?;

    assert!(job.prompt.contains(ATTACHMENT_TRUNCATED_NOTICE));
    Ok(())
}

#[test]
fn selected_file_can_be_attached_and_removed() -> Result<(), String> {
    let mut state = ManualFloemState::new_for_test().map_err(|it| it.to_string())?;
    let path = temp_attachment_path("kcu-manual-attach.md");
    fs::write(&path, "# selected").map_err(|it| it.to_string())?;

    state.attach_dialog_opening();
    assert_eq!(state.last_event, "添付ファイルを選択中です");

    state.attach_selected_file_for_test(path.clone());
    let attached_surface = state.surface();
    assert_eq!(attached_surface.composer.attachments.len(), 1);
    assert_eq!(state.last_event, "添付を追加しました: 1 件");

    state.remove_attachment(0);

    let surface = state.surface();
    assert!(surface.composer.attachments.is_empty());
    assert_eq!(state.last_event, "添付を削除しました");
    fs::remove_file(path).map_err(|it| it.to_string())?;
    Ok(())
}

#[test]
fn selected_file_attach_preserves_live_draft_text() -> Result<(), String> {
    let mut state = ManualFloemState::new_for_test().map_err(|it| it.to_string())?;
    let path = temp_attachment_path("kcu-manual-attach-draft.md");
    fs::write(&path, "# selected").map_err(|it| it.to_string())?;
    state.session.draft_mut().set_text("入力中");

    state.attach_selected_file_for_test(path.clone());

    let surface = state.surface();
    assert_eq!(surface.composer.text, "入力中");
    assert_eq!(state.draft_text(), "入力中");
    assert_eq!(surface.composer.attachments.len(), 1);
    fs::remove_file(path).map_err(|it| it.to_string())?;
    Ok(())
}
