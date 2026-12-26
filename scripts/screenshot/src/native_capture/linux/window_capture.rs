use super::{
    super::png::{PngDimensions, remove_stale, validate_png},
    Window,
};
use anyhow::{Context, Result};
use std::path::Path;

pub(super) fn capture_window(child_pid: u32, window: Window, output_path: &Path) -> Result<()> {
    anyhow::ensure!(
        window.width > 0 && window.height > 0,
        "X11 window has invalid dimensions"
    );
    let xwd_path = output_path.with_extension(format!("{child_pid}.xwd"));
    let png_path = output_path.with_extension(format!("{child_pid}.png"));
    remove_stale(&xwd_path)?;
    remove_stale(&png_path)?;
    run_xwd(window.id, &xwd_path)?;
    run_convert(&xwd_path, &png_path)?;
    validate_png(
        &png_path,
        PngDimensions {
            width: window.width,
            height: window.height,
        },
    )?;
    std::fs::rename(&png_path, output_path)
        .with_context(|| format!("failed to publish screenshot: {}", output_path.display()))?;
    std::fs::remove_file(&xwd_path)
        .with_context(|| format!("failed to remove capture data: {}", xwd_path.display()))
}

fn run_xwd(window_id: u64, output_path: &Path) -> Result<()> {
    let output = crate::process::ProcessService::command("xwd")
        .args(["-silent", "-id", &window_id.to_string(), "-out"])
        .arg(output_path)
        .output()
        .context("failed to launch xwd")?;
    anyhow::ensure!(
        output.status.success(),
        "xwd failed for window {window_id}: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

fn run_convert(xwd_path: &Path, png_path: &Path) -> Result<()> {
    let output = crate::process::ProcessService::command("convert")
        .arg(xwd_path)
        .arg("-strip")
        .arg(png_path)
        .output()
        .context("failed to launch ImageMagick convert")?;
    anyhow::ensure!(
        output.status.success(),
        "ImageMagick convert failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}
