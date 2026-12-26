use super::recorder_snapshot::Recorder;
use crate::{
    BufRead, BufReader, OsString, PathBuf, REAL_NPX, Stdio, TRACE_DIR, Write, env, thread,
};

pub(crate) struct StdioBridge;
impl StdioBridge {
    pub(crate) fn launch(
        args: &[OsString],
        adapter: &'static str,
        trace_dir: Option<PathBuf>,
    ) -> Result<(std::process::Child, Option<Recorder>), String> {
        let mut child = kcu_host_support::system::ProcessService::command(real_npx()?)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| format!("failed to launch ACP adapter: {error}"))?;
        let recorder = match trace_dir
            .map(|dir| Recorder::create(dir, adapter, child.id()))
            .transpose()
        {
            Ok(recorder) => recorder,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        Ok((child, recorder))
    }

    pub(crate) fn forward(
        mut child: std::process::Child,
        recorder: Option<Recorder>,
    ) -> Result<(), String> {
        let input = child
            .stdin
            .take()
            .ok_or("ACP adapter stdin is unavailable")?;
        let output = child
            .stdout
            .take()
            .ok_or("ACP adapter stdout is unavailable")?;
        let input_recorder = recorder.clone();
        let (_input_thread, input_result) = spawn_input(input, input_recorder);
        let output_recorder = recorder.clone();
        let output_thread = thread::spawn(move || copy_stdout(output, output_recorder));
        let status = child
            .wait()
            .map_err(|error| format!("ACP adapter wait failed: {error}"))?;
        output_thread
            .join()
            .map_err(|_| "ACP adapter stdout forwarding panicked".to_string())??;
        check_input(input_result)?;
        if let Some(recorder) = recorder {
            recorder.finish()?;
        }
        status
            .success()
            .then_some(())
            .ok_or_else(|| format!("ACP adapter exited with {status}"))
    }

    pub(crate) fn trace_dir() -> Result<Option<PathBuf>, String> {
        let Some(path) = env::var_os(TRACE_DIR) else {
            return Ok(None);
        };
        let path = PathBuf::from(path);
        if path.is_absolute() && path.is_dir() {
            Ok(Some(path))
        } else {
            Err(format!(
                "{TRACE_DIR} must be an existing absolute directory"
            ))
        }
    }

    pub(crate) fn adapter_name(args: &[OsString]) -> &'static str {
        if args
            .iter()
            .any(|arg| arg == "@agentclientprotocol/codex-acp@2.2.2")
        {
            "codex-acp"
        } else if args
            .iter()
            .any(|arg| arg == "@agentclientprotocol/claude-agent-acp@0.96.0")
        {
            "claude-agent-acp"
        } else {
            "unknown-acp"
        }
    }
}

fn spawn_input(
    output: std::process::ChildStdin,
    recorder: Option<Recorder>,
) -> (
    thread::JoinHandle<()>,
    std::sync::mpsc::Receiver<Result<(), String>>,
) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let thread = thread::spawn(move || {
        let _ = sender.send(copy_stdin(std::io::stdin(), output, recorder));
    });
    (thread, receiver)
}

fn copy_stdin(
    input: std::io::Stdin,
    mut output: std::process::ChildStdin,
    recorder: Option<Recorder>,
) -> Result<(), String> {
    let mut reader = BufReader::new(input.lock());
    let mut line = Vec::new();
    loop {
        let count = reader
            .read_until(b'\n', &mut line)
            .map_err(|error| format!("ACP client stdin read failed: {error}"))?;
        if count == 0 {
            return Ok(());
        }
        if let Some(recorder) = &recorder {
            recorder.record(&line, "client_to_agent");
        }
        output
            .write_all(&line)
            .and_then(|_| output.flush())
            .map_err(|error| format!("ACP adapter stdin write failed: {error}"))?;
        line.clear();
    }
}

fn copy_stdout(input: std::process::ChildStdout, recorder: Option<Recorder>) -> Result<(), String> {
    let mut reader = BufReader::new(input);
    let mut output = std::io::stdout().lock();
    let mut line = Vec::new();
    loop {
        let count = reader
            .read_until(b'\n', &mut line)
            .map_err(|error| format!("ACP adapter stdout read failed: {error}"))?;
        if count == 0 {
            return output
                .flush()
                .map_err(|error| format!("ACP adapter stdout forwarding failed: {error}"));
        }
        if let Some(recorder) = &recorder {
            recorder.record(&line, "agent_to_client");
        }
        output
            .write_all(&line)
            .map_err(|error| format!("ACP adapter stdout forwarding failed: {error}"))?;
        line.clear();
    }
}

fn real_npx() -> Result<PathBuf, String> {
    let path =
        PathBuf::from(env::var_os(REAL_NPX).ok_or_else(|| format!("{REAL_NPX} is required"))?);
    path.is_absolute()
        .then_some(path)
        .ok_or_else(|| format!("{REAL_NPX} must be absolute"))
}

fn check_input(input_result: std::sync::mpsc::Receiver<Result<(), String>>) -> Result<(), String> {
    match input_result.try_recv() {
        Ok(result) => result?,
        /* WHY: 子の終了時点でクライアントの標準入力は開いたままの場合がある。 */
        Err(std::sync::mpsc::TryRecvError::Empty) => (),
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            return Err("ACP stdin forwarding stopped without a result".into());
        }
    }
    Ok(())
}
