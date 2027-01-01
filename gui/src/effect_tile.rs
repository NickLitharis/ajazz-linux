//! Buttons that show what an effect looks like.

use std::f32::consts::TAU;
use std::time::Duration;

use eframe::egui::{
    Align2, Color32, FontId, Mesh, Rect, Role, Sense, Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
    ecolor::Hsva, pos2, vec2,
};

use crate::theme;

const COLUMNS: usize = 14;
const ROWS: usize = 5;
/// From one light to the next, in pixels.
const STEP: f32 = 6.0;
const HEIGHT: f32 = 62.0;
/// Between two pictures of the animation.
const FRAME: Duration = Duration::from_millis(40);
/// Effects that answer to typing act as if a key is pressed this often, in seconds.
const PRESS: f32 = 1.6;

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
    // Whole pixels keep the lights sharp.
    let board = Rect::from_min_size((middle - size / 2.0).round(), size);
    painter.rect_filled(board.expand(3.0), 5.0, theme::NIGHT);
    // Starting over now and then keeps the small steps exact.
    let (time, watched) = ui.input(|input| ((input.time % 3600.0) as f32, input.focused));
    if watched && !["off", "static", "custom"].contains(&effect) {
        ui.ctx().request_repaint_after(FRAME);
    }
    // One mesh for all lights costs far less than a shape for each.
    let mut dots = Mesh::default();
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let (strength, hue) = light(effect, column, row, time);
            let hue = hue.or(match color {
                None => Some(column as f32 / COLUMNS as f32 * 0.85),
                Some(_) => None,
            });
            let lit = match (hue, color) {
                (Some(hue), _) => Hsva::new(hue, 0.75, 1.0, 1.0).into(),
                (None, color) => color.unwrap_or_default(),
            };
            let corner = board.min + vec2(column as f32, row as f32) * STEP;
            let dot = Rect::from_min_size(corner, Vec2::splat(STEP - 1.0));
            dots.add_colored_rect(dot, theme::PANEL.lerp_to_gamma(lit, strength));
        }
    }
    painter.add(dots);
    let at = pos2(rect.center().x, rect.max.y - 11.0);
    let font = FontId::proportional(12.0);
    painter.text(at, Align2::CENTER_CENTER, label, font, text);
    response.clicked()
}

/// How bright a light is after `time` seconds, and its hue if the effect chooses it.
/// Drawn after what the keyboard showed, except for the effects that answer to typing.
fn light(effect: &str, column: usize, row: usize, time: f32) -> (f32, Option<f32>) {
    let x = column as f32 / (COLUMNS - 1) as f32;
    let y = row as f32 / ROWS as f32;
    let aside = (column as f32 - 6.5).abs();
    // Looks random, but stays the same.
    let random = ((column * 37 + row * 61 + column * row * 17) % 23) as f32 / 23.0;
    // Rises and falls once per turn, from 0 to 1.
    let wave = |turns: f32| 0.5 + 0.5 * (TAU * turns).cos();
    // Jumps to 1 and fades, once per turn.
    let fade = |turns: f32| 1.0 - turns.rem_euclid(1.0);

    // Another key is pressed every time.
    let count = (time / PRESS) as usize;
    let age = time % PRESS / PRESS;
    let pressed = vec2((3 + count * 5 % 8) as f32, (1 + count * 2 % 3) as f32);
    let from_press = vec2(column as f32, row as f32) - pressed;
    let far = from_press.length();
    let here = if far == 0.0 { 1.0 - age } else { 0.0 };

    let strength = match effect {
        "off" => 0.0,
        "custom" => {
            return (
                1.0,
                Some([0.08, 0.5, 0.75, 0.9][(column / 4 + row / 3) % 4]),
            );
        }
        "floral" => return (1.0, Some((random + time * 0.12) % 1.0)),
        "spectrum" => return (1.0, Some(time * 0.15 % 1.0)),
        "point-on" => here,
        "point-off" => 1.0 - here,
        "ripples" => here.max((1.0 - (far - age * 9.0).abs()) * (1.0 - age * 0.7)),
        "fire" => (1.0 - far / 4.5) * (1.0 - age),
        "two-birds" if from_press.y == 0.0 => 1.0 - (from_press.x.abs() - age * 12.0).abs() / 2.5,
        "two-birds" => 0.0,
        "starry-sky" => wave(time * 0.35 + random).powi(3),
        "snowfall" => 0.35 + 0.65 * wave(time * 0.35 + random),
        "breathing" => wave(time * 0.3),
        "fountain" => wave(vec2(aside, row as f32 - 2.0).length() / 6.0 - time * 0.5),
        "interchange" => wave(y - time * 0.4),
        "waves" => wave(x + 0.15 * y - time * 0.4),
        "peaks" if row < 3 => wave(x * 0.5 - time * 0.3),
        "peaks" => wave(x * 0.5 - time * 0.3 + 0.5),
        "endless-flow" => {
            let lights = COLUMNS * ROWS;
            let behind = time * 22.0 - (row * COLUMNS + column) as f32;
            1.0 - behind.rem_euclid(lights as f32) / 24.0
        }
        "mountains" => wave((row as f32 - aside * 0.7) / 5.0 - time * 0.4),
        "rain" => fade(time * 0.7 - (column + row * 2) as f32 / 6.0),
        "back-and-forth" if row.is_multiple_of(2) => fade(time * 0.5 - x),
        "back-and-forth" => fade(time * 0.5 + x),
        _ => 1.0,
    };
    (strength.clamp(0.0, 1.0), None)
}
