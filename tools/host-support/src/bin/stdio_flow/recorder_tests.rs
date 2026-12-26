#[cfg(test)]
mod tests {
    use super::super::{
        process_bridge::StdioBridge,
        recorder_snapshot::{Recorder, stage_snapshot},
    };
    use serde_json::Value;
    use std::{ffi::OsString, fs};

    #[test]
    fn recorder_identifies_the_actual_provider_launch_profiles()
    -> Result<(), Box<dyn std::error::Error>> {
        for (vendor, expected) in [
            ("codex-cli", "codex-acp"),
            ("claude-code", "claude-agent-acp"),
        ] {
            let profile =
                kcu_host_support::AcpProviderProfile::for_vendor(vendor, std::env::current_dir()?)?;
            let args: Vec<OsString> = profile.args.into_iter().map(OsString::from).collect();
            assert_eq!(expected, StdioBridge::adapter_name(&args));
        }
        Ok(())
    }

    #[test]
    fn recorder_publishes_only_complete_jsonl_snapshots() -> Result<(), Box<dyn std::error::Error>>
    {
        let root = tempfile::tempdir()?;
        let recorder = Recorder::create(root.path().to_path_buf(), "test-acp", 42)?;
        let path = root.path().join("test-acp-42.jsonl");

        recorder.record(br#"{"jsonrpc":"2.0","method":"first"}"#, "client_to_agent");
        let previous = fs::read(&path)?;
        let staged = stage_snapshot(&path, &previous, br#"{"unfinished"#)?;
        drop(staged);
        assert_eq!(previous, fs::read(&path)?);

        recorder.record(br#"{"jsonrpc":"2.0","method":"second"}"#, "agent_to_client");
        let published = fs::read_to_string(&path)?;
        let records = published
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(records.len(), 2);
        assert_eq!(records[0]["method"], "first");
        assert_eq!(records[1]["method"], "second");
        Ok(())
    }
}
