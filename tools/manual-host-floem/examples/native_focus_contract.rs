//! 実SDKのフォーカス配送と入力保持を、providerへ接続せず公開mount APIで検証する。
//! 自動検証では専用displayを使い、既存の利用者の入力やウィンドウに干渉させない。

#[path = "native_focus_contract/diagnostics.rs"]
mod diagnostics;

#[path = "native_focus_contract/input_observer.rs"]
mod input_observer;

use diagnostics::{fatal, object, record};

use floem::{
    Application, HasViewId, IntoView, ParentView, ViewId,
    event::listener,
    reactive::RwSignal,
    views::{Button, Decorators, Label, Stack},
    window::WindowConfig,
};
use katana_chat_ui::{ChatSession, ChatUiSurface};
use katana_chat_ui_floem::{FloemChatView, FloemKucCallbacks};

const MOUNT_SCALE: f32 = 1.0;
const CHAT_VIEWPORT_WIDTH: u32 = 1280;
const CHAT_VIEWPORT_HEIGHT: u32 = 836;
const WINDOW_WIDTH: f64 = 1280.0;
const WINDOW_HEIGHT: f64 = 900.0;
const SIBLING_CONTROL_WIDTH: f64 = 240.0;
const QUIT_CONTROL_WIDTH: f64 = 180.0;
const CONTROL_HEIGHT: f64 = 44.0;
const CONTROL_GAP: f64 = 16.0;
const CONTROL_ROW_HEIGHT: f64 = 64.0;
const BLUR_TARGET_WIDTH: f64 = 320.0;
const BLUR_TARGET_HEIGHT: f64 = 160.0;

fn measure_composer(model: &ChatUiSurface) {
    let mut measurement = match katana_chat_ui::kuc::ChatUiRuntime::light(model) {
        Ok(runtime) => runtime,
        Err(error) => fatal(error),
    };
    let viewport = katana_chat_ui::kuc::ChatUiRuntimeViewport::new(
        CHAT_VIEWPORT_WIDTH,
        CHAT_VIEWPORT_HEIGHT,
        MOUNT_SCALE,
    );
    let frame = match measurement.render(model, viewport) {
        Ok(frame) => frame,
        Err(error) => fatal(error),
    };
    let bounds = frame.composer.bounds;
    record(
        "expected-composer",
        object([
            ("x", bounds.x.into()),
            ("y", bounds.y.into()),
            ("width", bounds.width.into()),
            ("height", bounds.height.into()),
            (
                "source",
                "separate public runtime; not mounted private runtime observation".into(),
            ),
        ]),
    );
}

fn observe_chat(chat: impl IntoView, id: ViewId) -> impl IntoView {
    chat.on_event_cont(listener::FocusLost, move |_, _| {
        record("chat-focus-lost", true);
        /* WHY: 観測用再描画だけを要求し、IME解除やKUCへのイベント転送は製品へ委ねる。 */
        id.request_paint();
    })
    .on_event_cont(listener::FocusGained, move |_, _| {
        record("chat-focus-gained", true);
    })
    .on_event_cont(listener::WindowLostFocus, move |_, _| {
        record("chat-window-lost-focus", true);
        id.request_paint();
    })
}

fn mounted_chat(model: ChatUiSurface) -> (impl IntoView, ViewId) {
    let surface = RwSignal::new(model);
    let draft = RwSignal::new(String::new());
    let chat = match FloemChatView::mount(
        surface,
        draft,
        MOUNT_SCALE,
        FloemKucCallbacks {
            on_action: |action| record("typed-action", format!("{action:?}")),
            on_draft: |text| record("draft", text),
        },
    ) {
        Ok(chat) => chat,
        Err(error) => fatal(error),
    };
    let id = chat.view_id();
    (observe_chat(input_observer::observe(chat, "chat"), id), id)
}

fn sibling_control() -> impl IntoView {
    let sibling = Button::new().children(Label::new(|| "Move focus here"));
    let id = sibling.view_id();
    let sibling = sibling
        .on_click(move |_| id.request_focus())
        .on_event_cont(listener::FocusGained, |_, _| {
            record("sibling-focus-gained", true);
        })
        .style(|style| style.width(SIBLING_CONTROL_WIDTH).height(CONTROL_HEIGHT));
    input_observer::observe(sibling, "sibling")
}

fn quit_control() -> impl IntoView {
    Button::new()
        .children(Label::new(|| "Finish probe"))
        .on_click(|_| {
            record("quit-requested", true);
            Application::quit();
        })
        .style(|style| style.width(QUIT_CONTROL_WIDTH).height(CONTROL_HEIGHT))
}

fn view() -> impl IntoView {
    let mut session = ChatSession::new();
    session.set_provider_configured("KatanAgent");
    let model = ChatUiSurface::from_render_model(&session.render_model());
    measure_composer(&model);
    let (chat, id) = mounted_chat(model);
    let top = Stack::horizontal()
        .children((sibling_control(), quit_control()))
        .style(|style| style.height(CONTROL_ROW_HEIGHT).gap(CONTROL_GAP));
    let root = Stack::vertical()
        .children((
            top,
            Stack::new().children(chat).style(|style| {
                style
                    .width(WINDOW_WIDTH)
                    .height(CHAT_VIEWPORT_HEIGHT as f64)
            }),
        ))
        .style(|style| style.width(WINDOW_WIDTH).height(WINDOW_HEIGHT));
    root.on_event_cont(listener::WindowLostFocus, move |_, _| {
        record("window-lost-focus", true);
        id.request_paint();
    })
}

fn record_startup() {
    record(
        "startup",
        object([
            ("mount_scale_argument", MOUNT_SCALE.into()),
            ("native_scale", "unknown".into()),
        ]),
    );
}

fn main() {
    record_startup();
    Application::new()
        .open_window(
            |_| view().into_any(),
            Some(
                WindowConfig::default()
                    .title("KCU isolated focus probe attempt2")
                    .size((WINDOW_WIDTH, WINDOW_HEIGHT)),
            ),
        )
        .open_window(
            |_| {
                Button::new()
                    .children(Label::new(|| "Private blur target"))
                    .into_any()
            },
            Some(
                WindowConfig::default()
                    .title("KCU isolated blur target attempt2")
                    .size((BLUR_TARGET_WIDTH, BLUR_TARGET_HEIGHT)),
            ),
        )
        .run();
    record("app-run-returned", true);
}
