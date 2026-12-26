use anyhow::{Context, Result, bail};
use std::{
    process::Child,
    thread,
    time::{Duration, Instant},
};

const WINDOW_WAIT_SECONDS: u64 = 30;
const WINDOW_POLL_MILLIS: u64 = 350;

pub(super) fn wait_until<T>(
    child: &mut Child,
    label: &str,
    query: impl FnMut(&mut Child) -> Result<Option<T>>,
) -> Result<T> {
    let deadline = Instant::now() + Duration::from_secs(WINDOW_WAIT_SECONDS);
    poll_until(child, label, deadline, query)
}

fn poll_until<T>(
    child: &mut Child,
    label: &str,
    deadline: Instant,
    mut query: impl FnMut(&mut Child) -> Result<Option<T>>,
) -> Result<T> {
    loop {
        ensure_child_running(child, label)?;
        if let Some(value) = query(child)? {
            return Ok(value);
        }
        if Instant::now() >= deadline {
            bail!("timed out waiting for {label}");
        }
        thread::sleep(Duration::from_millis(WINDOW_POLL_MILLIS));
    }
}

fn ensure_child_running(child: &mut Child, label: &str) -> Result<()> {
    if let Some(status) = child
        .try_wait()
        .context("failed to inspect native host process")?
    {
        bail!("native host exited while waiting for {label}: {status}");
    }
    Ok(())
}
