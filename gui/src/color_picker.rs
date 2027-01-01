//! A button that opens a color wheel with hex and red, green and blue fields.

use std::f32::consts::TAU;

use ak820::lighting::parse_key_color;
use eframe::egui::ecolor::{hsv_from_rgb, rgb_from_hsv};
use eframe::egui::{
    Align2, Button, Color32, Grid, Id, Mesh, Popup, PopupCloseBehavior, Response, Role, Sense,
    Slider, Stroke, TextEdit, TextStyle, Ui, Vec2, WidgetInfo, vec2,
};

const RADIUS: f32 = 90.0;
/// Triangles in the wheel. Colors blend evenly inside each one.
const SLICES: u32 = 96;

/// Where a color is on the wheel, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    hue: f32,
    saturation: f32,
    /// 0 is black.
    shade: f32,
}

impl Place {
    fn of(color: [u8; 3]) -> Self {
        let (hue, saturation, shade) = hsv_from_rgb(color.map(|part| f32::from(part) / 255.0));
        Self {
            hue,
            saturation,
            shade,
        }
    }

    fn color(self) -> [u8; 3] {
        rgb_from_hsv((self.hue, self.saturation, self.shade))
            .map(|part| (part * 255.0).round() as u8)
    }

    /// Moves to a point on the wheel, given in radii from its middle.
    fn move_to(&mut self, at: Vec2) {
        self.hue = (at.angle() / TAU).rem_euclid(1.0);
        self.saturation = at.length().min(1.0);
        if self.shade == 0.0 {
            // Every point of the wheel is black otherwise.
            self.shade = 1.0;
        }
    }

    fn on_wheel(self) -> Vec2 {
        Vec2::angled(self.hue * TAU) * self.saturation
    }
}

fn opaque([red, green, blue]: [u8; 3]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

/// The response is marked as changed when the user picks another color.
pub fn color_button(ui: &mut Ui, color: &mut [u8; 3]) -> Response {
    let before = *color;
    let button = Button::new("")
        .fill(opaque(before))
        .stroke(Stroke::new(1.0, Color32::GRAY))
        .min_size(vec2(44.0, 26.0));
    let mut response = ui.add(button).on_hover_text("Choose any color");
    response.widget_info(|| WidgetInfo::labeled(Role::ColorWell, true, "Choose color"));
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| picker(ui, response.id, color));
    if *color != before {
        response.mark_changed();
    }
    response
}

fn picker(ui: &mut Ui, id: Id, color: &mut [u8; 3]) {
    // Grays have no hue and black has no saturation, so remember the place they came from.
    let id = id.with("place");
    let mut place = ui
        .data(|data| data.get_temp::<Place>(id))
        .filter(|place| place.color() == *color)
        .unwrap_or_else(|| Place::of(*color));
    ui.horizontal_top(|ui| {
        if wheel(ui, &mut place) {
            *color = place.color();
        }
        Grid::new("color").num_columns(2).show(ui, |ui| {
            let label = ui.label("Shade");
            let mut percent = (place.shade * 100.0).round() as u8;
            let slider = Slider::new(&mut percent, 0..=100)
                .suffix("%")
                .update_while_editing(false);
            if ui.add(slider).labelled_by(label.id).changed() {
                place.shade = f32::from(percent) / 100.0;
                *color = place.color();
            }
            ui.end_row();
            for (part, name) in color.iter_mut().zip(["Red", "Green", "Blue"]) {
                let label = ui.label(name);
                let slider = Slider::new(part, 0..=255).update_while_editing(false);
                ui.add(slider).labelled_by(label.id);
                ui.end_row();
            }
            let label = ui.label("Hex");
            hex(ui, id.with("hex"), color).labelled_by(label.id);
            ui.end_row();
        });
    });
    if place.color() != *color {
        place = Place::of(*color);
    }
    ui.data_mut(|data| data.insert_temp(id, place));
}

/// Returns whether the user chose another place.
fn wheel(ui: &mut Ui, place: &mut Place) -> bool {
    let size = Vec2::splat(2.0 * RADIUS + 12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    response.widget_info(|| WidgetInfo::labeled(Role::ColorWell, true, "Color wheel"));
    let center = rect.center();
    let chosen = response.interact_pointer_pos();
    if let Some(pointer) = chosen {
        place.move_to((pointer - center) / RADIUS);
    }

    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, Color32::WHITE);
    for slice in 0..SLICES {
        let edge = Place {
            hue: slice as f32 / SLICES as f32,
            saturation: 1.0,
            shade: 1.0,
        };
        mesh.colored_vertex(center + edge.on_wheel() * RADIUS, opaque(edge.color()));
        mesh.add_triangle(0, slice + 1, (slice + 1) % SLICES + 1);
    }
    let painter = ui.painter();
    painter.add(mesh);
    let marker = center + place.on_wheel() * RADIUS;
    painter.circle(
        marker,
        6.0,
        opaque(place.color()),
        Stroke::new(3.0, Color32::BLACK),
    );
    painter.circle_stroke(marker, 6.0, Stroke::new(1.5, Color32::WHITE));
    chosen.is_some()
}

/// Uses the color as soon as all six digits are there.
fn hex(ui: &mut Ui, id: Id, color: &mut [u8; 3]) -> Response {
    // What the user is typing, which may not be a color yet.
    let typed = ui.data(|data| data.get_temp::<String>(id));
    let [red, green, blue] = *color;
    let mut text = typed.unwrap_or_else(|| format!("#{red:02x}{green:02x}{blue:02x}"));
    let wrong = parse_key_color(&text).is_err();
    let mut field = TextEdit::singleline(&mut text)
        .font(TextStyle::Monospace)
        .align(Align2::LEFT_CENTER)
        .desired_width(90.0);
    if wrong {
        field = field.text_color(ui.visuals().error_fg_color);
    }
    let response = ui.add(field);
    if response.changed()
        && let Ok(new) = parse_key_color(text.trim())
    {
        *color = new;
    }
    let typing = response.has_focus(); // Asking inside `data_mut` would wait forever.
    ui.data_mut(|data| {
        if typing {
            data.insert_temp(id, text);
        } else {
            data.remove::<String>(id);
        }
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_color_keeps_its_exact_value() {
        for red in (0..=255).step_by(5) {
            for green in (0..=255).step_by(5) {
                for blue in (0..=255).step_by(5) {
                    let color = [red, green, blue];
                    assert_eq!(Place::of(color).color(), color);
                }
            }
        }
    }

    #[test]
    fn the_wheel_has_red_on_the_right_and_white_in_the_middle() {
        let mut place = Place::of([0; 3]);
        place.move_to(vec2(2.0, 0.0));
        assert_eq!(place.color(), [255, 0, 0], "outside counts as the edge");
        place.move_to(Vec2::ZERO);
        assert_eq!(place.color(), [255; 3]);
        place.move_to(vec2(-1.0, 0.0));
        assert_eq!(place.color(), [0, 255, 255]);
    }
}
