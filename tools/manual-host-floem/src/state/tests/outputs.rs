use super::*;

use super::super::outputs::{ManualDiffApplyAction, ManualFileCreateAction};
#[test]
fn provider_output_is_exposed_as_handoff_not_thread_body() -> Result<(), super::ManualFloemError> {
    let mut state = ManualFloemState::new_for_test()?;
    let job = start_required_job(&mut state, "編集して")?;

    state.apply_provider_event(ManualProviderEvent::Output {
        assistant_message_id: job.assistant_message_id,
        vendor_id: job.vendor_id,
        kind: ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
            "/tmp/generated.md",
            "before",
            "after",
            "--- a/generated.md\n+++ b/generated.md\n@@ -1 +1 @@\n-before\n+after",
            "/tmp/generated.md を更新",
        )),
    });

    let surface = state.surface();
    assert_eq!(surface.output_handoff.outputs.len(), 1);
    assert_eq!(last_message_outputs_empty(&surface), Some(true));
    assert_eq!(state.last_event, "katanagent output を受信しました");
    Ok(())
}

#[test]
fn provider_file_output_can_be_undone_after_auto_apply() -> Result<(), String> {
    let mut state = ManualFloemState::new_for_test().map_err(|it| it.to_string())?;
    let job = start_required_job(&mut state, "作成して").map_err(|it| it.to_string())?;
    let target_path = current_tmp_test_path("kcu-manual-state-file-undo.md")?;
    remove_file_if_exists(&target_path)?;

    state.apply_provider_event(ManualProviderEvent::Output {
        assistant_message_id: job.assistant_message_id,
        vendor_id: job.vendor_id.clone(),
        kind: ChatOutputKind::FileCandidate(FileCandidateOutput::new(
            "tmp/kcu-manual-state-file-undo.md",
            "text/markdown",
            "# generated",
        )),
    });
    let output_id = state.surface().output_handoff.outputs[0].id;

    assert_file_content(&target_path, "# generated")?;
    state.undo_output(output_id);

    assert!(!target_path.exists());
    assert_output_reverted(&state, output_id)?;
    Ok(())
}

#[test]
fn provider_diff_output_can_be_undone_after_auto_apply() -> Result<(), String> {
    let mut state = ManualFloemState::new_for_test().map_err(|it| it.to_string())?;
    let job = start_required_job(&mut state, "編集して").map_err(|it| it.to_string())?;
    let target_path = current_tmp_test_path("kcu-manual-state-diff-undo.md")?;
    fs::write(&target_path, "before").map_err(|it| it.to_string())?;

    state.apply_provider_event(ManualProviderEvent::Output {
        assistant_message_id: job.assistant_message_id,
        vendor_id: job.vendor_id.clone(),
        kind: ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
            "tmp/kcu-manual-state-diff-undo.md",
            "before",
            "after",
            "--- a/tmp/kcu-manual-state-diff-undo.md\n+++ b/tmp/kcu-manual-state-diff-undo.md",
            "tmp/kcu-manual-state-diff-undo.md を更新",
        )),
    });
    let output_id = state.surface().output_handoff.outputs[0].id;

    assert_file_content(&target_path, "after")?;
    state.undo_output(output_id);

    assert_file_content(&target_path, "before")?;
    assert_output_reverted(&state, output_id)?;
    remove_file_if_exists(&target_path)?;
    Ok(())
}

#[test]
fn manual_file_create_allows_only_tmp_under_cwd() -> Result<(), String> {
    let cwd = temp_attachment_path("kcu-manual-create-root");
    let target_file = cwd.join("tmp").join("sample.md");
    fs::create_dir_all(&cwd).map_err(|it| it.to_string())?;

    let created_path = ManualFileCreateAction::apply(
        &cwd,
        &FileCandidateOutput::new("tmp/sample.md", "text/markdown", "# sample"),
    )?;

    assert_eq!(created_path, target_file);
    assert_eq!(
        fs::read_to_string(&target_file).map_err(|it| it.to_string())?,
        "# sample"
    );
    fs::remove_file(target_file).map_err(|it| it.to_string())?;
    fs::remove_dir_all(cwd).map_err(|it| it.to_string())?;
    Ok(())
}

#[test]
fn manual_file_create_can_undo_created_tmp_file() -> Result<(), String> {
    let cwd = temp_attachment_path("kcu-manual-create-undo");
    let file = FileCandidateOutput::new("tmp/sample.md", "text/markdown", "# sample");
    fs::create_dir_all(&cwd).map_err(|it| it.to_string())?;

    let target_file = ManualFileCreateAction::apply(&cwd, &file)?;
    ManualFileCreateAction::undo(&cwd, &file)?;

    assert!(!target_file.exists());
    fs::remove_dir_all(cwd).map_err(|it| it.to_string())?;
    Ok(())
}

#[test]
fn manual_file_create_rejects_parent_path() -> Result<(), String> {
    let cwd = temp_attachment_path("kcu-manual-create-reject");
    fs::create_dir_all(&cwd).map_err(|it| it.to_string())?;

    let result = ManualFileCreateAction::apply(
        &cwd,
        &FileCandidateOutput::new("../sample.md", "text/markdown", "# sample"),
    );

    assert!(result.is_err());
    fs::remove_dir_all(cwd).map_err(|it| it.to_string())?;
    Ok(())
}

#[test]
fn manual_diff_apply_can_restore_original_content() -> Result<(), String> {
    let cwd = temp_attachment_path("kcu-manual-diff-undo");
    let target_file = cwd.join("tmp").join("sample.md");
    fs::create_dir_all(target_file.parent().ok_or("missing parent")?)
        .map_err(|it| it.to_string())?;
    fs::write(&target_file, "before").map_err(|it| it.to_string())?;
    let diff = DiffCandidateOutput::new(
        "tmp/sample.md",
        "before",
        "after",
        "--- a/tmp/sample.md\n+++ b/tmp/sample.md\n@@ -1 +1 @@\n-before\n+after",
        "tmp/sample.md を更新",
    );

    ManualDiffApplyAction::apply(&cwd, &diff)?;
    assert_eq!(
        fs::read_to_string(&target_file).map_err(|it| it.to_string())?,
        "after"
    );

    ManualDiffApplyAction::undo(&cwd, &diff)?;
    assert_eq!(
        fs::read_to_string(&target_file).map_err(|it| it.to_string())?,
        "before"
    );
    fs::remove_dir_all(cwd).map_err(|it| it.to_string())?;
    Ok(())
}
