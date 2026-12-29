use std::env;

use floem::{
    AnyView, IntoView, ParentView,
    peniko::Color,
    reactive::{RwSignal, SignalUpdate},
    views::{Decorators, Label, Stack},
};
use katana_chat_ui::ChatUiSurface;
use katana_chat_ui_floem::{FloemChatView, FloemKucCallbacks};

const MOUNT_SCALE: f32 = 1.0;
const CONTROL_ENABLED: &str = "1";
const CONTROL_INSET_LEFT: f64 = 20.0;
const CONTROL_INSET_TOP: f64 = 100.0;
const CONTROL_PADDING: f64 = 8.0;
const CONTROL_BACKGROUND_CHANNEL: u8 = 248;
const CONTROL_Z_INDEX: i32 = 10;
const MIN_STYLE_DIMENSION: f64 = 0.0;

pub(super) use kcu_host_support::fixture::Fixture;

pub(super) fn view(surface: ChatUiSurface) -> Result<AnyView, String> {
    let draft = RwSignal::new(surface.composer.text.clone());
    let surface = RwSignal::new(surface);
    FloemChatView::mount(
        surface,
        draft,
        MOUNT_SCALE,
        FloemKucCallbacks {
            on_action: |action| eprintln!("UI fixture action unsupported: {action:?}"),
            on_draft: move |text| draft.set(text),
        },
    )
    .map(|view| Stack::new().children(view).style(style).into_any())
    .map_err(|error| error.to_string())
}

pub(super) fn renderer_control_enabled() -> Result<bool, String> {
    renderer_control_policy(
        env::var("KCU_IME_FLOEM_RENDERER_CONTROL").ok(),
        env::var("GITHUB_ACTIONS").ok(),
        env::var("RUNNER_OS").ok(),
    )
}

fn renderer_control_policy(
    control: Option<String>,
    github_actions: Option<String>,
    runner_os: Option<String>,
) -> Result<bool, String> {
    match control.as_deref() {
        None => Ok(false),
        Some(CONTROL_ENABLED)
            if github_actions.as_deref() == Some("true")
                && runner_os.as_deref() == Some("macOS") =>
        {
            Ok(true)
        }
        Some(CONTROL_ENABLED) => Err(
            "KCU_IME_FLOEM_RENDERER_CONTROL=1 requires GITHUB_ACTIONS=true and RUNNER_OS=macOS"
                .into(),
        ),
        Some(value) => Err(format!(
            "KCU_IME_FLOEM_RENDERER_CONTROL must be 1 when set, got {value:?}"
        )),
    }
}

pub(super) fn with_renderer_control(view: AnyView) -> AnyView {
    Stack::new()
        .children((
            view,
            Label::new(|| "FLOEM RENDERER CONTROL").style(|style| {
                style
                    .absolute()
                    .inset_left(CONTROL_INSET_LEFT)
                    .inset_top(CONTROL_INSET_TOP)
                    .padding(CONTROL_PADDING)
                    .color(Color::BLACK)
                    .background(Color::from_rgb8(
                        CONTROL_BACKGROUND_CHANNEL,
                        CONTROL_BACKGROUND_CHANNEL,
                        CONTROL_BACKGROUND_CHANNEL,
                    ))
                    .z_index(CONTROL_Z_INDEX)
            }),
        ))
        .style(|style| {
            style
                .size_full()
                .min_width(MIN_STYLE_DIMENSION)
                .min_height(MIN_STYLE_DIMENSION)
        })
        .into_any()
}

fn style(style: floem::style::Style) -> floem::style::Style {
    style
        .size_full()
        .min_width(MIN_STYLE_DIMENSION)
        .min_height(MIN_STYLE_DIMENSION)
}

#[cfg(test)]
mod tests {
    use super::{CONTROL_ENABLED, Fixture, renderer_control_policy};
    const CONTROL_DISABLED: &str = "0";
    const VIEWPORT_WIDTH: u32 = 320;
    const VIEWPORT_HEIGHT: u32 = 240;
    const MAX_VIEWPORT_DIMENSION: u32 = 4096;
    use std::ffi::OsString;

    #[test]
    fn dimensions_match_request_viewport_bounds() -> Result<(), String> {
        if Fixture::dimension(OsString::from(VIEWPORT_WIDTH.to_string()), VIEWPORT_WIDTH)?
            != VIEWPORT_WIDTH
            || Fixture::dimension(OsString::from(VIEWPORT_HEIGHT.to_string()), VIEWPORT_HEIGHT)?
                != VIEWPORT_HEIGHT
        {
            return Err("accepted dimensions changed".into());
        }
        for (value, minimum) in [
            ("0".to_string(), VIEWPORT_WIDTH),
            ("-1".to_string(), VIEWPORT_WIDTH),
            ("NaN".to_string(), VIEWPORT_WIDTH),
            ("inf".to_string(), VIEWPORT_WIDTH),
            ("1.5".to_string(), VIEWPORT_WIDTH),
            ((MAX_VIEWPORT_DIMENSION + 1).to_string(), VIEWPORT_WIDTH),
            ((VIEWPORT_WIDTH - 1).to_string(), VIEWPORT_WIDTH),
            ((VIEWPORT_HEIGHT - 1).to_string(), VIEWPORT_HEIGHT),
        ] {
            if Fixture::dimension(OsString::from(&value), minimum).is_ok() {
                return Err(format!("accepted invalid dimension: {value}"));
            }
        }
        Ok(())
    }

    #[test]
    fn renderer_control_requires_github_macos_context() {
        assert_eq!(renderer_control_policy(None, None, None), Ok(false));
        assert_eq!(
            renderer_control_policy(
                Some(CONTROL_ENABLED.into()),
                Some("true".into()),
                Some("macOS".into()),
            ),
            Ok(true)
        );
        assert!(
            renderer_control_policy(
                Some(CONTROL_ENABLED.into()),
                Some("true".into()),
                Some("Linux".into()),
            )
            .is_err()
        );
        assert!(
            renderer_control_policy(
                Some(CONTROL_DISABLED.into()),
                Some("true".into()),
                Some("macOS".into()),
            )
            .is_err()
        );
    }
}
