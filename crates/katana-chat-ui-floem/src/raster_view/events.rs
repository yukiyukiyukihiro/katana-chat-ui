use floem::{
    event::{Event, FocusEvent, ImeEvent, KeyEvent},
    ui_events::{
        keyboard::{Key, KeyState, Modifiers, NamedKey},
        pointer::{PointerButton, PointerEvent},
    },
};
use katana_chat_ui::kuc::{ChatUiRuntimeCompositionPhase, ChatUiRuntimeInput, ChatUiRuntimeKey};

pub(super) fn event_input(event: &Event, active: bool) -> Option<ChatUiRuntimeInput> {
    match event {
        Event::Pointer(pointer) => pointer_input(pointer, active),
        Event::PointerWheel(wheel) => {
            let pos = wheel.state.logical_point();
            let delta = wheel.scroll_delta(None, None);
            Some(ChatUiRuntimeInput::Scroll {
                x: pos.x as f32,
                y: pos.y as f32,
                delta_x: delta.x.round() as i32,
                delta_y: delta.y.round() as i32,
            })
        }
        Event::Key(key) if key.state == KeyState::Down => key_input(key),
        Event::Ime(ime) => composition_input(ime),
        Event::Focus(FocusEvent::Lost) => Some(ChatUiRuntimeInput::FocusLost),
        _ => None,
    }
}

fn pointer_input(event: &PointerEvent, active: bool) -> Option<ChatUiRuntimeInput> {
    match event {
        PointerEvent::Down(press) if press.button == Some(PointerButton::Primary) => {
            let pos = press.state.logical_point();
            Some(ChatUiRuntimeInput::PointerPress {
                x: pos.x as f32,
                y: pos.y as f32,
                extend_selection: press.state.modifiers.contains(Modifiers::SHIFT),
            })
        }
        PointerEvent::Move(motion) if active => {
            let pos = motion.current.logical_point();
            Some(ChatUiRuntimeInput::PointerDrag {
                x: pos.x as f32,
                y: pos.y as f32,
            })
        }
        PointerEvent::Up(release) if active && release.button == Some(PointerButton::Primary) => {
            Some(ChatUiRuntimeInput::PointerRelease)
        }
        _ => None,
    }
}

fn composition_input(event: &ImeEvent) -> Option<ChatUiRuntimeInput> {
    match event {
        ImeEvent::Enabled => Some(composition(
            ChatUiRuntimeCompositionPhase::Start,
            String::new(),
            0,
        )),
        ImeEvent::Preedit { text, cursor } => Some(composition(
            ChatUiRuntimeCompositionPhase::Update,
            text.clone(),
            cursor.map_or(text.len(), |(_, end)| end),
        )),
        ImeEvent::Commit(text) => Some(ChatUiRuntimeInput::ImeCommit(text.clone())),
        ImeEvent::Disabled => Some(ChatUiRuntimeInput::ImeCancel),
        _ => None,
    }
}

pub(super) fn is_paste(event: &Event) -> bool {
    matches!(event, Event::Key(key) if key.state == KeyState::Down && primary(key)
        && matches!(&key.key, Key::Character(value) if value.eq_ignore_ascii_case("v")))
}

fn composition(
    phase: ChatUiRuntimeCompositionPhase,
    preedit: String,
    caret: usize,
) -> ChatUiRuntimeInput {
    ChatUiRuntimeInput::ImeComposition {
        phase,
        preedit,
        caret,
    }
}

fn key_input(event: &KeyEvent) -> Option<ChatUiRuntimeInput> {
    let text = match &event.key {
        Key::Character(text) => Some(text.as_str()),
        _ => None,
    };
    key_input_parts(
        &event.key,
        text,
        event.modifiers.contains(Modifiers::SHIFT),
        primary(event),
        event.repeat,
    )
}

fn primary(event: &KeyEvent) -> bool {
    event
        .modifiers
        .intersects(Modifiers::CONTROL | Modifiers::META)
        && !event.modifiers.contains(Modifiers::ALT_GRAPH)
}

pub(super) fn key_input_parts(
    key: &Key,
    text: Option<&str>,
    shift: bool,
    command: bool,
    repeat: bool,
) -> Option<ChatUiRuntimeInput> {
    if repeat && command && matches!(key, Key::Named(NamedKey::Enter)) {
        return None;
    }
    let key = match key {
        Key::Named(NamedKey::Enter) => Some(ChatUiRuntimeKey::Enter { shift, command }),
        Key::Named(NamedKey::Backspace) => Some(ChatUiRuntimeKey::Backspace),
        Key::Named(NamedKey::Delete) => Some(ChatUiRuntimeKey::Delete),
        Key::Named(NamedKey::ArrowLeft) => Some(ChatUiRuntimeKey::ArrowLeft),
        Key::Named(NamedKey::ArrowRight) => Some(ChatUiRuntimeKey::ArrowRight),
        Key::Named(NamedKey::Home) => Some(ChatUiRuntimeKey::Home),
        Key::Named(NamedKey::End) => Some(ChatUiRuntimeKey::End),
        Key::Character(value) if command && value.eq_ignore_ascii_case("c") => {
            return Some(ChatUiRuntimeInput::ClipboardCopy);
        }
        Key::Character(value) if command && value.eq_ignore_ascii_case("x") => {
            return Some(ChatUiRuntimeInput::ClipboardCut);
        }
        Key::Character(value) if command && value.eq_ignore_ascii_case("a") => {
            Some(ChatUiRuntimeKey::CommandA)
        }
        Key::Character(_) if !command => {
            return text.map(|value| ChatUiRuntimeInput::Text(value.to_string()));
        }
        _ => None,
    };
    key.map(ChatUiRuntimeInput::Key)
}
