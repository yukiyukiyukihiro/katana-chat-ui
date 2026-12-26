use super::*;

impl ManualFloemState {
    pub(super) fn attach_paths(&mut self, paths: Vec<PathBuf>) -> Result<usize, String> {
        if paths.is_empty() {
            return Err("selected file list is empty".to_string());
        }
        let attachments = paths
            .iter()
            .map(|path| Self::attachment_from_path(path))
            .collect::<Result<Vec<_>, _>>()?;
        let count = attachments.len();
        for attachment in attachments {
            self.session.draft_mut().add_attachment(attachment);
        }
        Ok(count)
    }

    pub(super) fn attachment_from_path(path: &Path) -> Result<Attachment, String> {
        let text =
            fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
        let metadata =
            fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Attachment::file(FileResource::new(
            Self::file_uri(path)?,
            Self::mime_type(path),
            text,
            metadata.len(),
        )))
    }

    pub(super) fn file_uri(path: &Path) -> Result<String, String> {
        let Some(path) = path.to_str() else {
            return Err(format!("path is not UTF-8: {path:?}"));
        };
        Ok(format!("file://{path}"))
    }

    pub(super) fn mime_type(path: &Path) -> &'static str {
        match path.extension().and_then(|it| it.to_str()) {
            Some("md" | "markdown") => "text/markdown",
            Some("json") => "application/json",
            Some("rs") => "text/rust",
            Some("toml") => "application/toml",
            Some("yaml" | "yml") => "application/yaml",
            Some("txt") => "text/plain",
            _ => "text/plain",
        }
    }

    pub(super) fn provider_prompt(draft: &katana_chat_ui::ChatInputDraft) -> String {
        let mut prompt = draft.text.clone();
        for attachment in &draft.attachments {
            prompt.push_str("\n\n");
            prompt.push_str(&Self::attachment_prompt(attachment));
        }
        prompt
    }

    pub(super) fn attachment_prompt(attachment: &Attachment) -> String {
        match attachment {
            Attachment::FileResource(file) => {
                format!(
                    "Attached file: {}\n```\n{}\n```",
                    file.uri,
                    Self::prompt_attachment_text(&file.text)
                )
            }
            Attachment::Text(text) => {
                format!(
                    "Attached text: {}\n{}",
                    text.label,
                    Self::prompt_attachment_text(&text.text)
                )
            }
            Attachment::ImageResource(image) => {
                format!("Attached image: {} ({})", image.data_ref, image.mime_type)
            }
            Attachment::Unsupported(unsupported) => {
                format!("Unsupported attachment: {}", unsupported.label)
            }
        }
    }

    pub(super) fn prompt_attachment_text(text: &str) -> String {
        let mut chars = text.chars();
        let limited: String = chars.by_ref().take(MAX_ATTACHMENT_PROMPT_CHARS).collect();
        if chars.next().is_none() {
            return limited;
        }
        format!("{limited}{ATTACHMENT_TRUNCATED_NOTICE}")
    }
}
