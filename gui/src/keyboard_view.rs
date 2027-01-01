//! Draws the keyboard, with keys that can be clicked.

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, Align2, Color32, FontId, Id, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};

use crate::text::pretty;
use crate::theme;

/// Each row's keys: name, label, and width in key units. An empty name is a gap.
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
        ("up", "Up", 1.0),
    ],
    &[
        ("left-ctrl", "Ctrl", 1.25),
        ("left-win", "Win", 1.25),
        ("left-alt", "Alt", 1.25),
        ("space", "Space", 6.25),
        ("right-alt", "Alt", 1.0),
        ("fn", "Fn", 1.0),
        ("right-ctrl", "Ctrl", 1.0),
        ("left", "Left", 1.0),
        ("down", "Down", 1.0),
        ("right", "Right", 1.0),
    ],
];
const WIDTH: f32 = 16.0;

pub struct Look {
    /// The keycap's color, or the normal one.
    pub fill: Option<Color32>,
    /// A light shining around the key.
    pub light: Option<Color32>,
    /// A second, smaller line.
    pub note: String,
    pub selected: bool,
    pub enabled: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            fill: None,
            light: None,
            note: String::new(),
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
}

/// Draws every key as `look` says for its name and its middle, from 0 at the left to 1.
pub fn show(ui: &mut Ui, look: impl Fn(&str, f32) -> Look) -> Touched {
    let unit = (ui.available_width() / WIDTH).min(54.0);
    let size = vec2(unit * WIDTH, unit * ROWS.len() as f32);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let down = ui.is_enabled() && ui.input(|input| input.pointer.primary_down());
    let mut touched = Touched::default();
    for (row, keys) in ROWS.iter().enumerate() {
        let mut x = 0.0;
        for &(name, label, width) in *keys {
            let corner = area.min + vec2(x * unit, row as f32 * unit);
            let middle = (x + width / 2.0) / WIDTH;
            x += width;
            if name.is_empty() {
                continue;
            }
            let look = look(name, middle);
            let rect = Rect::from_min_size(corner, vec2(width * unit, unit)).shrink(2.5);
            let sense = if look.enabled {
                Sense::click()
            } else {
                Sense::hover()
            };
            let response = ui.interact(rect, Id::unique(("key", name)), sense);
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

            let painter = ui.painter();
            painter.rect_filled(rect, 5.0, look.light.unwrap_or(theme::KEYCAP_SIDE));
            let cap = Rect::from_min_max(rect.min + vec2(3.0, 2.0), rect.max - vec2(3.0, 5.0));
            let fill = look.fill.unwrap_or(theme::KEYCAP);
            let fade = if look.enabled { 1.0 } else { 0.45 };
            painter.rect_filled(cap, 4.0, fill.gamma_multiply(fade));
            let visuals = ui.visuals();
            if look.selected || response.has_focus() {
                let stroke = Stroke::new(2.0, visuals.strong_text_color());
                painter.rect_stroke(rect, 5.0, stroke, StrokeKind::Outside);
            } else if response.hovered() && look.enabled {
                let stroke = Stroke::new(1.0, visuals.text_color());
                painter.rect_stroke(rect, 5.0, stroke, StrokeKind::Outside);
            }
            let color = visuals.text_color().gamma_multiply(fade);
            // Keeps long notes inside their own key.
            let painter = painter.with_clip_rect(cap);
            let font = FontId::proportional((unit * 0.26).min(13.0));
            if look.note.is_empty() {
                painter.text(cap.center(), Align2::CENTER_CENTER, label, font, color);
            } else {
                let at = pos2(cap.center().x, cap.min.y + cap.height() * 0.22);
                painter.text(at, Align2::CENTER_CENTER, label, font, color);
                let font = FontId::proportional((unit * 0.17).min(10.0));
                let mut job = LayoutJob::simple(look.note.clone(), font, color, cap.width());
                job.wrap.max_rows = 2;
                job.halign = Align::Center;
                let galley = painter.layout_job(job);
                let top = cap.min.y + cap.height() * 0.68 - galley.size().y / 2.0;
                painter.galley(pos2(cap.center().x, top), galley, color);
                response.on_hover_text(look.note);
            }
        }
    }
    touched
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
