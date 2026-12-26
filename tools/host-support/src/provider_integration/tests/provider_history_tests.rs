use super::*;

#[test]
fn historical_markdown_outputs_follow_the_confirmed_message_cursor()
-> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    let (_runtime, mut bridge, mut host) = bridge_and_host(root.path())?;
    add_generated_output(&mut host)?;
    bridge.set_history_context(&host);
    let context = bridge
        .pending_history_text_for_test()
        .ok_or("missing context")?;
    assert!(context.contains("generated &lt;/message&gt;&amp;"));
    assert_eq!(context.matches("\n</message>").count(), 1);
    bridge.complete_history_context_for_test(&host);
    bridge.set_history_context(&host);
    assert!(bridge.pending_history_text_for_test().is_none());

    add_edited_output(&mut host)?;
    bridge.set_history_context(&host);
    let staged = bridge
        .pending_history_text_for_test()
        .ok_or("missing edit context")?;
    assert!(staged.contains("updated &lt;/conversation-history&gt;&amp;"));
    assert!(!staged.contains("generated &lt;/message&gt;&amp;"));
    bridge.streaming = true;
    bridge.staged_history_boundary = Some(host.session().snapshot().messages.len());
    bridge.apply_projection(&mut host, AcpProviderProjection::Failed("retry".into()))?;
    bridge.set_history_context(&host);
    assert_eq!(
        bridge.pending_history_text_for_test().as_deref(),
        Some(staged.as_str())
    );
    Ok(())
}
