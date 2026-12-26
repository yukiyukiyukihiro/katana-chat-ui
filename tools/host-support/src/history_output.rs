use katana_chat_ui::{ChatOutput, ChatOutputKind, OutputStatus};

pub(super) fn append_for_message(context: &mut String, message_id: u64, outputs: &[ChatOutput]) {
    for output in outputs {
        if output.source_message_id != message_id {
            continue;
        }
        context.push_str("\n<message-output id=\"");
        context.push_str(&output.id.to_string());
        context.push_str("\" kind=\"");
        context.push_str(kind_name(&output.kind));
        context.push_str("\" status=\"");
        append_status_name(context, &output.status);
        context.push_str("\">");
        append_kind(context, &output.kind);
        append_status_detail(context, &output.status);
        context.push_str("</message-output>");
    }
}

fn kind_name(kind: &ChatOutputKind) -> &'static str {
    match kind {
        ChatOutputKind::Text(_) => "text",
        ChatOutputKind::Code(_) => "code",
        ChatOutputKind::FileCandidate(_) => "file-candidate",
        ChatOutputKind::DiffCandidate(_) => "diff-candidate",
        ChatOutputKind::ToolResult(_) => "tool-result",
        ChatOutputKind::PermissionRequest(_) => "permission-request",
    }
}

fn append_status_name(context: &mut String, status: &OutputStatus) {
    context.push_str(match status {
        OutputStatus::Ready => "ready",
        OutputStatus::PendingHost => "pending-host",
        OutputStatus::Applied => "applied",
        OutputStatus::Reverted => "reverted",
        OutputStatus::Rejected => "rejected",
        OutputStatus::Failed(_) => "failed",
    });
}

fn append_status_detail(context: &mut String, status: &OutputStatus) {
    if let OutputStatus::Failed(reason) = status {
        element(context, "failure-reason", reason);
    }
}

fn append_kind(context: &mut String, kind: &ChatOutputKind) {
    match kind {
        ChatOutputKind::Text(value) => element(context, "text", &value.text),
        ChatOutputKind::Code(value) => {
            if let Some(language) = &value.language {
                element(context, "language", language);
            }
            element(context, "code", &value.code);
        }
        ChatOutputKind::FileCandidate(value) => {
            element(context, "path", &value.path);
            element(context, "mime-type", &value.mime_type);
            element(context, "saved-content", &value.content);
        }
        ChatOutputKind::DiffCandidate(value) => {
            element(context, "target-path", &value.target_path);
            element(context, "original-content", &value.original_content);
            element(context, "updated-content", &value.updated_content);
            element(context, "unified-diff", &value.unified_diff);
            element(context, "summary", &value.summary);
        }
        ChatOutputKind::ToolResult(value) => {
            element(context, "tool-name", &value.tool_name);
            element(context, "summary", &value.summary);
        }
        ChatOutputKind::PermissionRequest(value) => {
            element(context, "action-label", &value.action_label);
            element(context, "reason", &value.reason);
        }
    }
}

fn element(context: &mut String, name: &str, value: &str) {
    context.push('<');
    context.push_str(name);
    context.push('>');
    append_data(context, value);
    context.push_str("</");
    context.push_str(name);
    context.push('>');
}

fn append_data(context: &mut String, value: &str) {
    for character in value.chars() {
        match character {
            '&' => context.push_str("&amp;"),
            '<' => context.push_str("&lt;"),
            '>' => context.push_str("&gt;"),
            _ => context.push(character),
        }
    }
}

#[cfg(test)]
mod tests;
