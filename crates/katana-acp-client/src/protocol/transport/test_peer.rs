use super::AcpStdioTransportConfig;
use std::{
    cell::Cell,
    fs,
    path::{Path, PathBuf},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Progress {
    path: PathBuf,
    stage: Cell<&'static str>,
    mode: Cell<&'static str>,
    start: Cell<Instant>,
}

impl Drop for Progress {
    fn drop(&mut self) {
        /* WHY: 巻き戻しでは observe の通常のエラー処理と削除まで到達しない。 */
        if std::thread::panicking() {
            let evidence = describe(self);
            let cleanup = fs::remove_file(&self.path);
            eprintln!("{evidence} cleanup={cleanup:?}");
        }
    }
}

tokio::task_local! {
    static PROGRESS: Progress;
}

pub(super) fn waiting(stage: &'static str) {
    PROGRESS.with(|state| state.stage.set(stage));
}

fn python(assigned: Option<std::ffi::OsString>) -> PathBuf {
    match assigned {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from("/usr/bin/python3"),
    }
}

pub(super) fn config(
    cwd: PathBuf,
    mode: &'static str,
    script: &str,
    args: &[&str],
) -> TestResult<AcpStdioTransportConfig> {
    PROGRESS.with(|state| {
        state.mode.set(mode);
        state.stage.set("initialize");
        state.start.set(Instant::now());
        let progress = state.path.to_str().ok_or("non-UTF8 progress path")?;
        let program = format!("{}\n{script}", include_str!("peer_progress.py"));
        let argv = ["-I", "-S", "-c", &program]
            .into_iter()
            .chain(args.iter().copied())
            .chain([mode, progress]);
        let assigned =
            std::env::var_os("KCU_ACP_TEST_PYTHON").filter(|_| cfg!(target_os = "macos"));
        Ok(AcpStdioTransportConfig::new(python(assigned), cwd).args(argv))
    })
}

fn markers(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(text) if text.is_empty() => String::from("no-start-marker"),
        Ok(text) => text.lines().collect::<Vec<_>>().join(","),
        Err(_) => String::from("progress-unavailable"),
    }
}

fn describe(state: &Progress) -> String {
    let peer = markers(&state.path);
    format!(
        "ACP mode={} wait={} elapsed_ms={} peer_ms={peer}",
        state.mode.get(),
        state.stage.get(),
        state.start.get().elapsed().as_millis()
    )
}

pub(super) async fn observe(future: impl Future<Output = TestResult>) -> TestResult {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let thread = std::thread::current().id();
    let path =
        std::env::temp_dir().join(format!("kcu-acp-{}-{thread:?}-{stamp}", std::process::id()));
    fs::File::create_new(&path)?;
    let progress = Progress {
        path: path.clone(),
        mode: Cell::new("setup"),
        stage: Cell::new("config"),
        start: Cell::new(Instant::now()),
    };
    let result = PROGRESS
        .scope(progress, async {
            future
                .await
                .inspect_err(|_| eprintln!("{}", PROGRESS.with(describe)))
        })
        .await;
    fs::remove_file(path)?;
    result
}

#[test]
fn direct_and_guarded_commands_are_distinct() {
    assert_eq!(python(None), Path::new("/usr/bin/python3"));
    assert_eq!(
        python(Some("/tools/python".into())),
        Path::new("/tools/python")
    );
}

async fn launch_probe(path: &Path) -> TestResult {
    use super::{AcpStdioTransport, AcpTransportEvent};
    use std::time::Duration;
    const PROBE_DEADLINE: Duration = Duration::from_secs(5);
    let script =
        "import json\nreceived(json.loads(sys.stdin.readline()))\nreceived({'method':'private'})";
    let peer = config(std::env::current_dir()?, "probe", script, &[])?;
    assert!(PROGRESS.with(describe).contains("no-start-marker"));
    /* WHY: 開発ツールを探索できない場合も検査元の実体が直接起動される。 */
    let invalid = path.to_str().ok_or("non-UTF8 probe path")?;
    let isolated = std::env::var_os("KCU_ACP_TEST_PYTHON")
        .filter(|_| cfg!(target_os = "macos"))
        .map(|assigned| {
            assert_eq!(peer.command, PathBuf::from(assigned));
            ("DEVELOPER_DIR", invalid)
        });
    let mut transport = AcpStdioTransport::spawn(peer.envs(isolated))?;
    waiting("reply");
    let event = tokio::time::timeout(PROBE_DEADLINE, transport.recv()).await?;
    assert!(matches!(
        event,
        Some(AcpTransportEvent::TransportError { .. })
    ));
    Ok(())
}

fn failed_probe(path: &mut PathBuf, unwind: bool) -> TestResult {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(observe(async {
        *path = PROGRESS.with(|state| state.path.clone());
        launch_probe(path).await?;
        let evidence = PROGRESS.with(describe);
        for expected in ["wait=reply", "start@", "initialize@", "other@", "exit@"] {
            assert!(evidence.contains(expected));
        }
        assert!(!evidence.contains("private"));
        if unwind {
            /* WHY: 応答前の終了でアサーションが失敗したときと同じ巻き戻しを起こす。 */
            std::panic::resume_unwind(Box::new("unexpected peer exit"));
        }
        Err("no reply".into())
    }))
}

#[test]
fn progress_distinguishes_launch_from_reply_without_logging_content() -> TestResult {
    let mut path = PathBuf::new();
    let result = failed_probe(&mut path, false);
    let error = result.err().ok_or("lost peer failure")?;
    assert_eq!(error.to_string(), "no reply");
    assert!(!path.exists());
    assert_eq!(markers(&path), "progress-unavailable");
    Ok(())
}

#[test]
fn unwind_after_peer_exit_preserves_failure_and_removes_markers() -> TestResult {
    let mut path = PathBuf::new();
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        failed_probe(&mut path, true)
    }));
    let payload = failure.err().ok_or("lost peer assertion")?;
    assert_eq!(
        payload.downcast_ref::<&str>(),
        Some(&"unexpected peer exit")
    );
    assert!(!path.exists());
    Ok(())
}
