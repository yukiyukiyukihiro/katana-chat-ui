use super::*;

#[test]
fn sample_markdown_prompt_creates_tmp_file_candidate() {
    assert_eq!(
        AgentFileRequest::detect_target_path(
            "マークダウンの記法を取り入れたsampleを./tmpにsample.mdとして出力してください。"
        ),
        Some(SAMPLE_MARKDOWN_PATH.to_string())
    );
}

#[test]
fn markdown_file_content_extracts_inner_fenced_block() {
    let content = "説明\n```markdown\n# sample\n\n- item\n```\n補足";

    assert_eq!(MarkdownFileContent::extract(content), "# sample\n\n- item");
}

#[test]
fn markdown_edit_prompt_detects_attached_tmp_file() -> Result<(), String> {
    let job = test_job_with_cwd(
        10,
        "tmp/sample.md を編集してください\nAttached file: file:///tmp/kcu/tmp/sample.md\n```markdown\n# before\n```",
        "/tmp/kcu",
    );

    let operation = AgentMarkdownOperation::detect(&job)
        .ok_or_else(|| "edit operation was not detected".to_string())?;
    let AgentMarkdownOperation::Edit {
        target_path,
        original_content,
    } = operation
    else {
        return Err("edit operation was not detected".to_string());
    };

    assert_eq!(target_path, "tmp/sample.md");
    assert_eq!(original_content, "# before");
    Ok(())
}

#[test]
fn katanagent_edit_response_emits_diff_candidate_output() -> Result<(), String> {
    let job = test_job_with_cwd(
        11,
        "tmp/sample.md を編集してください\nAttached file: file:///tmp/kcu/tmp/sample.md\n```markdown\n# before\n```",
        "/tmp/kcu",
    );
    let (sender, receiver) = channel();

    ManualProviderExecutor::emit_markdown_output_if_requested(&job, &sender, "# after");

    let events = receiver.try_iter().collect::<Vec<_>>();
    let event = events
        .first()
        .ok_or_else(|| "diff candidate output was not emitted".to_string())?;
    let ManualProviderEvent::Output {
        kind: ChatOutputKind::DiffCandidate(diff),
        ..
    } = event
    else {
        return Err("diff candidate output was not emitted".to_string());
    };
    assert_eq!(diff.target_path, "tmp/sample.md");
    assert_eq!(diff.original_content, "# before");
    assert_eq!(diff.updated_content, "# after");
    assert!(diff.summary.contains("tmp/sample.md"));
    assert!(diff.unified_diff.contains("-# before"));
    assert!(diff.unified_diff.contains("+# after"));
    Ok(())
}
