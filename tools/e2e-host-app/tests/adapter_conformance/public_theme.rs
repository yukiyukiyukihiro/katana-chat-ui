use super::fixture::{STANDARD_HEIGHT, STANDARD_WIDTH, standard_surface};
use katana_chat_ui::kuc::{ChatUiRuntime, ChatUiRuntimeFrame, ChatUiRuntimeViewport};
use katana_ui_core::raster_host::{UiTreeHostActionHit, UiTreeNodeHit};
use katana_ui_core::render_model::{UiRect, UiTree};
use katana_ui_core::text_surface::{TextSurfaceFrameRecord, TextSurfaceLayout};
use katana_ui_core::theme::ThemeSnapshot;

fn render(theme: ThemeSnapshot) -> Result<ChatUiRuntimeFrame, String> {
    let surface = standard_surface()?;
    let mut runtime = ChatUiRuntime::new(theme, &surface).map_err(|e| e.to_string())?;
    runtime
        .render(
            &surface,
            ChatUiRuntimeViewport::new(STANDARD_WIDTH, STANDARD_HEIGHT, 1.0),
        )
        .map_err(|e| e.to_string())
}

#[test]
fn host_theme_and_frame_share_the_same_kuc_types() -> Result<(), String> {
    let light = render(ThemeSnapshot::light())?;
    let dark = render(ThemeSnapshot::dark())?;
    for frame in [&light, &dark] {
        // 利用側が直接参照する KUC と描画結果の型が分かれた場合はコンパイル時に検出する。
        let _: &UiTree = &frame.tree;
        let _: &[UiTreeNodeHit] = &frame.node_hits;
        let _: &[UiTreeHostActionHit] = &frame.action_hits;
        let bounds: &UiRect = &frame.composer.bounds;
        let _: &TextSurfaceLayout = &frame.composer.layout;
        let _: &TextSurfaceFrameRecord = &frame.composer.text_surface;
        assert!(bounds.width > 0 && bounds.height > 0);
        assert!(!frame.action_hits.is_empty());
    }
    assert!(light.rgba.pixels != dark.rgba.pixels);
    Ok(())
}
