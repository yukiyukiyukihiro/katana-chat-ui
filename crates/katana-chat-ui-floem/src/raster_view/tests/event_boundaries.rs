use super::super::events::{event_input, is_paste, key_input_parts};
use floem::{
    event::{Event, KeyEvent},
    ui_events::keyboard::{Key, KeyState, KeyboardEvent, Modifiers, NamedKey},
    ui_events::pointer::{
        PointerButton, PointerButtonEvent, PointerEvent, PointerState, PointerUpdate,
    },
};
use katana_chat_ui::kuc::{ChatUiRuntimeInput as Input, ChatUiRuntimeKey as RuntimeKey};

#[test]
fn pointer_capture_only_drags_and_releases_the_active_primary_pointer() {
    let primary = pointer_button(3.5, 4.5, PointerButton::Primary, Modifiers::SHIFT);
    assert_eq!(
        event_input(&Event::Pointer(PointerEvent::Down(primary.clone())), false),
        Some(Input::PointerPress {
            x: 3.5,
            y: 4.5,
            extend_selection: true
        })
    );
    assert_eq!(
        event_input(&Event::Pointer(PointerEvent::Up(primary.clone())), false),
        None
    );
    assert_eq!(
        event_input(&Event::Pointer(PointerEvent::Up(primary.clone())), true),
        Some(Input::PointerRelease)
    );
    let secondary = pointer_button(3.5, 4.5, PointerButton::Secondary, Modifiers::SHIFT);
    assert_eq!(
        event_input(&Event::Pointer(PointerEvent::Down(secondary)), true),
        None
    );
}

#[test]
fn editing_keys_and_shortcuts_map_without_inserting_shortcut_text() {
    for (key, expected) in [
        ("C", Input::ClipboardCopy),
        ("X", Input::ClipboardCut),
        ("A", Input::Key(RuntimeKey::CommandA)),
    ] {
        assert_eq!(
            key_input_parts(&Key::Character(key.into()), Some(key), false, true, false),
            Some(expected)
        );
    }
    assert_eq!(
        key_input_parts(
            &Key::Character("字".into()),
            Some("字"),
            false,
            false,
            false
        ),
        Some(Input::Text("字".into()))
    );
    assert_eq!(
        key_input_parts(&Key::Character("x".into()), None, false, false, false),
        None
    );
    assert_eq!(
        key_input_parts(&Key::Named(NamedKey::Escape), None, false, false, false),
        None
    );
}

#[test]
fn ordinary_v_remains_text_without_primary_modifier() {
    assert_eq!(
        key_input_parts(&Key::Character("v".into()), Some("v"), false, false, false),
        Some(Input::Text("v".into()))
    );
}

#[test]
fn control_and_meta_v_are_paste_shortcuts() {
    for modifiers in [Modifiers::CONTROL, Modifiers::META] {
        assert!(is_paste(&key_event("v", modifiers, KeyState::Down)));
    }
}

#[test]
fn plain_v_non_v_altgr_and_keyup_are_not_paste_shortcuts() {
    for (key, modifiers, state) in [
        ("v", Modifiers::empty(), KeyState::Down),
        ("x", Modifiers::CONTROL, KeyState::Down),
        ("v", Modifiers::ALT_GRAPH, KeyState::Down),
        ("v", Modifiers::CONTROL, KeyState::Up),
    ] {
        assert!(!is_paste(&key_event(key, modifiers, state)));
    }
}

#[test]
fn enabling_native_ime_starts_an_empty_composition_before_preedit() {
    assert_eq!(
        event_input(&Event::Ime(floem::event::ImeEvent::Enabled), false),
        Some(Input::ImeComposition {
            phase: katana_chat_ui::kuc::ChatUiRuntimeCompositionPhase::Start,
            preedit: String::new(),
            caret: 0,
        })
    );
}

#[test]
fn pointer_movement_requires_capture() {
    let movement = Event::Pointer(PointerEvent::Move(PointerUpdate {
        pointer: crate::raster_view::tests::mouse(),
        current: PointerState {
            position: floem::dpi::PhysicalPosition::new(3.5, 4.5),
            scale_factor: 1.0,
            ..Default::default()
        },
        coalesced: Vec::new(),
        predicted: Vec::new(),
    }));
    assert_eq!(event_input(&movement, false), None);
    assert_eq!(
        event_input(&movement, true),
        Some(Input::PointerDrag { x: 3.5, y: 4.5 })
    );
}

#[test]
fn disabling_ime_cancels_without_becoming_a_paste_shortcut() {
    assert_eq!(
        event_input(&Event::Ime(floem::event::ImeEvent::Disabled), false),
        Some(Input::ImeCancel)
    );
    assert!(!is_paste(&Event::Ime(floem::event::ImeEvent::Disabled)));
}

fn pointer_button(
    x: f64,
    y: f64,
    button: PointerButton,
    modifiers: Modifiers,
) -> PointerButtonEvent {
    PointerButtonEvent {
        button: Some(button),
        pointer: crate::raster_view::tests::mouse(),
        state: PointerState {
            position: floem::dpi::PhysicalPosition::new(x, y),
            modifiers,
            count: 1,
            scale_factor: 1.0,
            ..Default::default()
        },
    }
}

fn key_event(key: &str, modifiers: Modifiers, state: KeyState) -> Event {
    Event::Key(KeyEvent::from(KeyboardEvent {
        key: Key::Character(key.into()),
        modifiers,
        state,
        ..Default::default()
    }))
}

#[test]
fn navigation_keys_keep_their_runtime_editing_semantics() {
    let cases = [
        (NamedKey::Backspace, RuntimeKey::Backspace),
        (NamedKey::Delete, RuntimeKey::Delete),
        (NamedKey::ArrowLeft, RuntimeKey::ArrowLeft),
        (NamedKey::ArrowRight, RuntimeKey::ArrowRight),
        (NamedKey::Home, RuntimeKey::Home),
        (NamedKey::End, RuntimeKey::End),
    ];
    for (key, expected) in cases {
        assert_eq!(
            key_input_parts(&Key::Named(key), None, false, false, false),
            Some(Input::Key(expected))
        );
    }
}
