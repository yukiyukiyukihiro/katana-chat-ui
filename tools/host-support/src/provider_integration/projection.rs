use super::{
    AcpHostBridge, AcpProviderModel, AcpProviderProjection, AgentActivityKind, ChatHostError,
    ChatHostState, activity, lifecycle, permission,
};

impl AcpHostBridge {
    pub fn apply_projection(
        &mut self,
        host: &mut ChatHostState,
        projection: AcpProviderProjection,
    ) -> Result<(), ChatHostError> {
        if self.cancelling {
            return self.apply_cancelling_projection(host, projection);
        }
        self.apply_active_projection(host, projection)
    }

    pub(super) fn apply_active_projection(
        &mut self,
        host: &mut ChatHostState,
        projection: AcpProviderProjection,
    ) -> Result<(), ChatHostError> {
        match projection {
            AcpProviderProjection::Connecting => self.connecting(host),
            AcpProviderProjection::Unchanged | AcpProviderProjection::ConfigUpdated { .. } => {
                Ok(())
            }
            AcpProviderProjection::Ready { models } => self.ready(host, models),
            AcpProviderProjection::Permission {
                request_id,
                context,
                options,
            } => self.queue_permission(host, request_id, context, options),
            AcpProviderProjection::ConfigRejected { message, .. } => {
                lifecycle::config_rejected(host, message)
            }
            AcpProviderProjection::Unavailable(reason) | AcpProviderProjection::Failed(reason) => {
                self.fail(host, reason)
            }
            stream => self.apply_stream(host, stream),
        }
    }

    pub(super) fn connecting(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        self.pending_permissions.clear();
        lifecycle::connecting(host);
        Ok(())
    }

    pub(super) fn ready(
        &mut self,
        host: &mut ChatHostState,
        models: Vec<AcpProviderModel>,
    ) -> Result<(), ChatHostError> {
        host.provider_ready(&self.executor.profile.vendor_id, &models, false);
        Ok(())
    }

    pub(super) fn queue_permission(
        &mut self,
        host: &mut ChatHostState,
        request_id: u64,
        context: katana_acp_client::protocol::AcpPermissionContext,
        options: Vec<katana_acp_client::protocol::AcpPermissionOption>,
    ) -> Result<(), ChatHostError> {
        permission::enqueue(
            host,
            &mut self.pending_permissions,
            request_id,
            context,
            options,
        );
        Ok(())
    }

    pub(crate) fn apply_restored_ready_projection(
        &mut self,
        host: &mut ChatHostState,
        models: Vec<AcpProviderModel>,
    ) -> Result<(), ChatHostError> {
        host.provider_ready(&self.executor.profile.vendor_id, &models, true);
        Ok(())
    }

    pub(super) fn apply_stream(
        &mut self,
        host: &mut ChatHostState,
        projection: AcpProviderProjection,
    ) -> Result<(), ChatHostError> {
        match projection {
            AcpProviderProjection::Text(text) => self.text(host, text),
            AcpProviderProjection::Thinking(text) => self.thinking(host, text),
            AcpProviderProjection::Activity(kind) => self.activity(host, kind),
            AcpProviderProjection::Finished => self.finish(host),
            _ => Ok(()),
        }
    }

    pub(super) fn apply_cancelling_projection(
        &mut self,
        host: &mut ChatHostState,
        projection: AcpProviderProjection,
    ) -> Result<(), ChatHostError> {
        match projection {
            AcpProviderProjection::Text(_)
            | AcpProviderProjection::Thinking(_)
            | AcpProviderProjection::Activity(_)
            | AcpProviderProjection::Permission { .. } => Ok(()),
            AcpProviderProjection::Finished => {
                self.cancelling = false;
                self.finish(host)
            }
            AcpProviderProjection::Unavailable(reason) | AcpProviderProjection::Failed(reason) => {
                self.cancelling = false;
                self.fail(host, reason)
            }
            /* WHY: 設定の確定・拒否は取消対象の応答本文とは独立して反映する。 */
            configuration => self.apply_active_projection(host, configuration),
        }
    }

    pub(super) fn text(
        &mut self,
        host: &mut ChatHostState,
        text: String,
    ) -> Result<(), ChatHostError> {
        self.ensure_stream(host)?;
        host.session.append_assistant_chunk(text)?;
        host.session
            .set_assistant_activity(AgentActivityKind::Generating)?;
        Ok(())
    }

    pub(super) fn thinking(
        &mut self,
        host: &mut ChatHostState,
        text: String,
    ) -> Result<(), ChatHostError> {
        self.ensure_stream(host)?;
        host.session.append_assistant_thinking("Thinking", text)?;
        Ok(())
    }

    pub(super) fn activity(
        &mut self,
        host: &mut ChatHostState,
        kind: AgentActivityKind,
    ) -> Result<(), ChatHostError> {
        self.ensure_stream(host)?;
        activity::project(host, kind)
    }

    pub(super) fn finish(&mut self, host: &mut ChatHostState) -> Result<(), ChatHostError> {
        self.pending_permissions.clear();
        let result = lifecycle::complete(host, &mut self.streaming);
        self.commit_history_context(host);
        result
    }

    pub(super) fn fail(
        &mut self,
        host: &mut ChatHostState,
        reason: String,
    ) -> Result<(), ChatHostError> {
        self.pending_permissions.clear();
        self.staged_history_boundary = None;
        self.pending_history_context = None;
        lifecycle::fail(host, &mut self.streaming, reason)
    }
}
