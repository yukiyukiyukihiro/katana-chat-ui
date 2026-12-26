use super::{
    ChatHistoryRecord, ChatSessionSnapshot, HISTORY_VERSION, Path, PreparedHistorySave, Write, fs,
    unix_millis,
};

impl PreparedHistorySave {
    pub(crate) fn commit(self) -> Result<(), String> {
        if let Err(error) = cache_matches(&self.cache_path, self.old_cache.as_deref()) {
            return Err(format!("history commit refused: {error}"));
        }
        self.staged_cache
            .persist(&self.cache_path)
            .map_err(|error| error.error.to_string())?;
        if let Err(error) = self.staged_session.persist(&self.session_path) {
            let commit_error = error.error.to_string();
            if let Err(rollback) = restore_cache(
                &self.cache_path,
                self.old_cache.as_deref(),
                &self.expected_cache,
            ) {
                return Err(format!(
                    "history commit failed: {commit_error}; cache rollback failed: {rollback}"
                ));
            }
            return Err(format!("history commit failed: {commit_error}"));
        }
        Ok(())
    }
}

fn cache_matches(path: &Path, expected: Option<&[u8]>) -> Result<(), String> {
    match fs::read(path) {
        Ok(actual) if expected.is_some_and(|expected| actual == expected) => Ok(()),
        Ok(_) => Err("cache changed before commit; refusing overwrite".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && expected.is_none() => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Err("cache changed before commit; refusing overwrite".to_string())
        }
        Err(error) => Err(format!(
            "cache check failed before commit for {}: {error}",
            path.display()
        )),
    }
}

pub(super) fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub(super) fn restore_cache(
    cache_path: &Path,
    old_cache: Option<&[u8]>,
    expected_cache: &[u8],
) -> Result<(), String> {
    let current = fs::read(cache_path).map_err(|error| error.to_string())?;
    if current != expected_cache {
        return Err("cache changed after commit; refusing overwrite".to_string());
    }
    match old_cache {
        Some(content) => write_bytes(cache_path, content),
        None => fs::remove_file(cache_path).map_err(|error| error.to_string()),
    }
}

pub(super) fn create_parent(path: &Path) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("history parent is unavailable: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())
}

pub(super) fn stage_bytes(path: &Path, content: &[u8]) -> Result<tempfile::NamedTempFile, String> {
    let parent = path.parent().ok_or("history parent is missing")?;
    let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
    staged
        .write_all(content)
        .map_err(|error| error.to_string())?;
    Ok(staged)
}

fn write_bytes(path: &Path, content: &[u8]) -> Result<(), String> {
    let staged = stage_bytes(path, content)?;
    staged
        .persist(path)
        .map_err(|error| error.error.to_string())?;
    Ok(())
}

impl ChatHistoryRecord {
    pub(super) fn new(
        provider_id: &str,
        session_id: &str,
        snapshot: ChatSessionSnapshot,
    ) -> Result<Self, String> {
        Ok(Self {
            version: HISTORY_VERSION,
            session_id: session_id.to_string(),
            provider_id: provider_id.to_string(),
            updated_at_unix_millis: unix_millis().map_err(|error| error.to_string())?,
            snapshot,
        })
    }
}
