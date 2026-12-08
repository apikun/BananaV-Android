//! Android: a text edit's keys, on a bar over everything, while a text
//! edit has the keys. The phone's keyboard does not send the Backspace
//! and Enter keys any more (since apps target Android 9, the framework
//! hands them to the keyboard's own text connection, and a program with
//! none — a NativeActivity — hears nothing of them; the keyboard's
//! letters still come as key events, which is why typing works and
//! deleting does not). The bar asks egui for the keys itself: every
//! field edits as it does on a computer.

use crate::egui::{self, Color32, Rect, Sense, Stroke, pos2, vec2};
use crate::icons;
use crate::theme;

/// A key the bar asks for: which, and when to repeat it next, while it
/// is held.
#[derive(Debug, Clone, Copy, PartialEq)]
enum BarKey {
    Backspace,
    Delete,
    Left,
    Right,
    Enter,
}

impl From<BarKey> for egui::Key {
    fn from(key: BarKey) -> egui::Key {
        match key {
            BarKey::Backspace => egui::Key::Backspace,
            BarKey::Delete => egui::Key::Delete,
            BarKey::Left => egui::Key::ArrowLeft,
            BarKey::Right => egui::Key::ArrowRight,
            BarKey::Enter => egui::Key::Enter,
        }
    }
}

/// How long a hold waits before it repeats, and how fast it repeats.
const HOLD_DELAY: f64 = 0.35;
const HOLD_REPEAT: f64 = 0.08;

/// A button's side.
const SIDE: f32 = 34.0;

#[derive(Debug, Default)]
pub struct TextEditBar {
    /// The keys asked for: pressed into egui on the next frame's start
    /// (the bar draws after the fields, and egui's events are read where
    /// a widget shows).
    pending: Vec<BarKey>,
    /// A key held down: which, and when it repeats next.
    held: Option<(BarKey, f64)>,
}

impl TextEditBar {
    /// The keys asked for last frame, into egui's events: the field with
    /// the keys reads them where it shows.
    pub fn press_pending(&mut self, ctx: &egui::Context) {
        let pending = std::mem::take(&mut self.pending);
        for key in pending {
            ctx.input_mut(|i| {
                i.events.push(egui::Event::Key {
                    key: key.into(),
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
            });
        }
    }

    /// The bar, while a text edit has the keys (Android only).
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if !cfg!(target_os = "android") {
            return;
        }
        let ctx = ui.ctx();
        if !ctx.egui_wants_keyboard_input() {
            self.held = None;
            return;
        }
        egui::Area::new(egui::Id::new("text-edit-bar"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, vec2(0.0, 36.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::panel_dark())
                    .stroke(Stroke::new(1.0, theme::panel()))
                    .inner_margin(egui::Margin::same(4))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        ui.horizontal(|ui| {
                            for (key, name) in [
                                (BarKey::Backspace, "Backspace"),
                                (BarKey::Left, "Cursor left"),
                                (BarKey::Right, "Cursor right"),
                                (BarKey::Delete, "Delete"),
                                (BarKey::Enter, "Enter"),
                            ] {
                                self.button(ui, key, name);
                            }
                        });
                    });
            });
    }

    /// One key's button: a tap presses it, a hold repeats it.
    fn button(&mut self, ui: &mut egui::Ui, key: BarKey, name: &str) {
        let (rect, resp) = ui.allocate_exact_size(vec2(SIDE, SIDE), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
        let lit = resp.hovered() || resp.is_pointer_button_down_on();
        if lit {
            ui.painter().rect_filled(rect, 4.0, theme::hover());
        }
        paint_glyph(ui.painter(), rect, key, {
            if lit {
                theme::text_strong()
            } else {
                theme::text()
            }
        });
        let now = ui.input(|i| i.time);
        if resp.clicked() {
            self.pending.push(key);
            self.held = Some((key, now + HOLD_DELAY));
        } else if resp.is_pointer_button_down_on() {
            if let Some((held, next)) = &mut self.held
                && *held == key
                && now >= *next
            {
                self.pending.push(key);
                *next = now + HOLD_REPEAT;
            }
        } else if self.held.is_some_and(|(held, _)| held == key) {
            self.held = None;
        }
    }
}

/// The key's glyph, drawn (the interface's fonts have none of these).
fn paint_glyph(painter: &egui::Painter, rect: Rect, key: BarKey, color: Color32) {
    let c = rect.center();
    let stroke = Stroke::new(1.6, color);
    match key {
        // The tag with its ×.
        BarKey::Backspace => {
            let pts = vec![
                pos2(c.x + 9.0, c.y - 6.0),
                pos2(c.x + 9.0, c.y + 6.0),
                pos2(c.x - 5.0, c.y + 6.0),
                pos2(c.x - 10.0, c.y),
                pos2(c.x - 5.0, c.y - 6.0),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            let m = pos2(c.x + 2.0, c.y);
            for (a, b) in [
                (pos2(m.x - 3.0, m.y - 3.0), pos2(m.x + 3.0, m.y + 3.0)),
                (pos2(m.x - 3.0, m.y + 3.0), pos2(m.x + 3.0, m.y - 3.0)),
            ] {
                painter.line_segment([a, b], Stroke::new(1.3, theme::panel_dark()));
            }
        }
        // The ×, in the box the icons' Delete draws.
        BarKey::Delete => icons::paint(painter, rect.shrink(6.0), icons::Icon::Delete, color),
        BarKey::Left | BarKey::Right => {
            let (a, b) = if key == BarKey::Left {
                (-1.0, 1.0)
            } else {
                (1.0, -1.0)
            };
            let pts = vec![
                pos2(c.x + a * 5.0, c.y - 6.0),
                pos2(c.x + b * 5.0, c.y),
                pos2(c.x + a * 5.0, c.y + 6.0),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        // The bent arrow: down and back, with its head at the left.
        BarKey::Enter => {
            let a = pos2(c.x + 6.0, c.y - 6.0);
            let b = pos2(c.x + 6.0, c.y + 6.0);
            let d = pos2(c.x - 5.0, c.y + 6.0);
            painter.line_segment([a, b], stroke);
            painter.line_segment([b, d], stroke);
            let pts = vec![pos2(d.x + 4.0, d.y - 4.0), pos2(d.x + 4.0, d.y + 4.0), d];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
    }
}
