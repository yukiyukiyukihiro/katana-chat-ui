use super::*;

#[test]
fn failed_undo_preserves_external_content_and_persists_reason()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let mut host = host(root.path())?;
    host.session_mut().draft_mut().set_text("create a file");
    let message = host.session_mut().submit_draft()?;
    let output = host.session_mut().add_output(
        message,
        ChatOutputKind::FileCandidate(FileCandidateOutput::new(
            "tmp/a.md",
            "text/markdown",
            "ours",
        )),
    )?;
    host.dispatch(action(output, HostActionKind::CreateFile))?;
    std::fs::write(root.path().join("tmp/a.md"), "external edit")?;
    assert!(
        host.dispatch(action(output, HostActionKind::UndoChange))
            .is_err()
    );
    assert_eq!(
        std::fs::read_to_string(root.path().join("tmp/a.md"))?,
        "external edit"
    );
    let restored = self::host(root.path())?;
    assert!(matches!(
        &restored.session().output(output)?.status,
        OutputStatus::Failed(reason) if reason.contains("content changed")
    ));
    Ok(())
}
