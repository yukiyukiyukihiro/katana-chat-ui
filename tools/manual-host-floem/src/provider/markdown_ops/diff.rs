pub(crate) struct MarkdownDiff;

impl MarkdownDiff {
    pub(crate) fn unified(target_path: &str, original: &str, updated: &str) -> String {
        format!(
            "--- a/{target_path}\n+++ b/{target_path}\n@@ -1,{} +1,{} @@\n{}{}",
            Self::line_count(original),
            Self::line_count(updated),
            Self::removed_lines(original),
            Self::added_lines(updated),
        )
    }

    fn removed_lines(content: &str) -> String {
        content.lines().map(|line| format!("-{line}\n")).collect()
    }

    fn added_lines(content: &str) -> String {
        content.lines().map(|line| format!("+{line}\n")).collect()
    }

    fn line_count(content: &str) -> usize {
        content.lines().count().max(1)
    }
}
