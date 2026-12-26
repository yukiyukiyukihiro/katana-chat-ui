use crate::{ChatHostError, ChatHostState};
use katana_acp_client::protocol::{
    AcpPermissionContext, AcpPermissionDecision, AcpPermissionOption,
};
use katana_chat_ui::{VendorUiOption, VendorUiPermissionRequest};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct PendingPermissionQueue {
    queued: VecDeque<VendorUiPermissionRequest>,
}

impl PendingPermissionQueue {
    pub(super) fn enqueue(&mut self, host: &mut ChatHostState, request: VendorUiPermissionRequest) {
        if host.session.vendor_ui_state().pending_permission.is_none() {
            show(host, request);
        } else {
            self.queued.push_back(request);
        }
    }

    pub(super) fn advance(&mut self, host: &mut ChatHostState) {
        let next = self.queued.pop_front();
        let mut vendor = host.session.vendor_ui_state().clone();
        vendor.pending_permission = next;
        host.session.set_vendor_ui_state(vendor);
    }

    pub(super) fn clear(&mut self) {
        self.queued.clear();
    }
}

pub(super) fn enqueue(
    host: &mut ChatHostState,
    queue: &mut PendingPermissionQueue,
    request_id: u64,
    context: AcpPermissionContext,
    options: Vec<AcpPermissionOption>,
) {
    queue.enqueue(host, request(request_id, context, options));
}

fn request(
    request_id: u64,
    context: AcpPermissionContext,
    options: Vec<AcpPermissionOption>,
) -> VendorUiPermissionRequest {
    VendorUiPermissionRequest {
        request_id,
        tool_call_id: Some(context.tool_call_id),
        title: context.title,
        details: context.details,
        options: options
            .into_iter()
            .map(|option| VendorUiOption {
                id: option.option_id,
                label: option.name,
            })
            .collect(),
    }
}

fn show(host: &mut ChatHostState, request: VendorUiPermissionRequest) {
    let mut vendor = host.session.vendor_ui_state().clone();
    vendor.pending_permission = Some(request);
    host.session.set_vendor_ui_state(vendor);
}

pub(super) fn clear(host: &mut ChatHostState) {
    let mut vendor = host.session.vendor_ui_state().clone();
    vendor.pending_permission = None;
    host.session.set_vendor_ui_state(vendor);
}

pub(super) fn validate(
    host: &ChatHostState,
    request_id: u64,
    decision: &AcpPermissionDecision,
) -> Result<(), ChatHostError> {
    let request = host
        .session
        .vendor_ui_state()
        .pending_permission
        .as_ref()
        .filter(|request| request.request_id == request_id)
        .ok_or_else(|| ChatHostError::Provider("Permission request is no longer pending".into()))?;
    if let AcpPermissionDecision::Selected { option_id } = decision
        && !request.options.iter().any(|option| option.id == *option_id)
    {
        return Err(ChatHostError::Provider("Unknown permission option".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
