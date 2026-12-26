use super::*;

impl KatanSlot {
    #[cfg(test)]
    pub(in crate::provider_manager) fn test_streaming_slot(
        executor: KatanAgentOllamaExecutor,
        cancelled: bool,
    ) -> (Self, UnboundedSender<KatanEvent>) {
        let (event_sender, events) = unbounded_channel();
        let (cancel, _cancellation) = unbounded_channel();
        let selected_model = executor.selected_model_id().map(str::to_owned);
        (
            Self {
                state: KatanState::Streaming {
                    cancel,
                    cancelled,
                    selected_model,
                },
                events,
                event_sender: event_sender.clone(),
            },
            event_sender,
        )
    }

    #[cfg(test)]
    pub(in crate::provider_manager) fn test_ready_slot(
        executor: KatanAgentOllamaExecutor,
    ) -> (Self, UnboundedSender<KatanEvent>) {
        let (event_sender, events) = unbounded_channel();
        (
            Self {
                state: KatanState::Ready(executor),
                events,
                event_sender: event_sender.clone(),
            },
            event_sender,
        )
    }

    #[cfg(test)]
    pub(in crate::provider_manager) fn test_slot() -> (Self, UnboundedSender<KatanEvent>) {
        let (event_sender, events) = unbounded_channel();
        (
            Self {
                state: KatanState::Unavailable,
                events,
                event_sender: event_sender.clone(),
            },
            event_sender,
        )
    }
}
