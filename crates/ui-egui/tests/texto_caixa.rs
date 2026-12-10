//! The Text box of Titles & Text, read from the interface (no graphics
//! card needed): a text in a font family without letters (Android's
//! AndroidClock: its digits and its colon) is still in the box and still
//! drawn there. Run with:
//! `cargo test -p bv-ui-egui --test texto_caixa -- --nocapture`

#![allow(clippy::print_stdout)]

use std::path::Path;
use std::sync::OnceLock;

use bv_ui_egui::{BananaApp, Language, apply_theme, egui, set_language};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

/// The family of `tests/fonts/AndroidClock.ttf` (Android's, with its
/// digits and its colon only).
const CLOCK: &str = "AndroidClock";

/// Has BananaV look for the computer's fonts in `tests/fonts` too, once
/// for the process (so before its font list is first asked for).
fn digits_only_font() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        bv_engine::plugins::add_font_folder(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts"),
        );
    });
}

fn harness(app: BananaApp) -> Harness<'static, BananaApp> {
    Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_pixels_per_point(1.0)
        .build_ui_state(
            |ui, app: &mut BananaApp| {
                apply_theme(ui.ctx());
                app.frame(ui);
            },
            app,
        )
}

fn settle(h: &mut Harness<'_, BananaApp>) {
    for _ in 0..25 {
        h.step();
    }
}

/// The page's box: the widest multi-line text input on the screen.
fn page<'a>(h: &'a Harness<'a, BananaApp>) -> Option<egui_kittest::Node<'a>> {
    h.query_all_by_role(egui::accesskit::Role::MultilineTextInput)
        .into_iter()
        .find(|n| n.rect().width() > 300.0)
}

/// The page's letters drawn last frame (their triangles): its text is
/// the largest on the screen (48 points: 64 pixels), so the window's other
/// texts are not counted.
fn drawn(h: &Harness<'_, BananaApp>, box_rect: egui::Rect) -> usize {
    let page_text = |t: &egui::epaint::TextShape| {
        box_rect.contains(t.pos)
            && t.galley
                .rows
                .iter()
                .any(|r| r.glyphs.iter().any(|g| g.line_height > 30.0))
    };
    h.output()
        .shapes
        .iter()
        .filter(|c| c.clip_rect.intersects(box_rect))
        .filter_map(|c| match &c.shape {
            egui::epaint::Shape::Text(t) if page_text(t) => Some(
                t.galley
                    .rows
                    .iter()
                    .map(|r| r.visuals.mesh.indices.len() / 3)
                    .sum::<usize>(),
            ),
            _ => None,
        })
        .sum()
}

#[test]
fn the_text_box_shows_text_in_a_font_without_letters() {
    digits_only_font();
    let mut app = BananaApp::new(egui::Context::default());
    app.welcome_for_review("closed");
    app.fx_packages_for_review();
    set_language(Language::English);
    app.load_demo();
    app.titles_effect_for_review(CLOCK, "text");
    let mut h = harness(app);
    settle(&mut h);

    // The box holds the text, and its letters are drawn: the family it
    // shows (AndroidClock) has none, so the interface's other faces give
    // them, as the preview does.
    let box_rect = page(&h).expect("the page's box").rect();
    let held = page(&h).and_then(|n| n.value());
    let letters = drawn(&h, box_rect);
    println!("the box at {box_rect:?} holds {held:?} and draws {letters} triangles of letters");
    assert_eq!(held.as_deref(), Some("text"));
    assert!(letters > 0, "the box holds {held:?} but draws no letter");

    // Typed into, it keeps what was there and shows it.
    page(&h).expect("the page's box").focus();
    h.step();
    page(&h).expect("the page's box").type_text(" more");
    settle(&mut h);
    let box_rect = page(&h).expect("the page's box").rect();
    let held = page(&h).and_then(|n| n.value());
    let letters = drawn(&h, box_rect);
    println!("after typing: {held:?}, {letters} triangles");
    assert_eq!(held.as_deref(), Some("text more"));
    assert!(letters > 0, "the box holds {held:?} but draws no letter");
    assert!(
        h.state()
            .titles_params_for_review()
            .iter()
            .any(|p| p.contains("text = Text(\"text more\")")),
        "{}",
        h.state().titles_params_for_review().join("\n")
    );
}
