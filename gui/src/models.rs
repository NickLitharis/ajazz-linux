//! The colors the keyboard is sold in, taken from the shops' photos.

use std::fs;
use std::path::{Path, PathBuf};

use ak820::session;
use eframe::egui::{
    Align2, Color32, CursorIcon, Rect, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use crate::app::App;
use crate::keyboard_view;
use crate::theme;

const fn rgb(value: u32) -> Color32 {
    let [_, red, green, blue] = value.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

pub struct Model {
    pub name: &'static str,
    pub case: Color32,
    /// Between the keys, where no light shines.
    pub gap: Color32,
    /// The ring around the chosen key.
    pub ring: Color32,
    /// The knob and the line around its top.
    pub knob: [Color32; 2],
    // The color and the legend of each kind of keycap.
    letter: [Color32; 2],
    number: [Color32; 2],
    backspace: [Color32; 2],
    modifier: [Color32; 2],
    accent: [Color32; 2],
}

impl Model {
    /// The color and the legend of a keycap.
    pub fn cap(&self, name: &str, label: &str) -> [Color32; 2] {
        match name {
            "esc" | "enter" | "space" => self.accent,
            "f5" | "f6" | "f7" | "f8" | "fn" => self.modifier,
            "backspace" => self.backspace,
            "grave" | "minus" | "equal" => self.number,
            _ if label.starts_with(|first: char| first.is_ascii_digit()) => self.number,
            _ if label.chars().count() == 1 || label.starts_with('F') => self.letter,
            _ => self.modifier,
        }
    }
}

pub static MODELS: [Model; 3] = [
    Model {
        name: "White Purple",
        case: rgb(0xDDDCE8),
        gap: rgb(0x5D5C78),
        ring: keyboard_view::VIOLET,
        knob: [rgb(0xFAFAFD), rgb(0xDDDCE8)],
        letter: [rgb(0xFAFAFD), rgb(0x4B476B)],
        number: [rgb(0xFAFAFD), rgb(0x4B476B)],
        backspace: [rgb(0xCBC7E6), rgb(0x4B476B)],
        modifier: [rgb(0xCBC7E6), rgb(0x4B476B)],
        accent: [rgb(0xC4DCE6), rgb(0x4B476B)],
    },
    Model {
        name: "Grey",
        case: rgb(0x26262A),
        gap: rgb(0x0B0B0D),
        ring: theme::LAVENDER,
        knob: [rgb(0x141416), rgb(0x8E8E92)],
        letter: [rgb(0xD6D2CE), rgb(0x1F1F24)],
        number: [rgb(0xD6D2CE), rgb(0x1F1F24)],
        backspace: [rgb(0x838387), rgb(0x17171B)],
        modifier: [rgb(0x838387), rgb(0x17171B)],
        accent: [rgb(0xFFD21F), rgb(0x1F1F24)],
    },
    Model {
        name: "Grey Beige Red",
        case: rgb(0xD8D2C6),
        gap: rgb(0x3A3228),
        ring: keyboard_view::VIOLET,
        knob: [rgb(0xDAD7D2), rgb(0x8C8A88)],
        letter: [rgb(0xF0E8D8), rgb(0x7E1A28)],
        number: [rgb(0x7E1A28), rgb(0xF3E9E0)],
        backspace: [rgb(0x7E1A28), rgb(0xF3E9E0)],
        modifier: [rgb(0xF0E8D8), rgb(0x7E1A28)],
        accent: [rgb(0x8F8672), rgb(0xF3E9E0)],
    },
];

/// Holds the name of the chosen model.
pub fn file() -> Option<PathBuf> {
    let folder = session::user_folder("XDG_STATE_HOME", ".local/state").ok()?;
    Some(folder.join("model"))
}

/// The model that was chosen last, or the first one.
pub fn chosen(file: &Path) -> &'static Model {
    let name = fs::read_to_string(file).unwrap_or_default();
    let chosen = MODELS.iter().find(|model| model.name == name.trim());
    chosen.unwrap_or(&MODELS[0])
}

fn remember(model: &Model, file: &Path) -> Result<(), String> {
    session::create_parent(file)?;
    fs::write(file, model.name).map_err(|e| format!("cannot write {}: {e}", file.display()))
}

impl App {
    /// Small keyboards to choose from.
    pub fn model_picker(&mut self, ui: &mut Ui) {
        let gap = 12.0;
        let count = MODELS.len() as f32;
        let width = ((ui.available_width() - gap * (count - 1.0)) / count).min(300.0);
        let picture = keyboard_view::miniature_height(width - 20.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for model in &MODELS {
                let size = vec2(width, picture + 46.0);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                let chosen = self.model.name == model.name;
                let enabled = ui.is_enabled();
                response.widget_info(|| {
                    WidgetInfo::selected(Role::Button, enabled, chosen, model.name)
                });
                let text = ui.visuals().text_color();
                let (fill, ink) = match (chosen, response.hovered()) {
                    (true, _) => (theme::LAVENDER, theme::INK),
                    (false, true) => (theme::HOVERED, text),
                    (false, false) => (theme::CONTROL, text),
                };
                let painter = ui.painter();
                painter.rect_filled(rect, 10.0, fill);
                if response.has_focus() {
                    let stroke = Stroke::new(2.0, text);
                    painter.rect_stroke(rect, 10.0, stroke, StrokeKind::Inside);
                }
                let corner = rect.min + vec2(10.0, 10.0);
                let inside = Rect::from_min_size(corner, vec2(width - 20.0, picture));
                keyboard_view::miniature(painter, model, inside);
                let at = pos2(rect.center().x, rect.max.y - 18.0);
                let font = theme::strong(13.0);
                painter.text(at, Align2::CENTER_CENTER, model.name, font, ink);
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.clicked() && !chosen {
                    self.model = model;
                    if let Some(file) = &self.model_file {
                        match remember(model, file) {
                            Ok(()) => self.message = None,
                            Err(problem) => self.say(Err(problem)),
                        }
                    }
                }
            }
        });
    }
}
