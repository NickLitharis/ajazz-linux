//! Buttons that show what an effect looks like.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    Align2, Color32, FontId, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    ecolor::Hsva, pos2, vec2,
};

use crate::theme;

const COLUMNS: usize = 14;
const ROWS: usize = 5;
/// From one light to the next, in pixels.
const STEP: f32 = 6.0;
pub const HEIGHT: f32 = 62.0;

/// Returns whether it was clicked. `color` is `None` for a rainbow.
pub fn show(
    ui: &mut Ui,
    width: f32,
    effect: &str,
    label: &str,
    chosen: bool,
    color: Option<Color32>,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), chosen, label));
    if !ui.is_rect_visible(rect) {
        return response.clicked();
    }
    let painter = ui.painter();
    let (fill, text) = if chosen {
        (theme::LAVENDER, theme::INK)
    } else {
        let hovered = response.hovered() && ui.is_enabled();
        let fill = if hovered {
            theme::HOVERED
        } else {
            theme::CONTROL
        };
        (fill, ui.visuals().text_color())
    };
    painter.rect_filled(rect, 10.0, fill);
    if response.has_focus() {
        let stroke = Stroke::new(2.0, ui.visuals().text_color());
        painter.rect_stroke(rect, 10.0, stroke, StrokeKind::Outside);
    }

    let size = vec2(COLUMNS as f32, ROWS as f32) * STEP;
    let middle = pos2(rect.center().x, rect.min.y + 7.0 + size.y / 2.0);
    let board = Rect::from_center_size(middle, size);
    painter.rect_filled(board.expand(3.0), 5.0, theme::NIGHT);
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let (strength, hue) = light(effect, column, row);
            let hue = hue.or(match color {
                None => Some(column as f32 / COLUMNS as f32 * 0.85),
                Some(_) => None,
            });
            let lit = match (hue, color) {
                (Some(hue), _) => Hsva::new(hue, 0.75, 1.0, 1.0).into(),
                (None, color) => color.unwrap_or_default(),
            };
            let corner = board.min + vec2(column as f32, row as f32) * STEP;
            let dot = Rect::from_min_size(corner, Vec2::splat(STEP)).shrink(0.75);
            painter.rect_filled(dot, 1.0, theme::PANEL.lerp_to_gamma(lit, strength));
        }
    }
    let at = pos2(rect.center().x, rect.max.y - 11.0);
    let font = FontId::proportional(12.0);
    painter.text(at, Align2::CENTER_CENTER, label, font, text);
    response.clicked()
}

/// One moment of the effect: how bright a light is, and its hue if the effect chooses it.
/// Drawn after what the keyboard showed.
fn light(effect: &str, column: usize, row: usize) -> (f32, Option<f32>) {
    let x = column as f32 / (COLUMNS - 1) as f32;
    let from_middle = vec2(column as f32 - 7.0, row as f32 - 2.0);
    let far = from_middle.length();
    // Looks random, but stays the same.
    let random = ((column * 37 + row * 61 + column * row * 17) % 23) as f32 / 22.0;
    let on = |lit: bool| f32::from(u8::from(lit));
    let strength = match effect {
        "off" => 0.0,
        "custom" => {
            return (
                1.0,
                Some([0.08, 0.5, 0.75, 0.9][(column / 4 + row / 3) % 4]),
            );
        }
        "floral" => return (1.0, Some(((column * 5 + row * 3) % 7) as f32 / 7.0)),
        "spectrum" => return (1.0, Some(x * 0.85)),
        "point-on" => on(far == 0.0),
        "point-off" => on(far != 0.0),
        "ripples" => on(far == 0.0).max(1.0 - (far - 3.5).abs()),
        "fire" => 1.0 - far / 4.5,
        "two-birds" if row == 2 => 1.0 - (from_middle.x.abs() - 5.0).abs() / 4.0,
        "two-birds" => 0.0,
        "starry-sky" => random * random,
        "snowfall" => 0.4 + 0.6 * random,
        "breathing" => (PI * x).sin(),
        "fountain" => (far * 0.55).sin().powi(2),
        "interchange" => [0.5, 1.0, 0.55, 0.15, 0.3][row],
        "waves" => 0.5 + 0.5 * (TAU * (x - 0.35) + 0.25 * from_middle.y).cos(),
        "peaks" if row < 3 => x * x,
        "peaks" => (1.0 - x) * (1.0 - x),
        "endless-flow" => [0.35, 1.0, on(column < 6), 0.0, 0.0][row],
        "mountains" if row as f32 >= from_middle.x.abs() * 0.7 => 1.0,
        "mountains" => 0.35,
        "rain" => 0.25 + 0.15 * ((column + row * 2) % 6) as f32,
        "back-and-forth" if row.is_multiple_of(2) => 1.0 - 0.9 * x,
        "back-and-forth" => 0.1 + 0.9 * x,
        _ => 1.0,
    };
    (strength.clamp(0.0, 1.0), None)
}
