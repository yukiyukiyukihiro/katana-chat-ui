//! 公開Viewを同一idのまま委譲し、実入力配送だけを診断する。
use std::{any::Any, borrow::Cow};

use floem::{
    View, ViewId,
    context::{EventCx, PaintCx, StyleCx, UpdateCx},
    event::{Event, EventPropagation, ImeEvent, KeyEvent},
    kurbo::Size,
    style::{Style, StyleClassRef},
    ui_events::{
        keyboard::{Key, KeyState, Modifiers, NamedKey},
        pointer::{PointerEvent, PointerUpdate},
    },
    view::MeasureCx,
};
use serde_json::Value;

use super::diagnostics::{object, record};

pub(super) fn observe<V: View>(inner: V, name: &'static str) -> impl View {
    InputObserver { inner, name }
}

struct InputObserver<V> {
    inner: V,
    name: &'static str,
}

impl<V: View> View for InputObserver<V> {
    fn id(&self) -> ViewId {
        self.inner.id()
    }

    fn view_style(&self) -> Option<Style> {
        self.inner.view_style()
    }

    fn view_class(&self) -> Option<StyleClassRef> {
        self.inner.view_class()
    }

    fn debug_name(&self) -> Cow<'static, str> {
        self.inner.debug_name()
    }

    fn update(&mut self, cx: &mut UpdateCx, state: Box<dyn Any>) {
        self.inner.update(cx, state);
    }

    fn style_pass(&mut self, cx: &mut StyleCx<'_>) {
        self.inner.style_pass(cx);
    }

    fn measure(&mut self, cx: &mut MeasureCx) -> Option<Size> {
        self.inner.measure(cx)
    }

    fn semantics(&self, node: &mut floem::accesskit::Node) {
        self.inner.semantics(node);
    }

    fn event_capture(&mut self, cx: &mut EventCx) -> EventPropagation {
        self.inner.event_capture(cx)
    }

    fn event(&mut self, cx: &mut EventCx) -> EventPropagation {
        if self.name == "chat" {
            observe_input(self.inner.id(), &cx.event);
        }
        self.inner.event(cx)
    }

    fn paint(&mut self, cx: &mut PaintCx) {
        record_bounds(self.name, self.inner.id());
        self.inner.paint(cx);
    }
}

fn record_bounds(name: &'static str, id: ViewId) {
    let content = id.local_content_rect();
    let layout = id.visual_rect_no_clip();
    record(
        "view-bounds",
        object([
            ("name", name.into()),
            ("x0", content.x0.into()),
            ("y0", content.y0.into()),
            ("x1", content.x1.into()),
            ("y1", content.y1.into()),
            ("layout_x0", layout.x0.into()),
            ("layout_y0", layout.y0.into()),
            ("layout_x1", layout.x1.into()),
            ("layout_y1", layout.y1.into()),
            ("geometry_source", "paint-window-visual-rect-no-clip".into()),
        ]),
    );
}

fn observe_input(id: ViewId, event: &Event) {
    if std::env::var("KCU_PRIVATE_FOCUS_PROBE").as_deref() != Ok("1") {
        return;
    }
    match event {
        Event::Pointer(PointerEvent::Move(pointer)) => observe_pointer(id, pointer),
        Event::Key(key) if key.state == KeyState::Down => record_key("sdk-key-down", key),
        Event::Key(key) => record_key("sdk-key-up", key),
        Event::Ime(ImeEvent::Commit(text)) => record(
            "sdk-ime-commit",
            object([
                ("text_kind", text_kind(Some(text)).into()),
                ("text_len", text.len().into()),
            ]),
        ),
        _ => {}
    }
}

fn observe_pointer(id: ViewId, pointer: &PointerUpdate) {
    let pos = pointer.current.logical_point();
    record(
        "sdk-pointer-move",
        object([("x", pos.x.into()), ("y", pos.y.into())]),
    );
    /* WHY: 実PointerMoveの配送後に、同じ公開Viewの実runtime描画だけを要求する。 */
    id.request_paint();
}

fn text_kind(text: Option<&str>) -> &'static str {
    match text {
        None => "none",
        Some("") => "empty",
        Some("\u{16}") => "control-v",
        Some(value) if value.eq_ignore_ascii_case("v") => "v",
        Some(_) => "other",
    }
}

fn logical_kind(key: &Key) -> &'static str {
    match key {
        Key::Character(value) if value.eq_ignore_ascii_case("v") => "v",
        Key::Named(NamedKey::Control) => "control",
        _ => "other",
    }
}

fn record_key(kind: &str, key: &KeyEvent) {
    let text = match &key.key {
        Key::Character(value) => Some(value.as_str()),
        _ => None,
    };
    record(
        kind,
        object([
            ("logical_kind", logical_kind(&key.key).into()),
            ("base_kind", logical_kind(&key.key_without_modifiers).into()),
            ("text_kind", text_kind(text).into()),
            (
                "text_len",
                text.map_or(Value::Null, |text| text.len().into()),
            ),
            ("control", key.modifiers.contains(Modifiers::CONTROL).into()),
            ("meta", key.modifiers.contains(Modifiers::META).into()),
            ("alt", key.modifiers.contains(Modifiers::ALT).into()),
            ("altgr", key.modifiers.contains(Modifiers::ALT_GRAPH).into()),
            ("shift", key.modifiers.contains(Modifiers::SHIFT).into()),
        ]),
    );
}
