use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use katana_chat_ui::ChatSessionSnapshot;
use serde::{Deserialize, Serialize};

mod identifier;
mod listing;
mod persistence;
use identifier::{safe_provider_id, validate_identifier};
use listing::{newest_first, read_provider_records};
#[cfg(test)]
use persistence::restore_cache;
use persistence::{create_parent, read_optional, stage_bytes};

#[cfg(test)]
mod tests;

const HISTORY_VERSION: u16 = 1;
const HARNESS_PREFIX: &str = "harness-";
const SESSIONS_DIRECTORY: &str = "sessions";
const LAST_SESSION_FILE: &str = "last-session.json";
static SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct ChatHistoryStore {
    root: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatHistoryRecord {
    pub version: u16,
    pub session_id: String,
    pub provider_id: String,
    pub updated_at_unix_millis: u128,
    pub snapshot: ChatSessionSnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatHistoryIssue {
    pub path: PathBuf,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatHistoryListing {
    pub records: Vec<ChatHistoryRecord>,
    pub issues: Vec<ChatHistoryIssue>,
}

pub(crate) struct PreparedHistorySave {
    cache_path: PathBuf,
    session_path: PathBuf,
    staged_cache: tempfile::NamedTempFile,
    staged_session: tempfile::NamedTempFile,
    old_cache: Option<Vec<u8>>,
    expected_cache: Vec<u8>,
}

impl ChatHistoryStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn new_session_id() -> String {
        let counter = SESSION_COUNTER.fetch_add(1, Ordering::Relaxed);
        match unix_millis() {
            Ok(timestamp) => format!("session-{timestamp}-{counter}"),
            Err(before_epoch) => format!(
                "session-before-{}-{counter}",
                before_epoch.duration().as_millis()
            ),
        }
    }

    pub fn save(
        &self,
        provider_id: &str,
        session_id: &str,
        snapshot: ChatSessionSnapshot,
    ) -> Result<(), String> {
        self.prepare_save(provider_id, session_id, snapshot)?
            .commit()
    }

    pub(crate) fn prepare_save(
        &self,
        provider_id: &str,
        session_id: &str,
        snapshot: ChatSessionSnapshot,
    ) -> Result<PreparedHistorySave, String> {
        validate_identifier(session_id)?;
        let record = ChatHistoryRecord::new(provider_id, session_id, snapshot)?;
        let root = self.provider_root(provider_id);
        let session_path = root
            .join(SESSIONS_DIRECTORY)
            .join(format!("{session_id}.json"));
        let cache_path = root.join(LAST_SESSION_FILE);
        create_parent(&session_path)?;
        let content = serde_json::to_vec_pretty(&record).map_err(|error| error.to_string())?;
        let staged_session = stage_bytes(&session_path, &content)?;
        let staged_cache = stage_bytes(&cache_path, &content)?;
        let old_cache = read_optional(&cache_path)?;
        Ok(PreparedHistorySave {
            cache_path,
            session_path,
            staged_cache,
            staged_session,
            old_cache,
            expected_cache: content,
        })
    }

    pub fn load_latest(&self) -> Result<Option<ChatHistoryRecord>, String> {
        Ok(self.list()?.into_iter().next())
    }

    pub fn load_latest_with_diagnostics(
        &self,
    ) -> Result<(Option<ChatHistoryRecord>, Vec<ChatHistoryIssue>), String> {
        let listing = self.list_with_diagnostics()?;
        Ok((listing.records.into_iter().next(), listing.issues))
    }

    pub fn load(&self, session_id: &str) -> Result<Option<ChatHistoryRecord>, String> {
        validate_identifier(session_id)?;
        Ok(self
            .list()?
            .into_iter()
            .find(|record| record.session_id == session_id))
    }

    pub fn load_with_diagnostics(
        &self,
        session_id: &str,
    ) -> Result<(Option<ChatHistoryRecord>, Vec<ChatHistoryIssue>), String> {
        validate_identifier(session_id)?;
        let listing = self.list_with_diagnostics()?;
        Ok((
            listing
                .records
                .into_iter()
                .find(|record| record.session_id == session_id),
            listing.issues,
        ))
    }

    pub fn list(&self) -> Result<Vec<ChatHistoryRecord>, String> {
        let listing = self.list_with_diagnostics()?;
        if let Some(issue) = listing.issues.first() {
            return Err(format!("{}: {}", issue.path.display(), issue.reason));
        }
        Ok(listing.records)
    }

    pub fn list_with_diagnostics(&self) -> Result<ChatHistoryListing, String> {
        let tmp = self.root.join("tmp");
        if !tmp.is_dir() {
            return Ok(ChatHistoryListing {
                records: Vec::new(),
                issues: Vec::new(),
            });
        }
        let mut listing = read_provider_records(&tmp)?;
        listing.records.sort_by(newest_first);
        let mut seen_session_ids = HashSet::new();
        listing
            .records
            .retain(|record| seen_session_ids.insert(record.session_id.clone()));
        Ok(listing)
    }

    fn provider_root(&self, provider_id: &str) -> PathBuf {
        self.root
            .join("tmp")
            .join(format!("{HARNESS_PREFIX}{}", safe_provider_id(provider_id)))
    }
}

fn unix_millis() -> Result<u128, std::time::SystemTimeError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_millis())
}
