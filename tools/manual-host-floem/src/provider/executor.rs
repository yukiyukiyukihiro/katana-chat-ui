use super::*;

#[cfg(test)]
use super::mock::ManualProviderMock;
impl ManualProviderExecutor {
    pub(crate) fn execute(job: ManualProviderJob, sender: Sender<ManualProviderEvent>) {
        match job.execution {
            ManualProviderExecution::KatanAgentOllamaAgent => {
                Self::execute_katanagent_ollama(job, sender);
            }
            ManualProviderExecution::Unavailable => {
                Self::send_failed(job, sender, "provider execution is unavailable");
            }
            #[cfg(test)]
            ManualProviderExecution::MockAgent => Self::execute_mock(job, sender),
        }
    }

    pub(super) fn execute_katanagent_ollama(
        job: ManualProviderJob,
        sender: Sender<ManualProviderEvent>,
    ) {
        let agent = match KatanAgentOllamaAgent::from_job(&job) {
            Ok(agent) => agent,
            Err(error) => {
                Self::send_failed(job, sender, error);
                return;
            }
        };
        match agent.execute(&job, &sender) {
            Ok(content) => {
                Self::emit_markdown_output_if_requested(&job, &sender, &content);
                Self::emit_finished(job, &sender);
            }
            Err(error) => Self::send_failed(job, sender, error.to_string()),
        }
    }

    pub(super) fn send_failed(
        job: ManualProviderJob,
        sender: Sender<ManualProviderEvent>,
        error: impl Into<String>,
    ) {
        let _ = sender.send(ManualProviderEvent::Failed {
            assistant_message_id: job.assistant_message_id,
            vendor_id: job.vendor_id,
            error: error.into(),
        });
    }

    pub(super) fn emit_markdown_output_if_requested(
        job: &ManualProviderJob,
        sender: &Sender<ManualProviderEvent>,
        content: &str,
    ) {
        let Some(operation) = AgentMarkdownOperation::detect(job) else {
            return;
        };
        let _ = sender.send(ManualProviderEvent::Output {
            assistant_message_id: job.assistant_message_id,
            vendor_id: job.vendor_id.clone(),
            kind: operation.output_kind(content),
        });
    }

    #[cfg(test)]
    pub(super) fn execute_mock(job: ManualProviderJob, sender: Sender<ManualProviderEvent>) {
        if Self::emit_failure_if_needed(&job, &sender) {
            return;
        }
        Self::emit_thinking(&job, &sender);
        Self::emit_response(&job, &sender);
        Self::emit_outputs(&job, &sender);
        Self::emit_finished(job, &sender);
    }

    #[cfg(test)]
    pub(super) fn emit_failure_if_needed(
        job: &ManualProviderJob,
        sender: &Sender<ManualProviderEvent>,
    ) -> bool {
        if !ManualProviderMock::should_fail(job) {
            return false;
        }
        let _ = sender.send(ManualProviderEvent::Failed {
            assistant_message_id: job.assistant_message_id,
            vendor_id: job.vendor_id.clone(),
            error: "mock failure requested".to_string(),
        });
        true
    }

    #[cfg(test)]
    pub(super) fn emit_thinking(job: &ManualProviderJob, sender: &Sender<ManualProviderEvent>) {
        let Some(content) = ManualProviderMock::thinking(job) else {
            return;
        };
        let _ = sender.send(ManualProviderEvent::ThinkingChunk {
            assistant_message_id: job.assistant_message_id,
            vendor_id: job.vendor_id.clone(),
            content,
        });
    }

    #[cfg(test)]
    pub(super) fn emit_response(job: &ManualProviderJob, sender: &Sender<ManualProviderEvent>) {
        let _ = sender.send(ManualProviderEvent::Chunk {
            assistant_message_id: job.assistant_message_id,
            vendor_id: job.vendor_id.clone(),
            content: ManualProviderMock::response(job),
        });
    }

    #[cfg(test)]
    pub(super) fn emit_outputs(job: &ManualProviderJob, sender: &Sender<ManualProviderEvent>) {
        for kind in ManualProviderMock::outputs(job) {
            let _ = sender.send(ManualProviderEvent::Output {
                assistant_message_id: job.assistant_message_id,
                vendor_id: job.vendor_id.clone(),
                kind,
            });
        }
    }

    pub(super) fn emit_finished(job: ManualProviderJob, sender: &Sender<ManualProviderEvent>) {
        let _ = sender.send(ManualProviderEvent::Finished {
            assistant_message_id: job.assistant_message_id,
            vendor_id: job.vendor_id,
        });
    }
}
