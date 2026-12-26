use super::*;

#[test]
fn mock_executor_emits_response_without_provider_command() {
    let (sender, receiver) = channel();

    ManualProviderExecutor::execute(test_job(7, "こんにちは"), sender);

    let events = receiver.try_iter().collect::<Vec<_>>();

    assert!(matches!(
        events.first(),
        Some(ManualProviderEvent::Chunk { .. })
    ));
    assert!(has_output_kind(&events, "file"));
    assert!(has_output_kind(&events, "diff"));
    assert!(has_output_kind(&events, "tool"));
    assert!(has_output_kind(&events, "permission"));
    assert!(matches!(
        events.last(),
        Some(ManualProviderEvent::Finished { .. })
    ));
}

#[test]
fn mock_executor_emits_editing_outputs_before_finish() {
    let (sender, receiver) = channel();

    ManualProviderExecutor::execute(test_job(9, "編集して"), sender);
    let events = receiver.try_iter().collect::<Vec<_>>();

    assert!(has_output_kind(&events, "file"));
    assert!(has_output_kind(&events, "diff"));
    assert!(has_output_kind(&events, "tool"));
    assert!(has_output_kind(&events, "permission"));
    assert!(matches!(
        events.last(),
        Some(ManualProviderEvent::Finished { .. })
    ));
}
