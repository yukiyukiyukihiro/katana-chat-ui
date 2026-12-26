use super::{Path, PathBuf};

pub(super) fn markdown_file_uri(
    uri: &str,
    workspace_root: &Path,
) -> Result<Option<String>, String> {
    let Some(path) = uri.strip_prefix("file://") else {
        return Ok(None);
    };
    if !is_markdown_path(path) {
        return Ok(None);
    }
    relative_tmp_path(path, workspace_root, false).map(Some)
}

pub(super) fn relative_tmp_path(
    path: &str,
    workspace_root: &Path,
    creating: bool,
) -> Result<String, String> {
    let path = if path.starts_with('/') {
        absolute_relative_path(path, workspace_root, creating)?
    } else {
        path.to_string()
    };
    let path = path
        .split('/')
        .filter(|component| *component != ".")
        .collect::<Vec<_>>()
        .join("/");
    if valid_tmp_markdown_path(&path) {
        Ok(path)
    } else {
        Err(format!("Markdown output path is outside tmp: {path}"))
    }
}

pub(super) fn absolute_relative_path(
    path: &str,
    workspace_root: &Path,
    creating: bool,
) -> Result<String, String> {
    let root = workspace_root
        .canonicalize()
        .map_err(|error| format!("workspace root is unavailable: {error}"))?;
    resolve_absolute_path(Path::new(path), creating)
        .map_err(|error| format!("Markdown output path is unavailable: {error}"))?
        .strip_prefix(root)
        .map_err(|_| format!("Markdown output path is outside workspace: {path}"))
        .map(|relative| relative.to_string_lossy().into_owned())
}

pub(super) fn resolve_absolute_path(path: &Path, creating: bool) -> std::io::Result<PathBuf> {
    match path.canonicalize() {
        Ok(resolved) => Ok(resolved),
        Err(error) if creating && error.kind() == std::io::ErrorKind::NotFound => {
            match path.symlink_metadata() {
                Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => {
                    let parent = path.parent().ok_or(error)?;
                    let name = path.file_name().ok_or_else(|| {
                        std::io::Error::new(std::io::ErrorKind::InvalidInput, "missing file name")
                    })?;
                    Ok(parent.canonicalize()?.join(name))
                }
                _ => Err(error),
            }
        }
        Err(error) => Err(error),
    }
}

pub(super) fn valid_tmp_markdown_path(path: &str) -> bool {
    path.starts_with("tmp/")
        && is_markdown_path(path)
        && path.split('/').all(|part| !part.is_empty() && part != "..")
}

pub(super) fn is_markdown_path(path: &str) -> bool {
    path.ends_with(".md") || path.ends_with(".markdown")
}

pub(super) fn markdown_path(prompt: &str) -> Option<String> {
    [".markdown", ".md"].into_iter().find_map(|extension| {
        prompt
            .find(extension)
            .map(|index| path_ending_at(prompt, index + extension.len()))
    })
}

pub(super) fn markdown_paths(prompt: &str) -> Vec<String> {
    [".markdown", ".md"]
        .into_iter()
        .flat_map(|extension| {
            prompt
                .match_indices(extension)
                .map(move |(index, _)| path_ending_at(prompt, index + extension.len()))
        })
        .collect()
}

pub(super) fn path_ending_at(prompt: &str, end: usize) -> String {
    let start = prompt[..end]
        .char_indices()
        .rev()
        .find(|(_, character)| !path_character(*character))
        .map_or(0, |(index, character)| index + character.len_utf8());
    prompt[start..end].to_string()
}

pub(super) fn path_character(character: char) -> bool {
    !character.is_whitespace() && !"`'\"()[]{},:;!?「」".contains(character)
}
