use std::any::Any;

use floem::{
    View, ViewId,
    context::{EventCx, PaintCx, UpdateCx},
    event::{Event, EventPropagation},
    ui_events::pointer::PointerEvent,
};
use floem_renderer::{Img, Renderer};
use katana_chat_ui::{
    ChatUiAction,
    kuc::{ChatUiRuntimeClipboard, ChatUiRuntimeInput, ChatUiRuntimeViewport},
};

use super::{
    super::events::{event_input, is_paste},
    RasterChatView,
};

impl<OnAction, OnDraft> View for RasterChatView<OnAction, OnDraft>
where
    OnAction: Fn(ChatUiAction) + 'static,
    OnDraft: Fn(String) + 'static,
{
    fn id(&self) -> ViewId {
        self.id
    }

    fn update(&mut self, _cx: &mut UpdateCx, state: Box<dyn Any>) {
        self.receive_focus_update(state.as_ref());
    }

    fn event(&mut self, cx: &mut EventCx) -> EventPropagation {
        let event = &cx.event;
        if is_paste(event) {
            self.apply_clipboard(ChatUiRuntimeClipboard::Read);
            return EventPropagation::Stop;
        }
        match event_input(event, cx.window_state.has_capture(self.id)) {
            /* WHY: フォーカス喪失は登録済みの通知経由で一度だけ処理する。 */
            None | Some(ChatUiRuntimeInput::FocusLost) => EventPropagation::Continue,
            Some(input) => {
                if let Event::Pointer(PointerEvent::Down(press)) = event
                    && let Some(id) = press.pointer.pointer_id
                {
                    self.id.set_pointer_capture(id);
                }
                self.dispatch(input);
                EventPropagation::Stop
            }
        }
    }

    fn paint(&mut self, cx: &mut PaintCx) {
        let area = self.id.local_content_rect();
        self.paint_frame(
            self.viewport(),
            cx.window_state.is_focused(self.id),
            &mut |image| cx.draw_img(image, area),
        );
    }
}

impl<OnAction, OnDraft> RasterChatView<OnAction, OnDraft>
where
    OnAction: Fn(ChatUiAction) + 'static,
    OnDraft: Fn(String) + 'static,
{
    pub(super) fn paint_frame(
        &mut self,
        viewport: Option<ChatUiRuntimeViewport>,
        focused: bool,
        submit: &mut dyn FnMut(Img<'_>),
    ) {
        /* WHY: 再描画に失敗した場合、保存中の旧画像と旧キャレットを再送しない。 */
        let Some(img) = self.refresh(viewport).cloned() else {
            return;
        };
        if focused && !self.window_inactive {
            self.set_ime_cursor();
        }
        submit(Img {
            img,
            hash: &self.image_hash,
        });
    }
}
