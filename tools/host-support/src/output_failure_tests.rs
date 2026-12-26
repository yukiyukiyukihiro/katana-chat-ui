use std::fs;

use katana_chat_ui::{
    ChatOutputKind, ChatSession, ChatUiAction, DiffCandidateOutput, FileCandidateOutput,
    HostActionKind, OutputStatus, VendorUiState,
};

use crate::{ChatHistoryStore, ChatHostState, ChatOutputExecutor};

fn action(output_id: u64, kind: HostActionKind) -> ChatUiAction {
    ChatUiAction::Output { output_id, kind }
}

fn host(root: &std::path::Path) -> Result<ChatHostState, crate::ChatHostError> {
    let mut session = ChatSession::new();
    session.set_provider_configured("KatanAgent");
    session.set_vendor_ui_state(VendorUiState::for_vendor("katanagent"));
    ChatHostState::new(
        session,
        ChatHistoryStore::new(root.to_path_buf()),
        ChatOutputExecutor::new(root.to_path_buf()),
    )
}

fn state_with_outputs(
    root: &std::path::Path,
) -> Result<(ChatHostState, u64, u64), Box<dyn std::error::Error>> {
    let mut host = host(root)?;
    let message = host.session_mut().start_assistant_stream("response")?;
    let file_id = add_file_output(&mut host, message)?;
    let diff_id = add_diff_output(&mut host, message)?;
    Ok((host, file_id, diff_id))
}

fn add_file_output(
    host: &mut ChatHostState,
    message: u64,
) -> Result<u64, katana_chat_ui::ChatSessionError> {
    host.session_mut().add_output(
        message,
        ChatOutputKind::FileCandidate(FileCandidateOutput::new(
            "tmp/generated.md",
            "text/markdown",
            "generated",
        )),
    )
}

fn add_diff_output(
    host: &mut ChatHostState,
    message: u64,
) -> Result<u64, katana_chat_ui::ChatSessionError> {
    host.session_mut().add_output(
        message,
        ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
            "tmp/edited.md",
            "before",
            "after",
            "diff",
            "edit",
        )),
    )
}

fn block_session_record(root: &std::path::Path, session_id: &str) -> Result<(), std::io::Error> {
    let path = root
        .join("tmp/harness-katanagent/sessions")
        .join(format!("{session_id}.json"));
    fs::create_dir_all(
        path.parent()
            .ok_or_else(|| std::io::Error::other("session parent missing"))?,
    )?;
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_dir() => return Ok(()),
        Ok(_) => fs::remove_file(&path)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    fs::create_dir(path)
}

mod output_failure_cases;
mod output_failure_rollback_cases;
