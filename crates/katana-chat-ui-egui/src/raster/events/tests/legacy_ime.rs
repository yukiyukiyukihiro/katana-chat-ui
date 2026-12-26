use super::super::{Input, Phase, keyboard};
use eframe::egui;

#[test]
fn obsolete_ime_lifecycle_notifications_are_not_editing_input() -> serde_json::Result<()> {
    for wire in [r#""Enabled""#, r#""Disabled""#] {
        let event = serde_json::from_str::<egui::ImeEvent>(wire)?;
        assert_eq!(serde_json::to_string(&event)?, wire);
        assert_eq!(keyboard(egui::Event::Ime(event)), None);
    }
    Ok(())
}

#[test]
fn legacy_lifecycle_preserves_japanese_composition_and_regular_text() -> serde_json::Result<()> {
    let wires = [
        r#""Enabled""#,
        r#"{"Preedit":{"text":"日本語","active_range_chars":{"start":1,"end":2}}}"#,
        r#"{"Commit":"日本語"}"#,
        r#""Disabled""#,
    ];
    for (wire, expected) in wires.into_iter().zip(expected_composition()) {
        let event = serde_json::from_str::<egui::ImeEvent>(wire)?;
        assert_eq!(keyboard(egui::Event::Ime(event)), expected);
    }
    assert_eq!(
        keyboard(egui::Event::Text("a😀".to_string())),
        Some(Input::Text("a😀".to_string()))
    );
    Ok(())
}

fn expected_composition() -> [Option<Input>; 4] {
    [
        None,
        Some(Input::ImeComposition {
            phase: Phase::Update,
            preedit: "日本語".to_string(),
            caret: "日本".len(),
        }),
        Some(Input::ImeCommit("日本語".to_string())),
        None,
    ]
}
