use super::*;

impl KatanAgentOllamaAgent {
    pub(super) fn from_job(job: &ManualProviderJob) -> Result<Self, String> {
        let endpoint = job
            .endpoint
            .clone()
            .ok_or_else(|| "Ollama endpoint is not configured".to_string())?;
        let model = job
            .model
            .as_deref()
            .map(raw_ollama_model)
            .ok_or_else(|| "Ollama model is not configured".to_string())?;
        Ok(Self {
            endpoint,
            model,
            thinking: Self::ollama_thinking_option(job.thinking.as_deref()),
        })
    }

    pub(super) fn execute(
        &self,
        job: &ManualProviderJob,
        sender: &Sender<ManualProviderEvent>,
    ) -> Result<String, AcpError> {
        let provider = OllamaProvider::new(Some(self.endpoint.clone()), Some(self.model.clone()))?;
        let request = Self::request(job);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| AcpError::Transport(error.to_string()))?;
        let mut content_buffer = String::new();
        runtime.block_on(provider.execute_streaming_with_thinking(
            &request,
            self.thinking.clone(),
            |event| Self::handle_stream_event(event, job, sender, &mut content_buffer),
        ))?;
        if content_buffer.trim().is_empty() {
            return Err(AcpError::Protocol("Ollama response was empty".to_string()));
        }
        Ok(content_buffer)
    }

    pub(super) fn request(job: &ManualProviderJob) -> AiRequest {
        let operation = AgentMarkdownOperation::detect(job);
        let intent = operation
            .as_ref()
            .map_or(AiIntent::Create, AgentMarkdownOperation::intent);
        let context = operation
            .as_ref()
            .map_or_else(|| Self::fallback_context(job), |it| it.context(&job.cwd));
        let prompt = operation.as_ref().map_or_else(
            || AgentFileRequest::fallback_prompt(&job.prompt),
            |it| it.prompt(&job.prompt),
        );
        AiRequest {
            intent,
            context,
            prompt,
            history: vec![ChatTurn {
                role: ChatRole::System,
                content: agent_system_prompt(job.permission.as_deref()),
            }],
        }
    }

    pub(super) fn fallback_context(job: &ManualProviderJob) -> DocumentContext {
        DocumentContext {
            uri: format!("file://{}/{}", job.cwd, SAMPLE_MARKDOWN_PATH),
            content: String::new(),
            cursor_offset: 0,
            diagnostics: Vec::new(),
        }
    }

    pub(super) fn handle_stream_event(
        event: AiStreamEvent,
        job: &ManualProviderJob,
        sender: &Sender<ManualProviderEvent>,
        content_buffer: &mut String,
    ) -> Result<(), AcpError> {
        match event {
            AiStreamEvent::Content(content) => {
                content_buffer.push_str(&content);
                let _ = sender.send(ManualProviderEvent::Chunk {
                    assistant_message_id: job.assistant_message_id,
                    vendor_id: job.vendor_id.clone(),
                    content,
                });
            }
            AiStreamEvent::Thinking(content) => {
                if Self::thinking_enabled(job.thinking.as_deref()) {
                    let _ = sender.send(ManualProviderEvent::ThinkingChunk {
                        assistant_message_id: job.assistant_message_id,
                        vendor_id: job.vendor_id.clone(),
                        content,
                    });
                }
            }
        }
        Ok(())
    }

    pub(super) fn ollama_thinking_option(thinking: Option<&str>) -> Option<String> {
        match thinking {
            Some("low" | "medium" | "high") => thinking.map(ToString::to_string),
            _ => Some("false".to_string()),
        }
    }

    pub(super) fn thinking_enabled(thinking: Option<&str>) -> bool {
        matches!(thinking, Some("low" | "medium" | "high"))
    }
}
