use super::*;

#[cfg(test)]
pub(super) struct ManualProviderMock;

#[cfg(test)]
impl ManualProviderMock {
    pub(super) fn should_fail(job: &ManualProviderJob) -> bool {
        job.prompt.contains("__KCU_MOCK_FAIL__")
    }

    pub(super) fn thinking(job: &ManualProviderJob) -> Option<String> {
        let thinking = job.thinking.as_deref()?;
        if matches!(thinking, "false" | "default") {
            return None;
        }
        Some(format!(
            "入力内容を読み取り、{} の設定に合わせて回答方針を組み立てています。",
            thinking
        ))
    }

    pub(super) fn response(job: &ManualProviderJob) -> String {
        format!(
            "mock provider response\n\n- provider: {}\n- endpoint: {}\n- model: {}\n- thinking: {}\n- permission: {}\n- cwd: {}\n- prompt chars: {}\n\n```text\n{}\n```",
            job.vendor_id,
            job.endpoint.as_deref().unwrap_or("unavailable"),
            job.model.as_deref().unwrap_or("unavailable"),
            job.thinking.as_deref().unwrap_or("unavailable"),
            job.permission.as_deref().unwrap_or("unavailable"),
            job.cwd,
            job.prompt.chars().count(),
            job.prompt
        )
    }

    pub(super) fn outputs(job: &ManualProviderJob) -> Vec<ChatOutputKind> {
        vec![
            ChatOutputKind::FileCandidate(FileCandidateOutput::new(
                format!("{}/tmp/kcu-generated.md", job.cwd),
                "text/markdown",
                format!("# Mock output\n\nprovider: {}\n", job.vendor_id),
            )),
            ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
                format!("{}/tmp/kcu-generated.md", job.cwd),
                "before",
                "after",
                "--- a/tmp/kcu-generated.md\n+++ b/tmp/kcu-generated.md\n@@ -1 +1 @@\n-before\n+after",
                "tmp/kcu-generated.md を更新",
            )),
            ChatOutputKind::ToolResult(ToolResultOutput::new(
                "mock-provider",
                format!(
                    "model={} endpoint={}",
                    job.model.as_deref().unwrap_or("unavailable"),
                    job.endpoint.as_deref().unwrap_or("unavailable")
                ),
            )),
            ChatOutputKind::PermissionRequest(PermissionRequestOutput::new(
                "mock permission",
                format!(
                    "{} requires host approval before applying generated changes",
                    job.vendor_id
                ),
            )),
        ]
    }
}

#[cfg(test)]
mod mock_tests {
    use super::{ManualProviderExecution, ManualProviderJob, ManualProviderMock};

    #[test]
    pub(super) fn thinking_false_does_not_emit_thinking_log() {
        let job = job_with_thinking("false");

        assert_eq!(ManualProviderMock::thinking(&job), None);
    }

    #[test]
    pub(super) fn thinking_log_is_not_provider_configuration_dump() {
        let job = job_with_thinking("high");
        let log = ManualProviderMock::thinking(&job);

        assert!(log.as_deref().is_some_and(|it| it.contains("回答方針")));
        assert!(!log.as_deref().is_some_and(|it| it.contains("cwd=")));
        assert!(!log.as_deref().is_some_and(|it| it.contains("provider=")));
    }

    pub(super) fn job_with_thinking(thinking: &str) -> ManualProviderJob {
        ManualProviderJob {
            assistant_message_id: 2,
            vendor_id: "claude-code".to_string(),
            execution: ManualProviderExecution::MockAgent,
            endpoint: None,
            model: Some("claude-sonnet-4-6".to_string()),
            thinking: Some(thinking.to_string()),
            permission: Some("default".to_string()),
            prompt: "こんにちは".to_string(),
            cwd: "/tmp/kcu".to_string(),
        }
    }
}
