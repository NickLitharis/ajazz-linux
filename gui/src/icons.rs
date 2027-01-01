//! Small line drawings for the menu.

use eframe::egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2, vec2};

use crate::app::Tab;

/// Draws the page's icon, about 18 pixels wide.
pub fn draw(painter: &Painter, middle: Pos2, tab: Tab, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    let frame = |shift: Vec2, size: Vec2| {
        let rect = Rect::from_center_size(middle + shift, size);
        painter.rect_stroke(rect, 3.0, stroke, StrokeKind::Middle);
    };
    let line = |from: Vec2, to: Vec2| {
        painter.line_segment([middle + from, middle + to], stroke);
    };
    match tab {
        // A sun.
        Tab::Lighting => {
            painter.circle_stroke(middle, 3.8, stroke);
            for turn in 0..8 {
                let way = Vec2::angled(turn as f32 * std::f32::consts::FRAC_PI_4);
                line(way * 6.5, way * 9.0);
            }
        }
        // A keycap from above.
        Tab::Keys => {
            frame(Vec2::ZERO, vec2(17.0, 17.0));
            frame(vec2(0.0, -1.5), vec2(9.0, 8.0));
        }
        // Steps, one after another.
        Tab::Macros => {
            for (row, length) in [(-6.0, 9.0), (0.0, 6.0), (6.0, 9.0)] {
                painter.circle_filled(middle + vec2(-7.0, row), 1.8, color);
                line(vec2(-2.0, row), vec2(length, row));
            }
        }
        // A picture.
        Tab::Screen => {
            frame(Vec2::ZERO, vec2(18.0, 16.0));
            line(vec2(-8.0, 5.0), vec2(-3.0, -1.0));
            line(vec2(-3.0, -1.0), vec2(1.0, 4.0));
            line(vec2(1.0, 4.0), vec2(4.0, 1.0));
            line(vec2(4.0, 1.0), vec2(8.0, 5.0));
            painter.circle_filled(middle + vec2(3.5, -3.5), 1.6, color);
        }
        // Cards on top of each other.
        Tab::Profiles => {
            frame(vec2(-2.0, 2.5), vec2(13.0, 11.0));
            line(vec2(-4.0, -7.0), vec2(8.0, -7.0));
            line(vec2(8.0, -7.0), vec2(8.0, 4.0));
        }
        // Sliders.
        Tab::Settings => {
            for (row, knob) in [(-5.0, 3.5), (5.0, -3.5)] {
                line(vec2(-8.5, row), vec2(knob - 2.8, row));
                line(vec2(knob + 2.8, row), vec2(8.5, row));
                painter.circle_stroke(middle + vec2(knob, row), 2.8, stroke);
            }
        }
    }
}
