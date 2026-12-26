use super::{HostMetadata, command};
use anyhow::{Result, anyhow};
use std::{fs, path::PathBuf};
pub(super) struct Collector {
    pub(super) directory: PathBuf,
    pub(super) failures: Vec<String>,
}

impl Collector {
    pub(super) fn record(&mut self, name: &str, operation: impl FnOnce() -> Result<String>) {
        let path = self.directory.join(name);
        let content = match operation() {
            Ok(value) => format!("status=ok\n{value}\n"),
            Err(error) => {
                self.failures.push(format!("{name}: {error:#}"));
                format!("status=error\nerror={error:#}\n")
            }
        };
        if let Err(error) = fs::write(&path, content) {
            self.failures
                .push(format!("{name}: failed to write result: {error}"));
        }
    }

    pub(super) fn find_window(
        &mut self,
        metadata: &HostMetadata,
        child_pid: u32,
    ) -> Option<String> {
        let result = (|| -> Result<Option<String>> {
            let output = command("xdotool", &["search", "--name", metadata.window_title])?;
            for id in output.lines().map(str::trim).filter(|id| !id.is_empty()) {
                let title = command("xdotool", &["getwindowname", id])?;
                let pid = command("xprop", &["-id", id, "_NET_WM_PID"])?;
                if title.trim() == metadata.window_title
                    && super::super::linux::parse_window_pid(&pid)? == Some(child_pid)
                {
                    return Ok(Some(id.to_string()));
                }
            }
            Ok(None)
        })();
        match result {
            Ok(window) => window,
            Err(error) => {
                self.failures.push(format!("window search: {error:#}"));
                None
            }
        }
    }

    pub(super) fn finish(self) -> Result<()> {
        if self.failures.is_empty() {
            Ok(())
        } else {
            Err(anyhow!(
                "failure diagnostics had errors: {}",
                self.failures.join("; ")
            ))
        }
    }
}
