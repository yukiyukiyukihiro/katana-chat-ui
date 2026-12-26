use super::{ATTACHED_FILE_PREFIX, MarkdownFileContent};

pub(super) struct MarkdownAttachment {
    pub(super) relative_path: String,
    pub(super) content: String,
}

impl MarkdownAttachment {
    pub(super) fn extract(cwd: &str, prompt: &str) -> Option<Self> {
        let mut lines = prompt.lines();
        while let Some(line) = lines.next() {
            let Some(path) = line.trim().strip_prefix(ATTACHED_FILE_PREFIX) else {
                continue;
            };
            let remaining = lines.collect::<Vec<_>>().join("\n");
            return Self::from_path_and_content(cwd, path.trim(), &remaining);
        }
        None
    }

    fn from_path_and_content(cwd: &str, path: &str, content: &str) -> Option<Self> {
        let relative_path = Self::relative_tmp_markdown_path(cwd, path)?;
        let content = MarkdownFileContent::first_fenced_block(content)?;
        Some(Self {
            relative_path,
            content,
        })
    }

    fn relative_tmp_markdown_path(cwd: &str, absolute_path: &str) -> Option<String> {
        let prefix = format!("{}/", cwd.trim_end_matches('/'));
        let relative_path = absolute_path.strip_prefix(&prefix)?;
        if !Self::is_safe_tmp_markdown_path(relative_path) {
            return None;
        }
        Some(relative_path.to_string())
    }

    fn is_safe_tmp_markdown_path(path: &str) -> bool {
        path.starts_with("tmp/")
            && (path.ends_with(".md") || path.ends_with(".markdown"))
            && path.split('/').all(|part| !part.is_empty() && part != "..")
    }
}
