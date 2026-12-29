use floem::{
    event::{Event, FocusEvent, ImeEvent, WindowEvent},
    ui_events::keyboard::{Key, KeyState, KeyboardEvent, Modifiers, NamedKey},
};
use katana_chat_ui::kuc::{ChatUiRuntimeInput as Input, ChatUiRuntimeKey};

use super::super::events::{event_input, is_paste};

fn press(key: Key, modifiers: Modifiers) -> Event {
    key_event(key, modifiers, KeyState::Down)
}

fn key_event(key: Key, modifiers: Modifiers, state: KeyState) -> Event {
    Event::Key(
        KeyboardEvent {
            key,
            modifiers,
            state,
            ..Default::default()
        }
        .into(),
    )
}

#[test]
fn releasing_a_key_does_not_repeat_text_or_submit() {
    for (key, modifiers, expected) in [
        (
            Key::Character("v".into()),
            Modifiers::empty(),
            Input::Text("v".into()),
        ),
        (
            Key::Named(NamedKey::Enter),
            Modifiers::CONTROL,
            Input::Key(ChatUiRuntimeKey::Enter {
                shift: false,
                command: true,
            }),
        ),
    ] {
        let down = press(key.clone(), modifiers);
        let up = key_event(key, modifiers, KeyState::Up);
        assert_eq!(event_input(&down, false), Some(expected));
        assert_eq!(event_input(&up, false), None);
        assert!(!is_paste(&up));
    }
}

#[test]
fn control_notification_does_not_turn_an_unmodified_letter_into_paste() {
    let control = press(Key::Named(NamedKey::Control), Modifiers::CONTROL);
    let letter = press(Key::Character("v".into()), Modifiers::empty());
    for before in [
        control,
        Event::Focus(FocusEvent::Lost),
        Event::Window(WindowEvent::FocusLost),
        Event::Ime(ImeEvent::Commit("日".into())),
        Event::Ime(ImeEvent::Disabled),
    ] {
        assert!(!is_paste(&before));
        assert!(!is_paste(&letter));
        assert_eq!(event_input(&letter, false), Some(Input::Text("v".into())));
    }
}

#[test]
fn control_shortcuts_are_disjoint_from_alt_graph_input() {
    let letter = Key::Character("v".into());
    let paste = press(letter.clone(), Modifiers::CONTROL);
    assert!(is_paste(&paste));
    assert_eq!(event_input(&paste, false), None);
    let altgr = press(letter, Modifiers::ALT_GRAPH | Modifiers::CONTROL);
    assert!(!is_paste(&altgr));
    assert_eq!(event_input(&altgr, false), Some(Input::Text("v".into())));
    let copy = press(Key::Character("c".into()), Modifiers::META);
    assert_eq!(event_input(&copy, false), Some(Input::ClipboardCopy));
}

#[test]
fn a_surrounding_text_request_is_not_a_composition_or_commit() {
    let event = Event::Ime(ImeEvent::DeleteSurrounding {
        before_bytes: 3,
        after_bytes: 0,
    });
    assert_eq!(event_input(&event, false), None);
}
