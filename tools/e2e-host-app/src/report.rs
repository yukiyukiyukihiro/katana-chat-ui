use katana_chat_ui::{ChatRenderModel, ChatUiSurface, HostActionKind, OutputRenderModel};

pub(super) struct HostReport {
    lines: Vec<String>,
}

impl HostReport {
    pub(super) fn from_render_model(
        ready_model: &ChatRenderModel,
        model: &ChatRenderModel,
        path_drop_uri: String,
        surface: &ChatUiSurface,
        outputs: &[OutputRenderModel],
        handoff_json: &str,
    ) -> Self {
        let mut lines = Vec::new();
        Self::push_standard_lines(&mut lines, ready_model, model, path_drop_uri);
        Self::push_handoff_lines(&mut lines, outputs, handoff_json);
        Self::push_vendor_lines(&mut lines, surface);
        Self { lines }
    }

    fn push_standard_lines(
        lines: &mut Vec<String>,
        ready_model: &ChatRenderModel,
        model: &ChatRenderModel,
        path_drop_uri: String,
    ) {
        let block_count = model.messages.first().map_or(0, |it| it.blocks.len());
        let attachment_count = model.messages.first().map_or(0, |it| it.attachments.len());
        lines.extend([
            "render:panel".to_string(),
            "standard-ui:surface:composer".to_string(),
            "standard-ui:widget:floem".to_string(),
            format!("input:text:{block_count}"),
            format!("attachment:count:{attachment_count}"),
            format!("attachment:path_drop:{path_drop_uri}"),
            format!("path-drop:{path_drop_uri}"),
            format!(
                "send-before-submit:enabled:{}",
                ready_model.input.can_submit
            ),
            format!("send:enabled:{}", model.input.can_submit),
            format!("stop:visible:{}", model.input.can_cancel),
            format!("usage:{}", model.context_usage.percentage),
        ]);
    }

    fn push_handoff_lines(
        lines: &mut Vec<String>,
        outputs: &[OutputRenderModel],
        handoff_json: &str,
    ) {
        let output_actions = Self::output_action_count(outputs, HostActionKind::CreateFile)
            + Self::output_action_count(outputs, HostActionKind::ApplyDiff);
        lines.extend([
            format!("handoff-json:outputs:{}", outputs.len()),
            format!("handoff-json:actions:{output_actions}"),
            format!("handoff-json:bytes:{}", handoff_json.len()),
        ]);
    }

    fn push_vendor_lines(lines: &mut Vec<String>, surface: &ChatUiSurface) {
        Self::push_vendor_identity_lines(lines, surface);
        Self::push_vendor_affordance_lines(lines, surface);
        Self::push_vendor_usage_lines(lines, surface);
    }

    fn push_vendor_identity_lines(lines: &mut Vec<String>, surface: &ChatUiSurface) {
        lines.extend([
            format!("svg-standard:send:{}", surface.composer.send_icon.svg),
            format!("vendor:active:{}", surface.vendor_ui.active_vendor_id),
            format!("vendor-control:endpoint:{}", endpoint_value(surface)),
        ]);
    }

    fn push_vendor_affordance_lines(lines: &mut Vec<String>, surface: &ChatUiSurface) {
        lines.extend([
            format!(
                "vendor-affordance:model:{}",
                surface.vendor_ui.model_selector_visible
            ),
            format!(
                "vendor-affordance:mode:{}",
                surface.vendor_ui.mode_selector_visible
            ),
            format!(
                "vendor-affordance:thinking:{}",
                surface.vendor_ui.thinking_selector_visible
            ),
            format!(
                "vendor-affordance:permission:{}",
                surface.vendor_ui.permission_mode_selector_visible
            ),
            format!(
                "vendor-affordance:tool-approval:{}",
                surface.vendor_ui.tool_approval_visible
            ),
            format!(
                "vendor-affordance:web-search:{}",
                surface.vendor_ui.web_search_visible
            ),
        ]);
    }

    fn push_vendor_usage_lines(lines: &mut Vec<String>, surface: &ChatUiSurface) {
        lines.extend([
            format!(
                "vendor-control:usage:{}",
                surface.vendor_controls.usage_visible
            ),
            format!(
                "vendor-control:account-usage:{}",
                surface.vendor_controls.account_usage_visible
            ),
        ]);
    }

    fn output_action_count(outputs: &[OutputRenderModel], expected: HostActionKind) -> usize {
        outputs
            .iter()
            .flat_map(|it| it.actions.iter())
            .filter(|it| it.kind == expected)
            .count()
    }

    pub(super) fn print(&self) {
        for line in &self.lines {
            println!("{line}");
        }
    }
}

fn endpoint_value(surface: &ChatUiSurface) -> String {
    surface
        .vendor_controls
        .endpoint
        .as_ref()
        .and_then(|it| it.selected_value.clone())
        .unwrap_or_default()
}
