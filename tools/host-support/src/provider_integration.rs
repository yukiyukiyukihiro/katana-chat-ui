use crate::{
    AcpProviderExecutor, AcpProviderModel, AcpProviderProjection, ChatHostError, ChatHostState,
};
use katana_acp_client::protocol::AcpPermissionDecision;
use katana_chat_ui::AgentActivityKind;

mod activity;
mod history_context;
pub(crate) mod lifecycle;
mod permission;
mod poll;
mod projection;

use permission::PendingPermissionQueue;

pub struct AcpHostBridge {
    executor: AcpProviderExecutor,
    streaming: bool,
    cancelling: bool,
    pending_history_context: Option<katana_acp_client::AcpContentBlock>,
    committed_history_count: usize,
    staged_history_boundary: Option<usize>,
    pending_permissions: PendingPermissionQueue,
}

impl AcpHostBridge {
    pub fn new(executor: AcpProviderExecutor) -> Self {
        Self {
            executor,
            streaming: false,
            cancelling: false,
            pending_history_context: None,
            committed_history_count: 0,
            staged_history_boundary: None,
            pending_permissions: PendingPermissionQueue::default(),
        }
    }

    pub fn is_available(&self) -> bool {
        self.executor.is_available()
    }

    pub async fn submit(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        self.ensure_not_cancelling()?;
        self.set_history_context(host);
        let mut blocks = self
            .pending_history_context
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        blocks.extend(host.session.draft().to_acp_content_blocks());
        host.submit()?;
        host.session.start_assistant_stream(String::new())?;
        self.streaming = true;
        match self.executor.prompt(blocks).await.map_err(provider_error) {
            Ok(()) => {
                self.staged_history_boundary = Some(host.session.snapshot().messages.len());
                host.persist()
            }
            Err(error) => self.prompt_failed(host, error),
        }
    }

    pub async fn stop(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        if !self.streaming || self.cancelling {
            return Ok(());
        }
        self.executor.cancel().await.map_err(provider_error)?;
        self.cancelling = true;
        self.pending_permissions.clear();
        permission::clear(host);
        host.persist()?;
        Ok(())
    }

    pub async fn select_model(&self, model: &AcpProviderModel) -> Result<(), ChatHostError> {
        self.ensure_not_cancelling()?;
        self.executor
            .select_model(model)
            .await
            .map_err(provider_error)
    }

    pub async fn select_model_id(&self, id: &str) -> Result<(), ChatHostError> {
        self.ensure_not_cancelling()?;
        self.executor
            .select_model_id(id)
            .await
            .map_err(provider_error)
    }

    pub async fn respond_permission(
        &mut self,
        host: &mut ChatHostState,
        request_id: u64,
        decision: AcpPermissionDecision,
    ) -> Result<(), ChatHostError> {
        self.ensure_not_cancelling()?;
        permission::validate(host, request_id, &decision)?;
        self.executor
            .choose_permission(request_id, decision)
            .await
            .map_err(provider_error)?;
        self.pending_permissions.advance(host);
        host.persist()?;
        Ok(())
    }

    pub async fn cancel_permission(&self, request_id: u64) -> Result<(), ChatHostError> {
        self.executor
            .choose_permission(request_id, AcpPermissionDecision::Cancelled)
            .await
            .map_err(provider_error)
    }

    pub fn try_next_projection(&mut self) -> Option<AcpProviderProjection> {
        self.executor.try_next_projection()
    }

    fn prompt_failed(
        &mut self,
        host: &mut ChatHostState,
        error: ChatHostError,
    ) -> Result<(), ChatHostError> {
        self.cancelling = false;
        self.pending_permissions.clear();
        self.staged_history_boundary = None;
        self.pending_history_context = None;
        lifecycle::fail(host, &mut self.streaming, error.to_string())?;
        host.persist()?;
        Err(error)
    }

    fn ensure_stream(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        if !self.streaming {
            host.session.start_assistant_stream(String::new())?;
            self.streaming = true;
        }
        Ok(())
    }

    fn ensure_not_cancelling(&self) -> Result<(), ChatHostError> {
        if self.cancelling {
            return Err(ChatHostError::Provider(
                "ACP provider is still cancelling the active prompt".into(),
            ));
        }
        Ok(())
    }
}

fn provider_error(error: katana_acp_client::AcpError) -> ChatHostError {
    ChatHostError::Provider(error.to_string())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
const TEST_PERMISSION_ID: u64 = 7;
