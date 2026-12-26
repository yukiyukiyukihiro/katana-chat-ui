use gpui::AppContext;
use gpui::{
    App, Bounds, Context, Entity, IntoElement, ParentElement, Render, Styled, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, px, size,
};
use katana_chat_ui::{ChatUiSurface, kuc::ChatUiRuntimeEffect};
use katana_chat_ui_gpui::GpuiKucView;

pub(super) use kcu_host_support::fixture::Fixture;

pub(super) fn open(fixture: Fixture, cx: &mut App) -> Result<(), String> {
    let Fixture {
        surface,
        width,
        height,
    } = fixture;
    let runtime = GpuiKucView::prepare(&surface).map_err(|error| error.to_string())?;
    let bounds = Bounds::centered(None, size(px(width as f32), px(height as f32)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("katana-chat-ui harness gpui".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let opening = cx.open_window(options, move |_, cx| {
        cx.new(|cx| FixtureHost::mount(runtime, surface, cx))
    });
    cx.spawn(async move |cx| match opening.await {
        Ok(_) => cx.update(|cx| cx.activate(true)),
        Err(error) => super::fatal_fixture(&error.to_string()),
    })
    .detach();
    Ok(())
}

struct FixtureHost {
    view: Entity<GpuiKucView>,
}

impl FixtureHost {
    fn mount(
        runtime: katana_chat_ui::kuc::ChatUiRuntime,
        surface: ChatUiSurface,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut response_surface = surface.clone();
        let view = cx.new(move |view_cx| {
            GpuiKucView::from_runtime(
                runtime,
                surface,
                move |effect, _| {
                    apply_fixture_effect(&mut response_surface, effect);
                    Some(response_surface.clone())
                },
                view_cx,
            )
        });
        Self { view }
    }
}

fn apply_fixture_effect(surface: &mut ChatUiSurface, effect: ChatUiRuntimeEffect) {
    match effect {
        ChatUiRuntimeEffect::DraftChanged(draft) => surface.composer.text = draft,
        ChatUiRuntimeEffect::Action(_) => {
            eprintln!("UI fixture action unsupported without a provider");
        }
        _ => {}
    }
}

impl Render for FixtureHost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.view.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::Fixture;
    use std::ffi::OsString;

    #[test]
    fn dimensions_match_request_viewport_bounds() -> Result<(), String> {
        if Fixture::dimension(OsString::from("320"), 320)? != 320
            || Fixture::dimension(OsString::from("240"), 240)? != 240
        {
            return Err("accepted dimensions changed".into());
        }
        for (value, minimum) in [
            ("0", 320),
            ("-1", 320),
            ("NaN", 320),
            ("inf", 320),
            ("1.5", 320),
            ("4097", 320),
            ("319", 320),
            ("239", 240),
        ] {
            if Fixture::dimension(OsString::from(value), minimum).is_ok() {
                return Err(format!("accepted invalid dimension: {value}"));
            }
        }
        Ok(())
    }
}
