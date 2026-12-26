use super::super::types::{ChatUiRuntimeFrame, ChatUiRuntimeViewport};
use super::ChatUiRuntime;
use crate::{ChatSession, ChatUiSurface};
use katana_ui_core::atom::Text;
use katana_ui_core::raster_host::{Canvas, UiTreeRenderArea};
use katana_ui_core::render_model::{UiNode, UiTextSpan, UiTextSpanStyle, UiTextWrapMode};
use katana_ui_core::theme::{ColorToken, ThemeSnapshot};

const WIDTH: usize = 640;
const HEIGHT: usize = 96;
const BACKGROUND: u32 = 0x151515;
const LINK_TARGET: &str = "https://example.test/arabic-middle-fragment";

struct StandaloneFixture {
    runtime: ChatUiRuntime,
    area: UiTreeRenderArea,
    underlined: UiNode,
    plain: UiNode,
    linked: UiNode,
}

#[test]
fn bidi_middle_fragment_underline_pixels_match_viewport_link_hit_geometry()
-> Result<(), Box<dyn std::error::Error>> {
    assert_standalone_fragment_geometry()
}

fn assert_standalone_fragment_geometry() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = standalone_fixture()?;
    let (min_x, min_y, max_x, max_y) = render_underline_delta(
        &fixture.runtime,
        fixture.area,
        &fixture.underlined,
        &fixture.plain,
    )?;
    let link_hit = viewport_link_hit(&fixture.runtime, &fixture.linked, fixture.area)?;

    assert_eq!(link_hit.rect.x, min_x);
    assert_eq!(
        link_hit.rect.width,
        max_x.saturating_sub(min_x).saturating_add(1)
    );
    assert_eq!(1, max_y.saturating_sub(min_y).saturating_add(1));
    assert!(link_hit.rect.height > 0);
    Ok(())
}

fn standalone_fixture() -> Result<StandaloneFixture, Box<dyn std::error::Error>> {
    let mut session = ChatSession::new();
    session.set_provider_configured("Claude Code");
    let surface = ChatUiSurface::from_render_model(&session.render_model());
    let runtime = ChatUiRuntime::new(ThemeSnapshot::dark(), &surface)?;
    let area = UiTreeRenderArea {
        x: 0,
        y: 0,
        width: WIDTH,
        height: HEIGHT,
        scroll_y: 0.0,
    };
    Ok(StandaloneFixture {
        runtime,
        area,
        underlined: bidi_fragment_node(true, ""),
        plain: bidi_fragment_node(false, ""),
        linked: bidi_fragment_node(false, LINK_TARGET),
    })
}

fn render_underline_delta(
    runtime: &ChatUiRuntime,
    area: UiTreeRenderArea,
    underlined: &UiNode,
    plain: &UiNode,
) -> Result<(usize, usize, usize, usize), Box<dyn std::error::Error>> {
    let mut underlined_canvas = Canvas::new(WIDTH, HEIGHT, BACKGROUND);
    let mut plain_canvas = Canvas::new(WIDTH, HEIGHT, BACKGROUND);
    runtime
        .renderer
        .render(&mut underlined_canvas, underlined, area);
    runtime.renderer.render(&mut plain_canvas, plain, area);
    changed_pixel_bounds(plain_canvas.pixels(), underlined_canvas.pixels(), WIDTH)
        .ok_or_else(|| "underlining the middle fragment must change rendered pixels".into())
}

fn viewport_link_hit(
    runtime: &ChatUiRuntime,
    linked: &UiNode,
    area: UiTreeRenderArea,
) -> Result<katana_ui_core::raster_host::UiTreeHostActionHit, Box<dyn std::error::Error>> {
    runtime
        .renderer
        .viewport_interaction_hit_rects(linked, area)
        .0
        .into_iter()
        .find(|hit| hit.action.payload == LINK_TARGET)
        .ok_or_else(|| "middle-fragment viewport link hit was not produced".into())
}

fn bidi_fragment_node(underline: bool, link_target: &str) -> UiNode {
    Text::new("سلاx")
        .text_role("body")
        .wrap(UiTextWrapMode::Wrap)
        .text_spans(vec![
            UiTextSpan::plain("س"),
            UiTextSpan {
                text: "ل".to_owned(),
                style: UiTextSpanStyle {
                    underline,
                    ..UiTextSpanStyle::default()
                },
                link_target: link_target.to_owned(),
            },
            UiTextSpan::plain("ا"),
            UiTextSpan {
                text: "x".to_owned(),
                style: UiTextSpanStyle {
                    inline_code: true,
                    monospace: true,
                    ..UiTextSpanStyle::default()
                },
                link_target: String::new(),
            },
        ])
        .into()
}

fn changed_pixel_bounds(
    before: &[u32],
    after: &[u32],
    width: usize,
) -> Option<(usize, usize, usize, usize)> {
    let mut bounds: Option<(usize, usize, usize, usize)> = None;
    for (index, (before_pixel, after_pixel)) in before.iter().zip(after).enumerate() {
        if before_pixel == after_pixel {
            continue;
        }
        let x = index % width;
        let y = index / width;
        bounds = Some(match bounds {
            Some((min_x, min_y, max_x, max_y)) => {
                (min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y))
            }
            None => (x, y, x, y),
        });
    }
    bounds
}
#[path = "state_geometry_tests/markdown.rs"]
mod markdown;
