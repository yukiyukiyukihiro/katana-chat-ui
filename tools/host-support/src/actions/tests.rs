use std::fs;

use katana_chat_ui::{
    ChatOutput, ChatOutputKind, ChatSession, DiffCandidateOutput, FileCandidateOutput,
    VendorUiState,
};

use super::{ChatHostError, ChatHostState};
use crate::{ChatHistoryStore, ChatOutputExecutor};

#[test]
fn rollback_undo_preserves_external_change_and_reports_both_errors()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    fs::create_dir_all(root.path().join("tmp"))?;
    fs::write(root.path().join("tmp/external.md"), "external")?;
    let kind = ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
        "tmp/external.md",
        "before",
        "after",
        "diff",
        "edit",
    ));
    let (host, output) = host_and_output(root.path(), kind)?;
    let error = host.rollback_undo(&output, "history commit failed".to_string());
    assert!(
        matches!(error, ChatHostError::History(reason) if reason.contains("history commit failed") && reason.contains("output rollback failed"))
    );
    assert_eq!(
        fs::read_to_string(root.path().join("tmp/external.md"))?,
        "external"
    );
    Ok(())
}

#[test]
fn rollback_apply_reports_compensation_failure_without_creating_output()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    fs::create_dir_all(root.path().join("tmp"))?;
    fs::write(root.path().join("tmp/external.md"), "external")?;
    let kind = ChatOutputKind::FileCandidate(FileCandidateOutput::new(
        "tmp/external.md",
        "text/markdown",
        "generated",
    ));
    let (host, output) = host_and_output(root.path(), kind)?;
    let error = host.rollback_apply(&output, "history commit failed".to_string());
    assert!(
        matches!(error, ChatHostError::History(reason) if reason.contains("history commit failed") && reason.contains("output rollback failed"))
    );
    assert_eq!(
        fs::read_to_string(root.path().join("tmp/external.md"))?,
        "external"
    );
    Ok(())
}

fn host_and_output(
    root: &std::path::Path,
    kind: ChatOutputKind,
) -> Result<(ChatHostState, ChatOutput), Box<dyn std::error::Error>> {
    let mut session = ChatSession::new();
    session.set_provider_configured("KatanAgent");
    session.set_vendor_ui_state(VendorUiState::for_vendor("katanagent"));
    let message = session.start_assistant_stream("response")?;
    let output_id = session.add_output(message, kind)?;
    let output = session.output(output_id)?.clone();
    let host = ChatHostState::new(
        session,
        ChatHistoryStore::new(root.to_path_buf()),
        ChatOutputExecutor::new(root.to_path_buf()),
    )?;
    Ok((host, output))
}
