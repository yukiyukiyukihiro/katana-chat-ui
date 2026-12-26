use crate::report::HostReport;
use katana_chat_ui::{
    Attachment, ChatInputDraft, ChatOutputKind, ChatRenderModel, ChatSession, ChatUiSurface,
    ContextUsageSnapshot, DiffCandidateOutput, FileCandidateOutput, FileResource, OutputStatus,
    VendorUiState,
};
use katana_chat_ui_floem::{FloemChatView, FloemKucCallbacks};

pub(super) struct HostFixture;

impl HostFixture {
    pub(super) fn run(&self) -> Result<HostReport, Box<dyn std::error::Error>> {
        let mut session = Self::session();
        let ready = session.render_model();
        let path_drop_uri = Self::path_drop_uri();
        let streaming = Self::submit_and_capture_streaming(&mut session)?;
        let assistant_id = Self::finish_and_start_handoff(&mut session)?;
        Self::add_outputs(&mut session, assistant_id)?;

        let model = session.render_model();
        let surface = ChatUiSurface::from_render_model(&model);
        let handoff_json = serde_json::to_string(&model.outputs)?;
        Self::smoke_construct_floem_widget(surface.clone())?;

        Ok(HostReport::from_render_model(
            &ready,
            &streaming,
            path_drop_uri,
            &surface,
            &model.outputs,
            &handoff_json,
        ))
    }

    fn session() -> ChatSession {
        let mut session = ChatSession::new();
        session.set_provider_configured("Claude Code");
        const TOKEN_USAGE: u64 = 750;
        const CONTEXT_WINDOW: u64 = 1000;
        session.set_context_usage(ContextUsageSnapshot::new(TOKEN_USAGE, CONTEXT_WINDOW));
        session.set_vendor_ui_state(Self::vendor_state());
        session.draft_mut().set_text("summarize");
        session
            .draft_mut()
            .add_attachment(Attachment::file(FileResource::new(
                "file:///tmp/kcu-fixture.md",
                "text/markdown",
                "# Fixture",
                "# Fixture".len() as u64,
            )));
        session
    }

    fn path_drop_uri() -> String {
        let path_drop = ChatInputDraft::request_path_drop("/tmp/kcu-fixture.md", "text/markdown");
        path_drop.uri
    }

    fn submit_and_capture_streaming(
        session: &mut ChatSession,
    ) -> Result<ChatRenderModel, katana_chat_ui::ChatSessionError> {
        session.submit_draft()?;
        session.start_assistant_stream("reading")?;
        let streaming = session.render_model();
        session.finish_assistant_message()?;
        Ok(streaming)
    }

    fn finish_and_start_handoff(
        session: &mut ChatSession,
    ) -> Result<u64, katana_chat_ui::ChatSessionError> {
        let assistant_id = session.start_assistant_stream("handoff")?;
        session.finish_assistant_message()?;
        Ok(assistant_id)
    }

    fn add_outputs(
        session: &mut ChatSession,
        assistant_id: u64,
    ) -> Result<(), katana_chat_ui::ChatSessionError> {
        let output_id = session.add_output(
            assistant_id,
            ChatOutputKind::FileCandidate(FileCandidateOutput::new(
                "tmp/generated.md",
                "text/markdown",
                "# generated",
            )),
        )?;
        session.set_output_status(output_id, OutputStatus::PendingHost)?;
        session.add_output(
            assistant_id,
            ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
                "src/lib.rs",
                "before",
                "after",
                "--- a/src/lib.rs\n+++ b/src/lib.rs\n",
                "src/lib.rs を更新",
            )),
        )?;
        Ok(())
    }

    fn vendor_state() -> VendorUiState {
        VendorUiState::for_vendor("claude-code")
            .with_available_vendors(vec![
                "claude-code".to_string(),
                "codex-cli".to_string(),
                "github-copilot".to_string(),
                "opencode".to_string(),
            ])
            .with_models(vec!["claude-sonnet-4-6".to_string()], "claude-sonnet-4-6")
            .with_thinking(vec!["default".to_string(), "medium".to_string()], "default")
            .with_permission_modes(vec!["default".to_string(), "auto".to_string()], "default")
    }

    fn smoke_construct_floem_widget(
        surface: ChatUiSurface,
    ) -> Result<(), katana_chat_ui::kuc::ChatUiRuntimeError> {
        let surface = floem::prelude::RwSignal::new(surface);
        let draft = floem::prelude::RwSignal::new(String::new());
        let _view = FloemChatView::mount(
            surface,
            draft,
            1.0,
            FloemKucCallbacks {
                on_action: |_| {},
                on_draft: |_| {},
            },
        )?;
        Ok(())
    }
}
