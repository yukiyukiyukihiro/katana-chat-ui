use super::*;

#[test]
fn explicit_existing_markdown_edit_reads_workspace_file_and_builds_diff() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    fs::create_dir(root.path().join("tmp")).map_err(|error| error.to_string())?;
    for relative in ["tmp/report.md", "tmp/report.markdown"] {
        assert_existing_edit_context(root.path(), relative)?;
    }
    Ok(())
}

#[test]
fn explicit_markdown_edit_rejects_missing_and_directory_targets() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    fs::create_dir(root.path().join("tmp")).map_err(|error| error.to_string())?;
    let directory = root.path().join("tmp/directory.md");
    fs::create_dir(&directory).map_err(|error| error.to_string())?;
    for prompt in [
        "tmp/missing.md を編集してください".to_string(),
        "tmp/directory.md を編集してください".to_string(),
        format!(
            "{} を編集してください",
            root.path().join("tmp/missing.markdown").display()
        ),
        format!("{} を編集してください", directory.display()),
    ] {
        if select(&[], &prompt, root.path()).is_ok() {
            return Err(format!(
                "unsafe or unavailable edit target was accepted: {prompt}"
            ));
        }
    }
    Ok(())
}

#[test]
fn explicit_edit_rejects_ambiguous_markdown_targets_without_attachments() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let tmp = root.path().join("tmp");
    fs::create_dir(&tmp).map_err(|error| error.to_string())?;
    fs::write(tmp.join("first.md"), "first").map_err(|error| error.to_string())?;
    fs::write(tmp.join("second.md"), "second").map_err(|error| error.to_string())?;
    let prompt = "tmp/first.md と tmp/second.md を編集してください";
    select(&[], prompt, root.path())
        .is_err()
        .then_some(())
        .ok_or_else(|| "multiple explicit markdown targets were accepted".to_string())
}

#[test]
fn repeated_edit_path_and_current_directory_alias_use_one_target() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    fs::create_dir(root.path().join("tmp")).map_err(|error| error.to_string())?;
    fs::write(root.path().join("tmp/report.md"), "before").map_err(|error| error.to_string())?;
    let context = select(
        &[],
        "tmp/report.md を編集し ./tmp/report.md を更新",
        root.path(),
    )?;
    assert_eq!(context.intent, AiIntent::Modify);
    assert_eq!(context.document.uri, "file://tmp/report.md");
    assert_eq!(context.document.content, "before");
    Ok(())
}

#[cfg(unix)]
#[test]
fn edit_symlink_cannot_read_a_workspace_file_outside_tmp() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    fs::create_dir(root.path().join("tmp")).map_err(|error| error.to_string())?;
    fs::write(root.path().join("private.md"), "outside allowed tmp")
        .map_err(|error| error.to_string())?;
    std::os::unix::fs::symlink(
        root.path().join("private.md"),
        root.path().join("tmp/alias.md"),
    )
    .map_err(|error| error.to_string())?;
    assert!(select(&[], "tmp/alias.md を編集", root.path()).is_err());
    Ok(())
}

#[test]
fn explicit_markdown_edit_rejects_invalid_utf8_before_chat_fallback() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    fs::create_dir(root.path().join("tmp")).map_err(|error| error.to_string())?;
    let relative = root.path().join("tmp/invalid.md");
    fs::write(&relative, [0xff, 0xfe, 0xfd]).map_err(|error| error.to_string())?;
    for prompt in [
        "tmp/invalid.md を編集してください".to_string(),
        format!("{} を編集してください", relative.display()),
    ] {
        if select(&[], &prompt, root.path()).is_ok() {
            return Err(format!("invalid UTF-8 target was accepted: {prompt}"));
        }
    }
    Ok(())
}

#[test]
fn explicit_markdown_edit_rejects_outside_and_parent_traversal_targets() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    fs::create_dir(root.path().join("tmp")).map_err(|error| error.to_string())?;
    let outside = tempfile::tempdir().map_err(|error| error.to_string())?;
    let outside_file = outside.path().join("outside.md");
    fs::write(&outside_file, "outside").map_err(|error| error.to_string())?;
    for prompt in [
        "notes/report.md を編集してください".to_string(),
        "tmp/../report.md を編集してください".to_string(),
        format!("{} を編集してください", outside_file.display()),
        format!(
            "{} を編集してください",
            root.path().join("tmp/../report.md").display()
        ),
    ] {
        if select(&[], &prompt, root.path()).is_ok() {
            return Err(format!(
                "outside or traversal target was accepted: {prompt}"
            ));
        }
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn explicit_markdown_edit_rejects_symlink_escape_before_reading_data() -> Result<(), String> {
    let root = tempfile::tempdir().map_err(|error| error.to_string())?;
    let outside = tempfile::tempdir().map_err(|error| error.to_string())?;
    fs::write(outside.path().join("escape.md"), "outside").map_err(|error| error.to_string())?;
    fs::create_dir(root.path().join("tmp")).map_err(|error| error.to_string())?;
    std::os::unix::fs::symlink(
        outside.path().join("escape.md"),
        root.path().join("tmp/escape.md"),
    )
    .map_err(|error| error.to_string())?;
    let prompt = "tmp/escape.md を編集してください";
    if select(&[], prompt, root.path()).is_ok() {
        return Err("relative symlink escape was accepted".into());
    }
    let absolute = format!(
        "{} を編集してください",
        root.path().join("tmp/escape.md").display()
    );
    if select(&[], &absolute, root.path()).is_ok() {
        return Err("absolute symlink escape was accepted".into());
    }
    Ok(())
}
