use super::super::test_peer;
use super::{
    AcpError, AcpPermissionDecision, AcpStdioTransportConfig, Command, Event, StdioTransport, mpsc,
    oneshot,
};
use serde_json::Value;
use std::time::Duration;
pub(super) use test_peer::waiting;

mod cancel;

const PEER_DEADLINE: Duration = Duration::from_secs(5);

pub(super) type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

async fn next(rx: &mut mpsc::Receiver<Event>) -> TestResult<Event> {
    rx.recv().await.ok_or_else(|| "peer closed early".into())
}

async fn update(rx: &mut mpsc::Receiver<Event>, kind: &'static str) -> TestResult<Value> {
    waiting(kind);
    let Event::Update { session_id, update } = next(rx).await? else {
        return Err("expected session update".into());
    };
    assert_eq!(session_id, "s");
    assert_eq!(update["sessionUpdate"], kind);
    Ok(update)
}

async fn send(
    tx: &mpsc::Sender<Command>,
    text: &str,
) -> TestResult<oneshot::Receiver<Result<String, AcpError>>> {
    let (receipt, reply) = oneshot::channel();
    tx.send(Command::Prompt {
        text: text.into(),
        receipt,
    })
    .await?;
    Ok(reply)
}

async fn open(mode: &str, rx: &mut mpsc::Receiver<Event>) -> TestResult {
    if mode == "accept" {
        assert_eq!(update(rx, "state_update").await?["state"], "idle");
    }
    waiting("session/opened");
    let Event::Opened { session_id, setup } = next(rx).await? else {
        return Err("missing session".into());
    };
    assert_eq!(session_id, "s");
    assert_eq!(setup["sessionId"], "s");
    Ok(())
}

async fn permission(mode: &str, rx: &mut mpsc::Receiver<Event>) -> TestResult {
    waiting("permission");
    let Event::Permission { request, decision } = next(rx).await? else {
        return Err("expected permission".into());
    };
    assert_eq!(request["title"], "Continue?");
    assert_eq!(request["sessionId"], "s");
    let answer = match mode {
        "accept" => AcpPermissionDecision::Selected {
            option_id: "once".into(),
        },
        "invalid" => AcpPermissionDecision::Selected {
            option_id: "unknown".into(),
        },
        "drop" => return Ok(()),
        _ => AcpPermissionDecision::Cancelled,
    };
    assert!(decision.send(answer).is_ok());
    Ok(())
}

async fn completed(mode: &str, rx: &mut mpsc::Receiver<Event>) -> TestResult {
    let echo = update(rx, "user_message_chunk").await?;
    assert_eq!(echo["content"]["text"], "日本語");
    assert_eq!(echo["messageId"], "m1");
    permission(mode, rx).await?;
    let chunk = update(rx, "agent_message_chunk").await?;
    assert_eq!(chunk["content"]["text"], "応答");
    let idle = update(rx, "state_update").await?;
    assert_eq!(idle["state"], "idle");
    assert_eq!(idle["stopReason"], "end_turn");
    Ok(())
}

async fn submit(
    tx: &mpsc::Sender<Command>,
    rx: &mut mpsc::Receiver<Event>,
) -> TestResult<oneshot::Receiver<Result<String, AcpError>>> {
    waiting("rejected receipt");
    assert!(matches!(
        send(tx, "reject").await?.await?,
        Err(AcpError::Protocol(_))
    ));
    let receipt = send(tx, "日本語").await?;
    assert_eq!(update(rx, "state_update").await?["state"], "running");
    Ok(receipt)
}

async fn cancel(
    tx: &mpsc::Sender<Command>,
    rx: &mut mpsc::Receiver<Event>,
    receipt: oneshot::Receiver<Result<String, AcpError>>,
) -> TestResult {
    tx.send(Command::Cancel).await?;
    waiting("cancellation receipt");
    assert_eq!(receipt.await??, "cancelled-message");
    assert_eq!(update(rx, "state_update").await?["stopReason"], "cancelled");
    Ok(())
}

async fn interact(
    mode: &str,
    tx: mpsc::Sender<Command>,
    mut rx: mpsc::Receiver<Event>,
) -> TestResult {
    open(mode, &mut rx).await?;
    let receipt = submit(&tx, &mut rx).await?;
    if mode == "hold" {
        cancel(&tx, &mut rx, receipt).await?;
    } else {
        waiting("prompt receipt");
        assert_eq!(receipt.await??, "m1");
        completed(mode, &mut rx).await?;
    }
    waiting("peer exit");
    tx.send(Command::Close).await?;
    Ok(())
}

pub(super) fn config(mode: &'static str) -> TestResult<AcpStdioTransportConfig> {
    test_peer::config(std::env::current_dir()?, mode, include_str!("peer.py"), &[])
}

pub(super) fn execute(future: impl std::future::Future<Output = TestResult>) -> TestResult {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let local = tokio::task::LocalSet::new();
    local.block_on(
        &runtime,
        test_peer::observe(async { tokio::time::timeout(PEER_DEADLINE, future).await? }),
    )
}

#[test]
fn receipt_is_distinct_from_idle_and_cancel_does_not_wait_for_receipt() -> TestResult {
    for mode in ["accept", "invalid", "decline", "drop", "hold"] {
        execute(async {
            let (tx, commands) = mpsc::channel(2);
            let (events, rx) = mpsc::channel(8);
            let peer =
                tokio::task::spawn_local(StdioTransport::new(config(mode)?)?.run(commands, events));
            interact(mode, tx, rx).await?;
            peer.await??;
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn incompatible_or_rejected_sessions_never_open() -> TestResult {
    for mode in ["v1", "unknown", "new-error"] {
        execute(async {
            let (_tx, commands) = mpsc::channel(1);
            let (events, mut rx) = mpsc::channel(1);
            let result = StdioTransport::new(config(mode)?)?
                .run(commands, events)
                .await;
            assert!(matches!(result, Err(AcpError::Transport(_))));
            assert!(rx.recv().await.is_none());
            Ok(())
        })?;
    }
    Ok(())
}

#[test]
fn closing_command_stream_propagates_peer_close_failure() -> TestResult {
    execute(async {
        let (tx, commands) = mpsc::channel(1);
        let (events, mut rx) = mpsc::channel(1);
        drop(tx);
        let result = StdioTransport::new(config("close-error")?)?
            .run(commands, events)
            .await;
        assert!(matches!(result, Err(AcpError::Transport(_))));
        open("close-error", &mut rx).await
    })
}
