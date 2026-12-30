use super::super::{
    Client, agent, oneshot,
    tests::{TestResult, config, execute, waiting},
};
use super::{ActiveSession, Agent, Command, ConnectionTo, dispatch, initialize, mpsc};

async fn closed_session() -> TestResult<ActiveSession<Agent>> {
    let (peer, cwd) = agent(config("disconnect")?);
    let session = Client
        .v2()
        .connect_with(peer, async move |cx: ConnectionTo<Agent>| {
            initialize(&cx).await?;
            waiting("session/new");
            let session = cx
                .build_session(cwd)
                .start_session()
                .block_task()
                .await?
                .session;
            waiting("session/close");
            session.close().block_task().await?;
            waiting("disconnect");
            Ok(session)
        })
        .await?;
    Ok(session)
}

#[test]
fn disconnected_session_rejects_prompt_without_acknowledging_insertion() -> TestResult {
    execute(async {
        let session = closed_session().await?;
        waiting("late prompt rejection");
        let (tx, commands) = mpsc::channel(1);
        let (receipt, reply) = oneshot::channel();
        tx.send(Command::Prompt {
            text: "late".into(),
            receipt,
        })
        .await?;
        drop(tx);
        assert!(dispatch(&session, commands).await.is_err());
        assert!(reply.await.is_err());
        Ok(())
    })
}
