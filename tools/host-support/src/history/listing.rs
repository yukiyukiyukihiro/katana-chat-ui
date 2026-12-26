use super::{
    ChatHistoryIssue, ChatHistoryListing, ChatHistoryRecord, HARNESS_PREFIX, HISTORY_VERSION, Path,
    SESSIONS_DIRECTORY, fs, validate_identifier,
};

pub(super) fn read_provider_records(path: &Path) -> Result<ChatHistoryListing, String> {
    let mut listing = ChatHistoryListing {
        records: Vec::new(),
        issues: Vec::new(),
    };
    for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let provider = entry.path();
        if !is_harness_root(&provider) {
            continue;
        }
        let provider_listing = read_records(&provider.join(SESSIONS_DIRECTORY))?;
        listing.records.extend(provider_listing.records);
        listing.issues.extend(provider_listing.issues);
    }
    Ok(listing)
}

fn read_records(path: &Path) -> Result<ChatHistoryListing, String> {
    if !path.is_dir() {
        return Ok(ChatHistoryListing {
            records: Vec::new(),
            issues: Vec::new(),
        });
    }
    let mut listing = ChatHistoryListing {
        records: Vec::new(),
        issues: Vec::new(),
    };
    for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry.path().extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        match read_record(&entry.path()) {
            Ok(record) => listing.records.push(record),
            Err(issue) => listing.issues.push(issue),
        }
    }
    Ok(listing)
}

fn read_record(path: &Path) -> Result<ChatHistoryRecord, ChatHistoryIssue> {
    let path = path.to_path_buf();
    let content = fs::read_to_string(&path).map_err(|error| ChatHistoryIssue {
        path: path.clone(),
        reason: error.to_string(),
    })?;
    let record: ChatHistoryRecord =
        serde_json::from_str(&content).map_err(|error| ChatHistoryIssue {
            path: path.clone(),
            reason: error.to_string(),
        })?;
    if record.version != HISTORY_VERSION || record.snapshot.version != 1 {
        return Err(ChatHistoryIssue {
            path,
            reason: "unsupported history version".to_string(),
        });
    }
    validate_identifier(&record.session_id).map_err(|reason| ChatHistoryIssue { path, reason })?;
    Ok(record)
}

fn is_harness_root(path: &Path) -> bool {
    path.is_dir()
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(HARNESS_PREFIX))
}

pub(super) fn newest_first(
    left: &ChatHistoryRecord,
    right: &ChatHistoryRecord,
) -> std::cmp::Ordering {
    right
        .updated_at_unix_millis
        .cmp(&left.updated_at_unix_millis)
        .then_with(|| right.session_id.cmp(&left.session_id))
        .then_with(|| right.provider_id.cmp(&left.provider_id))
}
