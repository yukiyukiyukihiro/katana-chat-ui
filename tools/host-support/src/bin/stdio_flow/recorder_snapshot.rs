use crate::{
    Arc, Map, Mutex, NamedTempFile, OpenOptions, Path, PathBuf, SystemTime, UNIX_EPOCH, Value,
    Write,
};

#[derive(Clone)]

pub(crate) struct Recorder {
    adapter: &'static str,
    child_pid: u32,
    trace: Arc<Mutex<TraceState>>,
    failure: Arc<Mutex<Option<String>>>,
    failure_marker: PathBuf,
}

struct TraceState {
    path: PathBuf,
    committed: Vec<u8>,
}

impl Recorder {
    pub(super) fn create(
        dir: PathBuf,
        adapter: &'static str,
        child_pid: u32,
    ) -> Result<Self, String> {
        let path = dir.join(format!("{adapter}-{child_pid}.jsonl"));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| format!("failed to create ACP trace: {error}"))?;
        drop(file);
        Ok(Self {
            adapter,
            child_pid,
            trace: Arc::new(Mutex::new(TraceState {
                path,
                committed: Vec::new(),
            })),
            failure: Arc::new(Mutex::new(None)),
            failure_marker: dir.join(format!("{adapter}-{child_pid}.failed")),
        })
    }

    pub(super) fn record(&self, line: &[u8], direction: &str) {
        let Ok(value) = serde_json::from_slice::<Value>(line) else {
            self.fail("failed to parse outbound ACP JSON-RPC".to_string());
            return;
        };
        let method = value.get("method").and_then(Value::as_str);
        if method.is_none() && !is_response(&value) {
            self.fail("ACP JSON-RPC had no method or response".to_string());
            return;
        }
        let mut event = Map::new();
        event.insert("adapter".into(), Value::from(self.adapter));
        event.insert("child_pid".into(), Value::from(self.child_pid));
        event.insert("at_unix_ms".into(), Value::from(now_unix_ms()));
        event.insert("direction".into(), Value::from(direction));
        event.insert("method".into(), Value::from(method.unwrap_or("response")));
        if let Some(id) = value.get("id") {
            event.insert("id".into(), id.clone());
        }
        if let Some(error) = value.get("error") {
            event.insert("error".into(), error.clone());
        }
        self.write(Value::Object(event));
    }

    fn write(&self, event: Value) {
        let result = self.write_line(&event);
        if let Err(error) = result {
            self.fail(error);
        }
    }

    fn write_line(&self, event: &Value) -> Result<(), String> {
        let mut trace = self
            .trace
            .lock()
            .map_err(|_| "ACP trace lock poisoned".to_string())?;
        let mut encoded = serde_json::to_vec(event)
            .map_err(|error| format!("failed to encode ACP trace: {error}"))?;
        encoded.push(b'\n');
        /* WHY: 会話破棄によるプロセス終了が書込みに割り込んでも、公開済み記録を保持する。 */
        let staged = stage_snapshot(&trace.path, &trace.committed, &encoded)?;
        staged
            .persist(&trace.path)
            .map_err(|error| format!("failed to publish ACP trace: {}", error.error))?;
        trace.committed.extend_from_slice(&encoded);
        Ok(())
    }

    fn fail(&self, error: String) {
        if let Ok(mut failure) = self.failure.lock()
            && failure.is_none()
        {
            *failure = Some(error);
            let _ = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&self.failure_marker)
                .and_then(|mut file| file.write_all(b"ACP trace failure\n"));
        }
    }

    pub(super) fn finish(&self) -> Result<(), String> {
        self.failure
            .lock()
            .map_err(|_| "ACP trace state lock poisoned".to_string())?
            .clone()
            .map_or(Ok(()), Err)
    }
}

pub(super) fn stage_snapshot(
    path: &Path,
    committed: &[u8],
    next_record: &[u8],
) -> Result<NamedTempFile, String> {
    let parent = path
        .parent()
        .ok_or_else(|| "ACP trace has no parent directory".to_string())?;
    let mut staged = NamedTempFile::new_in(parent)
        .map_err(|error| format!("failed to stage ACP trace: {error}"))?;
    staged
        .write_all(committed)
        .and_then(|_| staged.write_all(next_record))
        .and_then(|_| staged.flush())
        .and_then(|_| staged.as_file().sync_all())
        .map_err(|error| format!("failed to stage ACP trace: {error}"))?;
    Ok(staged)
}

fn is_response(value: &Value) -> bool {
    value.get("id").is_some() && (value.get("result").is_some() || value.get("error").is_some())
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            duration.as_millis().try_into().unwrap_or(u64::MAX)
        })
}
