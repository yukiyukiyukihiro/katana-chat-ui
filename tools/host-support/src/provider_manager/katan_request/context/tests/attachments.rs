use super::*;

#[test]
fn non_markdown_attachment_keeps_chat_context() -> Result<(), String> {
    let attachments = vec![Attachment::file(FileResource::new(
        "file://tmp/data.txt",
        "text/plain",
        "payload",
        7,
    ))];
    let context = select(&attachments, "添付を編集", Path::new("/workspace"))?;
    (context.document.uri == "katanagent://chat")
        .then_some(())
        .ok_or_else(|| "non-markdown attachment was discarded into an edit context".to_string())
}

#[test]
fn create_context_flows_into_a_file_candidate() -> Result<(), String> {
    let context = select(&[], "tmp/generated.md を作成", Path::new("/workspace"))?;
    let request = katana_acp_client::AiRequest {
        intent: context.intent,
        context: context.document,
        prompt: "tmp/generated.md を作成".into(),
        history: Vec::new(),
    };
    let output = MarkdownOutput::from_ai_response(&request, "# Generated")
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "structured output was missing".to_string())?;
    matches!(output, katana_chat_ui::ChatOutputKind::FileCandidate(file) if file.path == "tmp/generated.md")
        .then_some(())
        .ok_or_else(|| "request context did not produce a file candidate".to_string())
}

#[test]
fn markdown_attachment_precedes_prompt_path_without_filesystem_read() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let tmp = root.path().join("tmp");
    fs::create_dir(&tmp).map_err(|error| error.to_string())?;
    fs::write(tmp.join("prompt.md"), "prompt file must not win")
        .map_err(|error| error.to_string())?;
    let attachment = markdown_attachment();
    for prompt in [
        "tmp/prompt.md を編集してください",
        "tmp/missing-prompt.md を編集してください",
    ] {
        let context = select(std::slice::from_ref(&attachment), prompt, root.path())?;
        if context.intent != AiIntent::Modify
            || context.document.uri != "file://tmp/report.md"
            || context.document.content != "before"
        {
            return Err(format!("legacy attachment precedence changed for {prompt}"));
        }
    }
    Ok(())
}
