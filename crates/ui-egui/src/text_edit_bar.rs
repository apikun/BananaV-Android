//! Android: a text edit's keys, on a keyboard of the program's own, over
//! everything, while a text edit has the keys. The phone's keyboard gives
//! a NativeActivity nothing: the letters it writes go through the
//! system's text connection, and a NativeActivity has none (the letters
//! arrive as key events on some keyboards alone, and the Backspace and
//! Enter keys arrive on none — since apps target Android 9, the
//! framework hands them to the keyboard's own text connection). The
//! keyboard the program draws itself puts the letters in as text and
//! asks egui for the other keys: every field edits as it does on a
//! computer, whatever keyboard the phone keeps.

use crate::egui::{self, Color32, Rect, Sense, Stroke, pos2, vec2};
use crate::icons;
use crate::theme;

/// How long a hold waits before it repeats, and how fast it repeats.
const HOLD_DELAY: f64 = 0.35;
const HOLD_REPEAT: f64 = 0.08;

/// A key's height, the gap between the keys, and a key's widest: the
/// rows widen up to it on a wide screen and stay a finger's width on a
/// narrow one.
const SIDE: f32 = 36.0;
const GAP: f32 = 3.0;
const KEY_WIDE: f32 = 54.0;

/// A key: the letters and the marks go to the field as text, the others
/// as keys (as a computer's keyboard hands them to egui).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Key {
    Char(char),
    Backspace,
    Delete,
    Left,
    Right,
    Enter,
    Space,
    Shift,
    Page,
}

impl Key {
    /// The key asks for its press again while it is held (the cursor's
    /// and the eraser's keys do; the letters do not).
    fn repeats(self) -> bool {
        matches!(
            self,
            Key::Backspace | Key::Delete | Key::Left | Key::Right | Key::Space
        )
    }
}

/// The keyboard's two pages: the letters (with the digits above them),
/// and the marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Letters,
    Marks,
}

/// The keyboard's rows, page by page.
fn rows(page: Page) -> Vec<Vec<Key>> {
    fn row(s: &str) -> Vec<Key> {
        s.chars().map(Key::Char).collect()
    }
    match page {
        Page::Letters => vec![
            [row("1234567890"), vec![Key::Backspace]].concat(),
            [row("qwertyuiop"), vec![Key::Enter]].concat(),
            [row("asdfghjkl"), vec![Key::Char(';'), Key::Char('\'')]].concat(),
            [
                vec![Key::Shift],
                row("zxcvbnm"),
                vec![Key::Left, Key::Right],
            ]
            .concat(),
            vec![Key::Page, Key::Space, Key::Delete],
        ],
        Page::Marks => vec![
            [row("!@#$%^&*()"), vec![Key::Backspace]].concat(),
            [row("-_+=[]{}:;"), vec![Key::Enter]].concat(),
            [
                row("\"'`~\\|<>/"),
                vec![Key::Page, Key::Space, Key::Left, Key::Right],
            ]
            .concat(),
        ],
    }
}

/// A key held down: which, and when it repeats next.
#[derive(Debug)]
struct Held {
    key: Key,
    next: f64,
}

#[derive(Debug, Default)]
pub struct TextEditBar {
    /// The keys asked for: pressed into egui on the next frame's start
    /// (the keyboard draws after the fields, and egui's events are read
    /// where a widget shows).
    pending: Vec<egui::Event>,
    /// A key held down: which, and when it repeats next.
    held: Option<Held>,
    /// The next letter comes in its capital (one tap of Shift's).
    shift: bool,
    /// The page the rows show.
    page: Page,
}

impl TextEditBar {
    /// The keys asked for last frame, into egui's events: the field with
    /// the keys reads them where it shows.
    pub fn press_pending(&mut self, ctx: &egui::Context) {
        let pending = std::mem::take(&mut self.pending);
        for event in pending {
            ctx.input_mut(|i| i.events.push(event));
        }
    }

    /// The keyboard, while a text edit has the keys (Android only).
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
            .anchor(egui::Align2::CENTER_BOTTOM, vec2(0.0, -6.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(theme::panel_dark())
                    .stroke(Stroke::new(1.0, theme::panel()))
                    .inner_margin(egui::Margin::same(5))
                    .show(ui, |ui| {
                        // The keys' width from the SCREEN's, never from
                        // the keyboard's room: the room here is the
                        // keyboard's width of the frame before, and a
                        // keyboard sized from it would take itself in —
                        // a little narrower every frame, gone in a
                        // second (the users').
                        let screen = ctx.viewport_rect().width();
                        let cell = ((screen - 16.0) / 11.0 - GAP).clamp(26.0, KEY_WIDE);
                        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                        for row in rows(self.page) {
                            ui.horizontal(|ui| {
                                for key in row {
                                    self.button(ui, key, cell);
                                }
                            });
                        }
                    });
            });
    }

    /// One key's button: a tap presses it, a hold repeats it. The space
    /// and the page's toggle take the room a row of cells leaves: the
    /// space is five of them, the toggle two.
    fn button(&mut self, ui: &mut egui::Ui, key: Key, cell: f32) {
        let cells = match key {
            Key::Space => 5.0,
            Key::Page => 2.0,
            _ => 1.0,
        };
        let w = cells * cell + (cells - 1.0) * GAP;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, SIDE), Sense::click());
        let name = match key {
            Key::Char(c) => format!("'{}'", c.escape_default()),
            Key::Space => "Space".to_string(),
            Key::Backspace => "Backspace".to_string(),
            Key::Delete => "Delete".to_string(),
            Key::Left => "Cursor left".to_string(),
            Key::Right => "Cursor right".to_string(),
            Key::Enter => "Enter".to_string(),
            Key::Shift => "Shift".to_string(),
            Key::Page => "The other keys".to_string(),
        };
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name.clone())
        });
        let lit = resp.hovered() || resp.is_pointer_button_down_on();
        if lit {
            ui.painter().rect_filled(rect, 4.0, theme::hover());
        }
        let color = if lit {
            theme::text_strong()
        } else {
            theme::text()
        };
        self.paint(ui.painter(), rect, key, color);
        let now = ui.input(|i| i.time);
        if resp.clicked() {
            self.press(key);
            if key.repeats() {
                self.held = Some(Held {
                    key,
                    next: now + HOLD_DELAY,
                });
            }
        } else if resp.is_pointer_button_down_on() {
            let repeat = matches!(
                self.held.as_ref(),
                Some(h) if h.key == key && now >= h.next
            );
            if repeat {
                self.press(key);
                if let Some(held) = &mut self.held {
                    held.next = now + HOLD_REPEAT;
                }
            }
        } else if self.held.as_ref().is_some_and(|h| h.key == key) {
            self.held = None;
        }
    }

    /// The key's press, into the next frame's events.
    fn press(&mut self, key: Key) {
        match key {
            Key::Char(c) => {
                let c = if self.shift {
                    self.shift = false;
                    c.to_ascii_uppercase()
                } else {
                    c
                };
                self.pending.push(egui::Event::Text(c.to_string()));
            }
            Key::Space => self.pending.push(egui::Event::Text(" ".into())),
            Key::Backspace | Key::Delete | Key::Left | Key::Right | Key::Enter => {
                self.pending.push(egui::Event::Key {
                    key: match key {
                        Key::Backspace => egui::Key::Backspace,
                        Key::Delete => egui::Key::Delete,
                        Key::Left => egui::Key::ArrowLeft,
                        Key::Right => egui::Key::ArrowRight,
                        _ => egui::Key::Enter,
                    },
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            Key::Shift => self.shift = !self.shift,
            Key::Page => {
                self.page = match self.page {
                    Page::Letters => Page::Marks,
                    Page::Marks => Page::Letters,
                };
            }
        }
    }

    /// The key's face, drawn (the interface's fonts have none of these).
    fn paint(&self, painter: &egui::Painter, rect: Rect, key: Key, color: Color32) {
        let c = rect.center();
        let stroke = Stroke::new(1.6, color);
        match key {
            Key::Char(ch) => {
                let s = if self.shift {
                    ch.to_ascii_uppercase().to_string()
                } else {
                    ch.to_string()
                };
                painter.rect_filled(rect, 4.0, theme::panel());
                painter.text(
                    c,
                    egui::Align2::CENTER_CENTER,
                    s,
                    egui::FontId::proportional(16.0),
                    color,
                );
            }
            // The tag with its ×.
            Key::Backspace => {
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
            Key::Delete => icons::paint(painter, rect.shrink(6.0), icons::Icon::Delete, color),
            Key::Left | Key::Right => {
                let (a, b) = if key == Key::Left {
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
            Key::Enter => {
                let a = pos2(c.x + 6.0, c.y - 6.0);
                let b = pos2(c.x + 6.0, c.y + 6.0);
                let d = pos2(c.x - 5.0, c.y + 6.0);
                painter.line_segment([a, b], stroke);
                painter.line_segment([b, d], stroke);
                let pts = vec![pos2(d.x + 4.0, d.y - 4.0), pos2(d.x + 4.0, d.y + 4.0), d];
                painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            }
            // The arrow up, Shift's; filled while it waits for the letter
            // it lifts.
            Key::Shift => {
                let fill = if self.shift {
                    color
                } else {
                    Color32::TRANSPARENT
                };
                let pts = vec![
                    pos2(c.x, c.y - 8.0),
                    pos2(c.x + 8.0, c.y + 1.0),
                    pos2(c.x + 4.0, c.y + 1.0),
                    pos2(c.x + 4.0, c.y + 8.0),
                    pos2(c.x - 4.0, c.y + 8.0),
                    pos2(c.x - 4.0, c.y + 1.0),
                    pos2(c.x - 8.0, c.y + 1.0),
                ];
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    fill,
                    Stroke::new(1.6, color),
                ));
            }
            // The page's name, the one this tap takes the keys to.
            Key::Page => {
                let name = match self.page {
                    Page::Letters => "#+=",
                    Page::Marks => "ABC",
                };
                painter.rect_filled(rect, 4.0, theme::panel());
                painter.text(
                    c,
                    egui::Align2::CENTER_CENTER,
                    name,
                    egui::FontId::proportional(12.0),
                    color,
                );
            }
            Key::Space => {
                painter.rect_filled(rect, 4.0, theme::panel());
            }
        }
    }
}
