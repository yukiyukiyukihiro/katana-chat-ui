use eframe::egui;
use katana_chat_ui::{ChatUiSurface, kuc::ChatUiAction};
use katana_chat_ui_egui::{EguiChatController, EguiChatView};

pub(super) use kcu_host_support::fixture::Fixture;

pub(crate) struct FixtureApp {
    controller: FixtureController,
    surface: ChatUiSurface,
    view: EguiChatView,
    error: Option<String>,
}

impl FixtureApp {
    pub(super) fn new(surface: ChatUiSurface) -> Self {
        Self {
            controller: FixtureController {
                draft: surface.composer.text.clone(),
            },
            surface,
            view: EguiChatView::default(),
            error: None,
        }
    }
}

impl eframe::App for FixtureApp {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let mut view = std::mem::take(&mut self.view);
        self.error = view.render(ui, &self.surface, &mut self.controller).err();
        self.view = view;
        if let Some(error) = &self.error {
            fatal(error);
        }
    }
}

fn fatal(error: &str) -> ! {
    eprintln!("manual-host-egui fixture rendering failed: {error}");
    std::process::exit(1)
}

struct FixtureController {
    draft: String,
}

impl EguiChatController for FixtureController {
    fn composer_text_mut(&mut self) -> &mut String {
        &mut self.draft
    }

    fn attach(&mut self) {}

    fn submit(&mut self) -> Result<(), String> {
        Err("UI fixture does not submit to a provider".into())
    }

    fn stop(&mut self) -> Result<(), String> {
        Err("UI fixture does not control a provider".into())
    }

    fn handle_action(&mut self, _: ChatUiAction) -> Result<(), String> {
        Err("UI fixture action is unsupported without a provider".into())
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
