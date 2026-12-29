use floem::Clipboard;
use katana_chat_ui::{
    ChatUiAction,
    kuc::{ChatUiRuntimeClipboard, ChatUiRuntimeInput},
};

use super::RasterChatView;

fn ime_cursor_position_y(origin_y: f64, caret_y: i32) -> f64 {
    /* WHY: winit の AppKit 実装も左上基準の矩形全体を変換する。下端へ補正すると高さが二重に加算される。 */
    origin_y + f64::from(caret_y)
}

impl<OnAction, OnDraft> RasterChatView<OnAction, OnDraft>
where
    OnAction: Fn(ChatUiAction) + 'static,
    OnDraft: Fn(String) + 'static,
{
    pub(super) fn apply_clipboard(&mut self, effect: ChatUiRuntimeClipboard) {
        match effect {
            ChatUiRuntimeClipboard::Read => self.paste(Clipboard::get_contents().ok()),
            ChatUiRuntimeClipboard::Write(text) => {
                let _ = Clipboard::set_contents(text);
            }
        }
    }

    pub(super) fn paste(&mut self, contents: Option<String>) {
        let Some(text) = contents.filter(|text| !text.is_empty()) else {
            return;
        };
        self.dispatch(ChatUiRuntimeInput::ClipboardPaste(text));
    }

    pub(super) fn set_ime_cursor(&self) {
        if let Some(frame) = &self.frame {
            let origin = self.id.visual_rect_no_clip().origin();
            let caret = frame
                .composer
                .text_surface
                .preedit
                .as_ref()
                .map_or(frame.composer.text_surface.selection.caret, |it| it.caret);
            self.id.window().set_ime_allowed(true);
            self.id.window().set_ime_cursor_area(
                floem::kurbo::Point::new(
                    origin.x + f64::from(caret.x),
                    ime_cursor_position_y(origin.y, caret.y),
                ),
                floem::kurbo::Size::new(caret.width.max(1).into(), caret.height.max(1).into()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ime_cursor_position_y;

    #[test]
    fn ime_cursor_starts_at_the_top_of_the_caret() {
        assert_eq!(ime_cursor_position_y(0.0, 490), 490.0);
        assert_eq!(ime_cursor_position_y(63.0, 490), 553.0);
    }
}
