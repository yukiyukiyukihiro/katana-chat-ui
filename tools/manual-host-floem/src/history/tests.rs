use super::ManualHistoryStore;
use katana_chat_ui::ChatSession;
use std::{fs, path::PathBuf};

#[test]
fn saves_session_under_provider_specific_harness_directory() -> Result<(), String> {
    let root = temp_root("provider-root");
    let store = ManualHistoryStore::new(root.clone());
    let session = ChatSession::new();

    store.save("katanagent", "session-1", session.snapshot())?;

    let saved_path = root
        .join("tmp")
        .join("harness-katanagent")
        .join("sessions")
        .join("session-1.json");
    assert!(saved_path.is_file());
    cleanup(root);
    Ok(())
}

#[test]
fn loads_latest_session_from_all_provider_histories() -> Result<(), String> {
    let root = temp_root("latest");
    let store = ManualHistoryStore::new(root.clone());
    store.save("katanagent", "session-1", titled_snapshot("old"))?;
    store.save("claude-code", "session-2", titled_snapshot("new"))?;

    let latest = store
        .load_latest()?
        .ok_or_else(|| "latest history is missing".to_string())?;

    assert_eq!(latest.session_id, "session-2");
    assert_eq!(latest.snapshot.title, "new");
    cleanup(root);
    Ok(())
}

#[test]
fn lists_and_loads_saved_sessions() -> Result<(), String> {
    let root = temp_root("list");
    let store = ManualHistoryStore::new(root.clone());
    store.save("katanagent", "session-1", titled_snapshot("first"))?;
    store.save("claude-code", "session-2", titled_snapshot("second"))?;

    let sessions = store.list_sessions()?;
    let loaded = store
        .load_session("session-1")?
        .ok_or_else(|| "session-1 is missing".to_string())?;

    assert_eq!(sessions.len(), 2);
    assert_eq!(loaded.snapshot.title, "first");
    assert!(store.load_session("missing")?.is_none());
    cleanup(root);
    Ok(())
}

fn titled_snapshot(title: &str) -> katana_chat_ui::ChatSessionSnapshot {
    let mut snapshot = ChatSession::new().snapshot();
    snapshot.title = title.to_owned();
    snapshot
}

fn temp_root(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kcu-history-{label}-{}",
        ManualHistoryStore::new_session_id()
    ));
    let _ = fs::remove_dir_all(&path);
    path
}

fn cleanup(path: PathBuf) {
    let _ = fs::remove_dir_all(path);
}
