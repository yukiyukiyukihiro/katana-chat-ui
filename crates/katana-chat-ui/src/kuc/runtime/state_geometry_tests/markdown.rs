use super::{
    ChatSession, ChatUiRuntime, ChatUiRuntimeFrame, ChatUiRuntimeViewport, ChatUiSurface,
    ColorToken, LINK_TARGET, ThemeSnapshot, WIDTH, changed_pixel_bounds,
};

#[test]
fn production_markdown_arabic_link_underline_pixels_match_runtime_frame_hit()
-> Result<(), Box<dyn std::error::Error>> {
    assert_production_markdown_geometry()
}

fn assert_production_markdown_geometry() -> Result<(), Box<dyn std::error::Error>> {
    let default_theme = ThemeSnapshot::dark();
    let (linked_frame, plain_frame) = production_frame_pair_with_theme(default_theme)?;
    let default_pixel_bounds = production_frame_evidence(&linked_frame, &plain_frame);
    let default_hit = frame_link_hit(&linked_frame)?;
    assert!(frame_link_hit(&plain_frame).is_err());
    let (default_min_x, default_min_y, default_max_x, default_max_y) = default_pixel_bounds
        .ok_or("default linked Markdown must render visible glyph and underline pixels")?;
    assert!(default_max_y > default_min_y);
    assert!(default_max_x >= default_min_x);
    assert_monochrome_underline_geometry(default_hit.rect)?;
    Ok(())
}

fn assert_monochrome_underline_geometry(
    default_hit: katana_ui_core::raster_host::UiTreeHitRect,
) -> Result<(), Box<dyn std::error::Error>> {
    let (linked_frame, plain_frame) =
        production_frame_pair_with_theme(theme_with_link_color_matching_text()?)?;
    let bounds = production_frame_evidence(&linked_frame, &plain_frame);
    let hit = frame_link_hit(&linked_frame)?;
    assert!(frame_link_hit(&plain_frame).is_err());
    assert_eq!(default_hit, hit.rect);
    let (min_x, min_y, max_x, max_y) =
        bounds.ok_or("monochrome linked Markdown must retain an underline delta")?;
    assert_eq!(hit.rect.x, min_x);
    assert_eq!(
        hit.rect.width,
        max_x.saturating_sub(min_x).saturating_add(1)
    );
    assert_eq!(1, max_y.saturating_sub(min_y).saturating_add(1));
    Ok(())
}

fn production_frame_pair_with_theme(
    theme: ThemeSnapshot,
) -> Result<(ChatUiRuntimeFrame, ChatUiRuntimeFrame), Box<dyn std::error::Error>> {
    let linked_surface = markdown_surface("س[ل](https://example.test/arabic-middle-fragment)ا`x`")?;
    let plain_surface = markdown_surface("سلا`x`")?;
    const VIEWPORT_WIDTH: u32 = 640;
    const VIEWPORT_HEIGHT: u32 = 480;
    let viewport = ChatUiRuntimeViewport::new(VIEWPORT_WIDTH, VIEWPORT_HEIGHT, 1.0);
    let mut linked_runtime = ChatUiRuntime::new(theme.clone(), &linked_surface)?;
    let mut plain_runtime = ChatUiRuntime::new(theme, &plain_surface)?;
    let linked_frame = linked_runtime.render(&linked_surface, viewport)?;
    let plain_frame = plain_runtime.render(&plain_surface, viewport)?;
    Ok((linked_frame, plain_frame))
}

fn theme_with_link_color_matching_text() -> Result<ThemeSnapshot, Box<dyn std::error::Error>> {
    let mut theme = ThemeSnapshot::dark();
    let text = theme
        .color("text")
        .ok_or("dark theme is missing required text color")?;
    /* WHY: リンク色だけを本文色へ揃え、同じ実Markdown経路の差分を下線へ限定する。 */
    theme.colors.push(ColorToken {
        name: "link".to_owned(),
        rgba: text,
    });
    let link = theme
        .color("link")
        .ok_or("monochrome theme is missing required link color")?;
    assert_eq!(text, link);
    Ok(theme)
}

fn production_frame_evidence(
    linked_frame: &ChatUiRuntimeFrame,
    plain_frame: &ChatUiRuntimeFrame,
) -> Option<(usize, usize, usize, usize)> {
    changed_pixel_bounds(&plain_frame.rgba.pixels, &linked_frame.rgba.pixels, WIDTH)
}

fn frame_link_hit(
    frame: &ChatUiRuntimeFrame,
) -> Result<&katana_ui_core::raster_host::UiTreeHostActionHit, Box<dyn std::error::Error>> {
    frame
        .action_hits
        .iter()
        .find(|hit| hit.action.payload == LINK_TARGET)
        .ok_or_else(|| "ChatUiRuntime frame has no link hit".into())
}

fn markdown_surface(body: &str) -> Result<ChatUiSurface, Box<dyn std::error::Error>> {
    let mut session = ChatSession::new();
    session.set_provider_configured("Claude Code");
    session.start_assistant_stream(body.to_owned())?;
    Ok(ChatUiSurface::from_render_model(&session.render_model()))
}
