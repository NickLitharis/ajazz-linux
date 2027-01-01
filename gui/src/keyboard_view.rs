//! Draws the keyboard as it stands on the desk, with keys that can be clicked.

use std::sync::Arc;

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, Align2, Color32, CursorIcon, FontId, Galley, Id, Painter, Pos2, Rect, Role, Sense,
    Shadow, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, vec2,
};

use crate::models::Model;
use crate::text::pretty;
use crate::theme;

/// Each row's keys: name, label, and width in key units. An empty name is a gap.
/// The arrows are drawn, because the font has none.
pub const ROWS: [&[(&str, &str, f32)]; 6] = [
    &[
        ("esc", "Esc", 1.0),
        ("", "", 0.25),
        ("f1", "F1", 1.0),
        ("f2", "F2", 1.0),
        ("f3", "F3", 1.0),
        ("f4", "F4", 1.0),
        ("", "", 0.25),
        ("f5", "F5", 1.0),
        ("f6", "F6", 1.0),
        ("f7", "F7", 1.0),
        ("f8", "F8", 1.0),
        ("", "", 0.25),
        ("f9", "F9", 1.0),
        ("f10", "F10", 1.0),
        ("f11", "F11", 1.0),
        ("f12", "F12", 1.0),
        ("", "", 0.25),
        ("delete", "Del", 1.0),
    ],
    &[
        ("grave", "`", 1.0),
        ("1", "1", 1.0),
        ("2", "2", 1.0),
        ("3", "3", 1.0),
        ("4", "4", 1.0),
        ("5", "5", 1.0),
        ("6", "6", 1.0),
        ("7", "7", 1.0),
        ("8", "8", 1.0),
        ("9", "9", 1.0),
        ("0", "0", 1.0),
        ("minus", "-", 1.0),
        ("equal", "=", 1.0),
        ("backspace", "Backspace", 2.0),
        ("", "", 0.25),
        ("home", "Home", 1.0),
    ],
    &[
        ("tab", "Tab", 1.5),
        ("q", "Q", 1.0),
        ("w", "W", 1.0),
        ("e", "E", 1.0),
        ("r", "R", 1.0),
        ("t", "T", 1.0),
        ("y", "Y", 1.0),
        ("u", "U", 1.0),
        ("i", "I", 1.0),
        ("o", "O", 1.0),
        ("p", "P", 1.0),
        ("left-bracket", "[", 1.0),
        ("right-bracket", "]", 1.0),
        ("backslash", "\\", 1.5),
        ("", "", 0.25),
        ("page-up", "PgUp", 1.0),
    ],
    &[
        ("caps-lock", "Caps", 1.75),
        ("a", "A", 1.0),
        ("s", "S", 1.0),
        ("d", "D", 1.0),
        ("f", "F", 1.0),
        ("g", "G", 1.0),
        ("h", "H", 1.0),
        ("j", "J", 1.0),
        ("k", "K", 1.0),
        ("l", "L", 1.0),
        ("semicolon", ";", 1.0),
        ("quote", "'", 1.0),
        ("enter", "Enter", 2.25),
        ("", "", 0.25),
        ("page-down", "PgDn", 1.0),
    ],
    &[
        ("left-shift", "Shift", 2.25),
        ("z", "Z", 1.0),
        ("x", "X", 1.0),
        ("c", "C", 1.0),
        ("v", "V", 1.0),
        ("b", "B", 1.0),
        ("n", "N", 1.0),
        ("m", "M", 1.0),
        ("comma", ",", 1.0),
        ("period", ".", 1.0),
        ("slash", "/", 1.0),
        ("right-shift", "Shift", 1.75),
        ("", "", 0.15),
        ("up", "", 1.0),
    ],
    &[
        ("left-ctrl", "Ctrl", 1.25),
        ("left-win", "Win", 1.25),
        ("left-alt", "Alt", 1.25),
        ("space", "Space", 6.25),
        ("right-alt", "Alt", 1.0),
        ("fn", "Fn", 1.0),
        ("right-ctrl", "Ctrl", 1.0),
        ("", "", 0.15),
        ("left", "", 1.0),
        ("down", "", 1.0),
        ("right", "", 1.0),
    ],
];
const WIDTH: f32 = 16.25;
const HEIGHT: f32 = 6.32;
/// The corner of the knob's and the screen's place, which are as big as a key.
const KNOB: (f32, f32) = (15.25, 0.0);
const SCREEN: (f32, f32) = (15.25, 4.25);
/// The case around the keys, in pixels.
const EDGE: f32 = 14.0;

const WHITE: Color32 = Color32::from_rgb(0xFA, 0xFA, 0xFD);
const ICE: Color32 = Color32::from_rgb(0xC4, 0xDC, 0xE6);
/// Darkens the sides of the keycaps and the knob.
const SHADE: Color32 = Color32::from_rgb(0x4B, 0x47, 0x6B);
const SCREEN_OFF: Color32 = Color32::from_rgb(0x12, 0x13, 0x1E);
/// How much darker the keys look in a dark room. What is around them is darker still.
const DARK: f32 = 0.45;
/// Keys that were changed.
pub const VIOLET: Color32 = Color32::from_rgb(0x5A, 0x48, 0xD0);

/// Where an arrow key points.
fn arrow(name: &str) -> Option<Vec2> {
    Some(match name {
        "up" => vec2(0.0, -1.0),
        "down" => vec2(0.0, 1.0),
        "left" => vec2(-1.0, 0.0),
        "right" => vec2(1.0, 0.0),
        _ => return None,
    })
}

/// The top edge of a key in key units.
fn top(row: usize, name: &str) -> f32 {
    let space = if row > 0 { 0.2 } else { 0.0 };
    let lower = if arrow(name).is_some() { 0.12 } else { 0.0 };
    row as f32 + space + lower
}

/// Every key's name, label, corner and width in key units.
fn places() -> impl Iterator<Item = (&'static str, &'static str, (f32, f32), f32)> {
    ROWS.iter().enumerate().flat_map(|(row, names)| {
        let mut right = 0.0;
        names.iter().filter_map(move |&(name, label, width)| {
            let x = right;
            right += width;
            (!name.is_empty()).then(|| (name, label, (x, top(row, name)), width))
        })
    })
}

/// The case around the keys of a small keyboard, in key units.
const SMALL_EDGE: f32 = 0.35;

pub fn miniature_height(width: f32) -> f32 {
    width * (HEIGHT + 2.0 * SMALL_EDGE) / (WIDTH + 2.0 * SMALL_EDGE)
}

/// Draws a small keyboard without legends that fills `rect`.
pub fn miniature(painter: &Painter, model: &Model, rect: Rect) {
    let unit = rect.width() / (WIDTH + 2.0 * SMALL_EDGE);
    let origin = rect.min + Vec2::splat(SMALL_EDGE * unit);
    let place = |(x, y): (f32, f32), width: f32| {
        Rect::from_min_size(origin + vec2(x, y) * unit, vec2(width, 1.0) * unit)
    };
    painter.rect_filled(rect, 5.0, model.case);
    for (name, label, corner, width) in places() {
        let key = place(corner, width);
        painter.rect_filled(key, 2.0, model.gap);
        painter.rect_filled(key.shrink(0.7), 2.0, model.cap(name, label)[0]);
    }
    draw_knob(painter, model, 0.0, place(KNOB, 1.0));
    painter.rect_filled(place(SCREEN, 1.0).shrink(0.7), 2.0, SCREEN_OFF);
}

pub struct Look {
    /// The keycap's color, or the normal one.
    pub fill: Option<Color32>,
    /// A light shining around the key.
    pub light: Option<Color32>,
    /// A second, smaller line.
    pub note: String,
    /// The same in full, for when the pointer rests on the key.
    pub about: String,
    pub selected: bool,
    pub enabled: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            fill: None,
            light: None,
            note: String::new(),
            about: String::new(),
            selected: false,
            enabled: true,
        }
    }
}

#[derive(Default)]
pub struct Touched {
    pub clicked: Option<&'static str>,
    /// The key under the pointer while the button is down.
    pub pressed: Option<&'static str>,
    /// The little screen was clicked.
    pub screen: bool,
}

/// Splits a light into its color at full strength, and its strength from 0 to 1. Eyes see a
/// light of half the strength as far brighter than half.
fn split(light: Color32) -> (Color32, f32) {
    let [red, green, blue, _] = light.to_array();
    let most = red.max(green).max(blue).max(1);
    let full = |part: u8| (u16::from(part) * 255 / u16::from(most)) as u8;
    let color = Color32::from_rgb(full(red), full(green), full(blue));
    (color, (f32::from(most) / 255.0).sqrt())
}

/// Draws every key as `look` says for its name and its middle, from 0 at the left to 1.
/// In a `dark` room even white light stands out from a white keyboard.
pub fn show(ui: &mut Ui, model: &Model, dark: bool, look: impl Fn(&str, f32) -> Look) -> Touched {
    let border = 2.0 * EDGE;
    // Leaves the lower half of the window to the controls.
    let high = ui.ctx().content_rect().height() * 0.47;
    let unit = ((ui.available_width() - border) / WIDTH)
        .min((high - border) / HEIGHT)
        .clamp(20.0, 60.0);
    let size = vec2(unit * WIDTH + border, unit * HEIGHT + border);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y), Sense::hover());
    let case = Rect::from_center_size(row.center(), size);
    let origin = case.min + vec2(EDGE, EDGE);
    let place = |(x, y): (f32, f32), width: f32| {
        Rect::from_min_size(origin + vec2(x, y) * unit, vec2(width, 1.0) * unit)
    };

    let painter = ui.painter().clone();
    let lower = case.translate(vec2(0.0, 4.0));
    let shade = if dark { DARK } else { 0.0 };
    let case_color = model.case.lerp_to_gamma(theme::INK, shade * 1.7);
    painter.rect_filled(lower, 16.0, case_color.lerp_to_gamma(theme::INK, 0.45));
    painter.rect_filled(case, 16.0, case_color);
    // Sets a dark case off from the dark window.
    let rim = Stroke::new(1.0, case_color.lerp_to_gamma(WHITE, 0.2));
    painter.rect_stroke(case, 16.0, rim, StrokeKind::Inside);

    let keys: Vec<_> = places()
        .map(|(name, label, corner, width)| {
            let look = look(name, (corner.0 + width / 2.0) / WIDTH);
            (name, label, place(corner, width), look)
        })
        .collect();
    // The light spills over the case first, then fills the gaps between the keys.
    let inside = painter.with_clip_rect(case.intersect(ui.clip_rect()));
    for (.., rect, look) in &keys {
        if let Some((color, strength)) = look.light.map(split) {
            let glow = Shadow {
                offset: [0, 0],
                blur: 14,
                spread: 3,
                color: color.gamma_multiply(0.8 * strength),
            };
            inside.add(glow.as_shape(*rect, 8.0));
        }
    }
    let gap = model.gap.lerp_to_gamma(theme::INK, shade * 1.9);
    for (.., rect, look) in &keys {
        let gap = look
            .light
            .map(split)
            .map_or(gap, |(color, strength)| gap.lerp_to_gamma(color, strength));
        painter.rect_filled(rect.expand(0.5), 5.0, gap);
    }

    let down = ui.is_enabled() && ui.input(|input| input.pointer.primary_down());
    let mut touched = Touched::default();
    for (name, label, rect, look) in keys {
        let sense = if look.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect.shrink(1.5), Id::unique(("key", name)), sense);
        response.widget_info(|| {
            let enabled = look.enabled && ui.is_enabled();
            WidgetInfo::selected(Role::Button, enabled, look.selected, pretty(name))
        });
        if response.clicked() {
            touched.clicked = Some(name);
        }
        if down && look.enabled && response.contains_pointer() {
            touched.pressed = Some(name);
        }
        let hovered = response.hovered() && look.enabled;
        draw_key(&painter, model, shade, (name, label), rect, &look, hovered);
        if look.selected || response.has_focus() {
            let stroke = Stroke::new(3.0, model.ring);
            painter.rect_stroke(rect, 6.0, stroke, StrokeKind::Middle);
        }
        if !look.about.is_empty() {
            response.on_hover_text(look.about);
        }
    }
    draw_knob(&painter, model, shade, place(KNOB, 1.0));
    touched.screen = little_screen(ui, place(SCREEN, 1.0));
    touched
}

fn draw_key(
    painter: &Painter,
    model: &Model,
    shade: f32,
    (name, label): (&str, &str),
    rect: Rect,
    look: &Look,
    hovered: bool,
) {
    let [mut tone, mut ink] = look
        .fill
        .map_or_else(|| model.cap(name, label), |fill| [fill, WHITE]);
    // Dark legends stay darker than their key.
    if ink.intensity() < tone.intensity() {
        ink = ink.lerp_to_gamma(theme::INK, shade);
    }
    tone = tone.lerp_to_gamma(theme::INK, shade);
    if let Some((color, strength)) = look.light.map(split) {
        tone = tone.lerp_to_gamma(color, 0.4 * strength);
    }
    if hovered {
        tone = tone.lerp_to_gamma(theme::INK, 0.12);
    }
    if !look.enabled {
        tone = tone.lerp_to_gamma(model.case, 0.7);
        ink = ink.lerp_to_gamma(model.case, 0.6);
    }
    let unit = rect.height();
    let cap = rect.shrink(1.5);
    painter.rect_filled(cap, 5.0, tone.lerp_to_gamma(SHADE, 0.2));
    // The top is smaller than the foot, and sits toward the back.
    let side = unit * 0.07;
    let face = Rect::from_min_max(
        cap.min + vec2(side, unit * 0.03),
        cap.max - vec2(side, unit * 0.14),
    );
    painter.rect_filled(face, 5.0, tone);

    // Keeps long notes inside their own key.
    let painter = painter.with_clip_rect(face.intersect(painter.clip_rect()));
    let legend = |at: Pos2| {
        if let Some(way) = arrow(name) {
            let (tip, side) = (way * unit * 0.1, way.rot90() * unit * 0.1);
            let points = vec![at + tip, at - tip * 0.6 + side, at - tip * 0.6 - side];
            painter.add(Shape::convex_polygon(points, ink, Stroke::NONE));
        } else {
            let font = FontId::proportional((unit * 0.25).min(14.0));
            painter.text(at, Align2::CENTER_CENTER, label, font, ink);
        }
    };
    if look.note.is_empty() {
        legend(face.center());
        return;
    }
    legend(pos2(face.center().x, face.min.y + face.height() * 0.24));
    let galley = note(&painter, &look.note, ink, face.width() - 2.0, unit);
    let top = face.min.y + face.height() * 0.7 - galley.size().y / 2.0;
    painter.galley(pos2(face.center().x, top), galley, ink);
}

/// Lays out a note in the largest letters that fit: on one line, or else on two with whole words.
fn note(painter: &Painter, text: &str, ink: Color32, width: f32, unit: f32) -> Arc<Galley> {
    let fits = |text: &str, size: f32| {
        let font = FontId::proportional(size);
        let galley = painter.layout_no_wrap(text.to_owned(), font, ink);
        galley.size().x <= width
    };
    let scale = unit.min(56.0);
    let one_line = [0.215, 0.2, 0.185, 0.17].map(|part| scale * part);
    let two_lines = [0.18, 0.17, 0.16].map(|part| scale * part);
    let size = one_line
        .into_iter()
        .find(|size| fits(text, *size))
        .or_else(|| {
            let mut sizes = two_lines.into_iter();
            sizes.find(|size| text.split(' ').all(|word| fits(word, *size)))
        })
        .unwrap_or(two_lines[2]);
    let mut job = LayoutJob::simple(text.to_owned(), FontId::proportional(size), ink, width);
    job.wrap.max_rows = 2;
    job.halign = Align::Center;
    painter.layout_job(job)
}

fn draw_knob(painter: &Painter, model: &Model, dark: f32, rect: Rect) {
    let (middle, radius) = (rect.center(), rect.width() * 0.48);
    let [top, line] = model
        .knob
        .map(|color| color.lerp_to_gamma(theme::INK, dark));
    let shade = model.case.lerp_to_gamma(SHADE, 0.35);
    painter.circle_filled(middle + vec2(0.0, 2.0), radius, shade);
    painter.circle_filled(middle, radius, top);
    painter.circle_stroke(middle, radius * 0.82, Stroke::new(1.0, line));
}

/// Returns whether it was clicked.
fn little_screen(ui: &Ui, rect: Rect) -> bool {
    let rect = rect.shrink(1.5);
    let response = ui.interact(rect, Id::unique("little screen"), Sense::click());
    let text = "Change the screen's picture";
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let painter = ui.painter();
    painter.rect_filled(rect, 5.0, SCREEN_OFF);
    let lit = response.hovered() || response.has_focus();
    let color = if lit { theme::LAVENDER } else { ICE };
    let (middle, radius) = (rect.center(), rect.width() * 0.27);
    let stroke = Stroke::new(1.5, color);
    painter.circle_stroke(middle, radius, stroke);
    painter.line_segment([middle, middle - vec2(0.0, radius * 0.6)], stroke);
    painter.line_segment([middle, middle + vec2(radius * 0.45, 0.0)], stroke);
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response.on_hover_text(text).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_every_key_once() {
        let mut drawn: Vec<_> = ROWS
            .iter()
            .flat_map(|row| row.iter().map(|(name, ..)| *name))
            .filter(|name| !name.is_empty())
            .collect();
        let mut real: Vec<_> = ak820::keys::lights().map(|(name, _)| name).collect();
        drawn.sort_unstable();
        real.sort_unstable();
        assert_eq!(drawn, real);
        for row in ROWS {
            assert!(row.iter().map(|(_, _, width)| width).sum::<f32>() <= WIDTH);
        }
    }
}
