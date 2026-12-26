use std::{fs, path::Path};

use katana_acp_client::AiIntent;
use katana_chat_ui::{Attachment, FileResource};

use crate::markdown_output::MarkdownOutput;

use super::select;

fn assert_existing_edit_context(root: &Path, relative: &str) -> Result<(), String> {
    let source = root.join(relative);
    fs::write(&source, "original file content").map_err(|error| error.to_string())?;
    for target in [
        relative.to_string(),
        format!("./{relative}"),
        source.display().to_string(),
    ] {
        assert_edit_target(root, &target, relative)?;
    }
    Ok(())
}

fn assert_edit_target(root: &Path, target: &str, relative: &str) -> Result<(), String> {
    let context = select(&[], &format!("{target} を編集してください"), root)?;
    if context.intent != AiIntent::Modify
        || context.document.uri != format!("file://{relative}")
        || context.document.content != "original file content"
    {
        return Err(format!("filesystem edit context mismatch for {relative}"));
    }
    let request = katana_acp_client::AiRequest {
        intent: context.intent,
        context: context.document,
        prompt: relative.into(),
        history: Vec::new(),
    };
    assert_diff_candidate(&request, relative)
}

fn assert_diff_candidate(
    request: &katana_acp_client::AiRequest,
    relative: &str,
) -> Result<(), String> {
    let output = MarkdownOutput::from_ai_response(request, "updated file content")
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("diff candidate missing for {relative}"))?;
    match output {
        katana_chat_ui::ChatOutputKind::DiffCandidate(diff)
            if diff.target_path == relative
                && diff.original_content == "original file content"
                && diff.updated_content == "updated file content" =>
        {
            Ok(())
        }
        _ => Err(format!("filesystem edit diff mismatch for {relative}")),
    }
}

fn markdown_attachment() -> Attachment {
    Attachment::file(FileResource::new(
        "file://tmp/report.md",
        "text/markdown",
        "before",
        "before".len() as u64,
    ))
}

mod attachments;
mod creation;
mod edits;
