use katana_chat_ui::{
    ChatOutput, ChatOutputKind, CodeOutput, DiffCandidateOutput, FileCandidateOutput, OutputStatus,
    PermissionRequestOutput, TextOutput, ToolResultOutput,
};

use super::append_for_message;

fn output(id: u64, source: u64, kind: ChatOutputKind, status: OutputStatus) -> ChatOutput {
    let mut output = ChatOutput::new(id, source, kind);
    output.status = status;
    output
}

fn text_and_code_outputs() -> Vec<ChatOutput> {
    vec![
        output(
            1,
            7,
            ChatOutputKind::Text(TextOutput::new("text <&>")),
            OutputStatus::Ready,
        ),
        output(
            2,
            7,
            ChatOutputKind::Code(CodeOutput::new(Some("rust".into()), "fn main() {}")),
            OutputStatus::PendingHost,
        ),
    ]
}

fn candidate_outputs() -> Vec<ChatOutput> {
    vec![
        output(
            3,
            7,
            ChatOutputKind::FileCandidate(FileCandidateOutput::new(
                "tmp/new.md",
                "text/markdown",
                "saved <content>",
            )),
            OutputStatus::Applied,
        ),
        output(
            4,
            7,
            ChatOutputKind::DiffCandidate(DiffCandidateOutput::new(
                "tmp/edit.md",
                "before",
                "after & changed",
                "@@ -1 +1 @@",
                "summary",
            )),
            OutputStatus::Reverted,
        ),
    ]
}

fn metadata_outputs() -> Vec<ChatOutput> {
    vec![
        output(
            5,
            7,
            ChatOutputKind::ToolResult(ToolResultOutput::new("search", "tool summary")),
            OutputStatus::Rejected,
        ),
        output(
            6,
            7,
            ChatOutputKind::PermissionRequest(PermissionRequestOutput::new(
                "write",
                "reason </message>",
            )),
            OutputStatus::Failed("failure & reason".into()),
        ),
    ]
}

fn all_kinds() -> Vec<ChatOutput> {
    let mut outputs = text_and_code_outputs();
    outputs.extend(candidate_outputs());
    outputs.extend(metadata_outputs());
    outputs
}

#[test]
fn filters_by_source_and_preserves_output_order() -> Result<(), String> {
    let mut outputs = all_kinds();
    outputs.insert(
        1,
        output(
            99,
            8,
            ChatOutputKind::Text(TextOutput::new("orphan")),
            OutputStatus::Ready,
        ),
    );
    let mut context = String::new();
    append_for_message(&mut context, 7, &outputs);
    assert!(!context.contains("orphan"));
    let first = context.find("id=\"1\"").ok_or("first output is missing")?;
    let last = context.find("id=\"6\"").ok_or("last output is missing")?;
    if first >= last {
        return Err("output order changed".into());
    }
    assert_eq!(context.matches("<message-output ").count(), 6);
    Ok(())
}

#[test]
fn unmatched_outputs_leave_context_unchanged() {
    let outputs = vec![output(
        8,
        9,
        ChatOutputKind::Code(CodeOutput::new(None, "orphan code")),
        OutputStatus::Ready,
    )];
    let mut context = String::from("prefix");
    append_for_message(&mut context, 7, &outputs);
    assert_eq!(context, "prefix");
}

#[test]
fn serializes_all_kinds_statuses_and_escaped_saved_data() {
    let mut context = String::new();
    append_for_message(&mut context, 7, &all_kinds());
    for status in [
        "ready",
        "pending-host",
        "applied",
        "reverted",
        "rejected",
        "failed",
    ] {
        assert!(context.contains(&format!("status=\"{status}\"")));
    }
    for kind in [
        "text",
        "code",
        "file-candidate",
        "diff-candidate",
        "tool-result",
        "permission-request",
    ] {
        assert!(context.contains(&format!("kind=\"{kind}\"")));
    }
    assert!(context.contains("<saved-content>saved &lt;content&gt;</saved-content>"));
    assert!(context.contains("<updated-content>after &amp; changed</updated-content>"));
    assert!(context.contains("<failure-reason>failure &amp; reason</failure-reason>"));
    assert!(!context.contains("reason </message>"));
}
