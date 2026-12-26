use super::*;

impl ManualFloemState {
    pub(crate) fn undo_output(&mut self, output_id: u64) {
        match self.undo_output_result(output_id) {
            Ok(()) => self.last_event = format!("output を取り消しました: {output_id}"),
            Err(error) => self.last_event = format!("output 取り消し失敗: {error}"),
        }
        self.persist_history();
    }

    pub(super) fn apply_output_candidate(
        &mut self,
        output_id: u64,
        candidate: Option<ManualOutputCandidate>,
    ) {
        let Some(candidate) = candidate else {
            return;
        };
        let status = match Self::apply_candidate(candidate) {
            Ok(_) => OutputStatus::Applied,
            Err(reason) => OutputStatus::Failed(reason),
        };
        if let Err(error) = self.session.set_output_status(output_id, status) {
            self.last_event = format!("output status 反映失敗: {error}");
        }
    }

    pub(super) fn apply_candidate(candidate: ManualOutputCandidate) -> Result<PathBuf, String> {
        let cwd = current_working_dir()?;
        let cwd = Path::new(&cwd);
        match candidate {
            ManualOutputCandidate::File(file) => ManualFileCreateAction::apply(cwd, &file),
            ManualOutputCandidate::Diff(diff) => ManualDiffApplyAction::apply(cwd, &diff),
        }
    }

    pub(super) fn undo_output_result(&mut self, output_id: u64) -> Result<(), String> {
        let output = self
            .session
            .output(output_id)
            .map_err(|error| error.to_string())?
            .clone();
        let candidate = ManualOutputCandidate::from_kind(&output.kind)
            .ok_or_else(|| format!("output is not undoable: {output_id}"))?;
        Self::undo_candidate(candidate)?;
        self.session
            .set_output_status(output_id, OutputStatus::Reverted)
            .map_err(|error| error.to_string())
    }

    pub(super) fn undo_candidate(candidate: ManualOutputCandidate) -> Result<PathBuf, String> {
        let cwd = current_working_dir()?;
        let cwd = Path::new(&cwd);
        match candidate {
            ManualOutputCandidate::File(file) => ManualFileCreateAction::undo(cwd, &file),
            ManualOutputCandidate::Diff(diff) => ManualDiffApplyAction::undo(cwd, &diff),
        }
    }
}

pub(super) enum ManualOutputCandidate {
    File(FileCandidateOutput),
    Diff(DiffCandidateOutput),
}

impl ManualOutputCandidate {
    pub(super) fn from_kind(kind: &ChatOutputKind) -> Option<Self> {
        match kind {
            ChatOutputKind::FileCandidate(file) => Some(Self::File(file.clone())),
            ChatOutputKind::DiffCandidate(diff) => Some(Self::Diff(diff.clone())),
            ChatOutputKind::Text(_)
            | ChatOutputKind::Code(_)
            | ChatOutputKind::ToolResult(_)
            | ChatOutputKind::PermissionRequest(_) => None,
        }
    }
}

pub(super) struct ManualFileCreateAction;

impl ManualFileCreateAction {
    pub(super) fn apply(cwd: &Path, file: &FileCandidateOutput) -> Result<PathBuf, String> {
        let target_path = Self::target_path(cwd, Path::new(&file.path))?;
        let Some(parent) = target_path.parent() else {
            return Err(format!("parent directory is unavailable: {}", file.path));
        };
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        fs::write(&target_path, &file.content).map_err(|error| error.to_string())?;
        Ok(target_path)
    }

    pub(super) fn undo(cwd: &Path, file: &FileCandidateOutput) -> Result<PathBuf, String> {
        let target_path = Self::target_path(cwd, Path::new(&file.path))?;
        if !target_path.is_file() {
            return Err(format!(
                "created file is unavailable: {}",
                target_path.display()
            ));
        }
        fs::remove_file(&target_path).map_err(|error| error.to_string())?;
        Ok(target_path)
    }

    fn target_path(cwd: &Path, requested_path: &Path) -> Result<PathBuf, String> {
        let cwd = Self::normalize(cwd)?;
        let tmp_root = Self::normalize(&cwd.join("tmp"))?;
        let joined = if requested_path.is_absolute() {
            requested_path.to_path_buf()
        } else {
            cwd.join(requested_path)
        };
        let target_path = Self::normalize(&joined)?;
        if target_path.starts_with(&tmp_root) {
            return Ok(target_path);
        }
        Err(format!(
            "manual host can create files only under {}: {}",
            tmp_root.display(),
            requested_path.display()
        ))
    }

    fn normalize(path: &Path) -> Result<PathBuf, String> {
        let mut normalized = PathBuf::new();
        for component in path.components() {
            match component {
                std::path::Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
                std::path::Component::RootDir => normalized.push(Path::new("/")),
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    if !normalized.pop() {
                        return Err(format!("path escapes root: {}", path.display()));
                    }
                }
                std::path::Component::Normal(part) => normalized.push(part),
            }
        }
        Ok(normalized)
    }
}

pub(super) struct ManualDiffApplyAction;

impl ManualDiffApplyAction {
    pub(super) fn apply(cwd: &Path, diff: &DiffCandidateOutput) -> Result<PathBuf, String> {
        Self::write_content(cwd, diff, &diff.updated_content)
    }

    pub(super) fn undo(cwd: &Path, diff: &DiffCandidateOutput) -> Result<PathBuf, String> {
        Self::write_content(cwd, diff, &diff.original_content)
    }

    fn write_content(
        cwd: &Path,
        diff: &DiffCandidateOutput,
        content: &str,
    ) -> Result<PathBuf, String> {
        let target_path = ManualFileCreateAction::target_path(cwd, Path::new(&diff.target_path))?;
        if !target_path.is_file() {
            return Err(format!(
                "target file is unavailable: {}",
                target_path.display()
            ));
        }
        fs::write(&target_path, content).map_err(|error| error.to_string())?;
        Ok(target_path)
    }
}
