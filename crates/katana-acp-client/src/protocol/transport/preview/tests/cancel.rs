use super::{
    Command, Event, StdioTransport, TestResult, config, execute, mpsc, next, open, submit, update,
    waiting,
};

#[test]
fn peer_withdraws_only_the_pending_permission() -> TestResult {
    execute(async {
        let (tx, commands) = mpsc::channel(2);
        let (events, mut rx) = mpsc::channel(8);
        let peer = tokio::task::spawn_local(
            StdioTransport::new(config("withdraw")?)?.run(commands, events),
        );
        open("withdraw", &mut rx).await?;
        let receipt = submit(&tx, &mut rx).await?;
        waiting("prompt receipt");
        assert_eq!(receipt.await??, "m1");
        update(&mut rx, "user_message_chunk").await?;
        waiting("permission");
        let Event::Permission { mut decision, .. } = next(&mut rx).await? else {
            return Err("missing permission request".into());
        };
        tx.send(Command::Cancel).await?;
        waiting("withdrawal");
        decision.closed().await;
        assert!(decision.is_closed());
        assert_eq!(
            update(&mut rx, "state_update").await?["stopReason"],
            "cancelled"
        );
        waiting("peer exit");
        tx.send(Command::Close).await?;
        peer.await??;
        Ok(())
    })
}
