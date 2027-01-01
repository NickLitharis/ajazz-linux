//! Colors and spacing. Always dark, because Linux does not tell the window what the user prefers.

use eframe::egui::{
    Color32, Context, CornerRadius, FontId, Stroke, TextStyle, Theme, Visuals, vec2,
};

const PANEL: Color32 = Color32::from_rgb(0x26, 0x2B, 0x33);
const TEXT: Color32 = Color32::from_rgb(0xE3, 0xE7, 0xEC);
const BUTTON: Color32 = Color32::from_rgb(0x3A, 0x42, 0x4E);
const HOVERED: Color32 = Color32::from_rgb(0x4A, 0x54, 0x62);
/// Marks what is chosen, and keys whose action is not the factory one.
pub const ACCENT: Color32 = Color32::from_rgb(0x2F, 0x6F, 0x8F);
pub const KEYCAP: Color32 = Color32::from_rgb(0x3D, 0x45, 0x50);
pub const KEYCAP_SIDE: Color32 = Color32::from_rgb(0x1A, 0x1E, 0x24);

pub fn apply(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |style| {
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.interact_size.y = 28.0;
        style.spacing.slider_width = 180.0;
        for (text, size) in [
            (TextStyle::Body, 15.0),
            (TextStyle::Button, 15.0),
            (TextStyle::Small, 12.0),
            (TextStyle::Heading, 20.0),
        ] {
            style.text_styles.insert(text, FontId::proportional(size));
        }
        let visuals = &mut style.visuals;
        *visuals = Visuals::dark();
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.selection.bg_fill = ACCENT;
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let widgets = &mut visuals.widgets;
        for (widget, fill) in [
            (&mut widgets.noninteractive, PANEL),
            (&mut widgets.inactive, BUTTON),
            (&mut widgets.hovered, HOVERED),
            (&mut widgets.active, HOVERED),
            (&mut widgets.open, HOVERED),
        ] {
            widget.corner_radius = CornerRadius::same(5);
            widget.fg_stroke.color = TEXT;
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
        }
    });
}
