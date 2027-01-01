//! Colors, fonts and the parts every page is made of. The colors come from the keyboard's own
//! keycaps. Always dark, so that the lights stand out.

use std::sync::Arc;

use eframe::egui::{
    Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame,
    Response, RichText, Stroke, TextStyle, Theme, Ui, Visuals, vec2,
};

pub const NIGHT: Color32 = Color32::from_rgb(0x1B, 0x1D, 0x2E);
pub const PANEL: Color32 = Color32::from_rgb(0x27, 0x2A, 0x40);
pub const CONTROL: Color32 = Color32::from_rgb(0x38, 0x3C, 0x58);
pub const HOVERED: Color32 = Color32::from_rgb(0x47, 0x4C, 0x6E);
const TEXT: Color32 = Color32::from_rgb(0xEC, 0xEB, 0xF6);
pub const MUTED: Color32 = Color32::from_rgb(0xAA, 0xAC, 0xCB);
/// Marks what is chosen.
pub const LAVENDER: Color32 = Color32::from_rgb(0xBF, 0xB4, 0xF7);
/// Text on lavender.
pub const INK: Color32 = Color32::from_rgb(0x1E, 0x1B, 0x3A);

const STRONG: &str = "strong";

pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(STRONG.into()))
}

pub fn apply(ctx: &Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(Theme::Dark);
    ctx.style_mut_of(Theme::Dark, |style| {
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size.y = 32.0;
        style.spacing.slider_width = 180.0;
        style.spacing.menu_margin = 10.into();
        style.spacing.window_margin = 20.into();
        for (text, size) in [
            (TextStyle::Body, 14.0),
            (TextStyle::Button, 14.0),
            (TextStyle::Small, 12.0),
        ] {
            style.text_styles.insert(text, FontId::proportional(size));
        }
        style.text_styles.insert(TextStyle::Heading, strong(18.0));
        let visuals = &mut style.visuals;
        *visuals = Visuals::dark();
        visuals.panel_fill = NIGHT;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, CONTROL);
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.menu_corner_radius = CornerRadius::same(10);
        visuals.extreme_bg_color = NIGHT;
        visuals.selection.bg_fill = LAVENDER;
        visuals.selection.stroke = Stroke::new(1.0, INK);
        visuals.slider_trailing_fill = true;
        visuals.error_fg_color = Color32::from_rgb(0xFF, 0x9A, 0x9A);
        visuals.warn_fg_color = Color32::from_rgb(0xFF, 0xCF, 0x7A);
        let widgets = &mut visuals.widgets;
        for (widget, fill) in [
            (&mut widgets.noninteractive, PANEL),
            (&mut widgets.inactive, CONTROL),
            (&mut widgets.hovered, HOVERED),
            (&mut widgets.active, HOVERED),
            (&mut widgets.open, HOVERED),
        ] {
            widget.corner_radius = CornerRadius::same(8);
            widget.fg_stroke.color = TEXT;
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
        }
        widgets.noninteractive.bg_stroke.color = CONTROL;
    });
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, file| {
        let data = Arc::new(FontData::from_static(file));
        fonts.font_data.insert(name.to_owned(), data);
    };
    add("lexend", include_bytes!("../fonts/Lexend-Regular.ttf"));
    add(STRONG, include_bytes!("../fonts/Lexend-SemiBold.ttf"));
    // The fonts that were there draw what Lexend lacks.
    let usual = fonts.families.entry(FontFamily::Proportional).or_default();
    let mut bold = usual.clone();
    usual.insert(0, "lexend".into());
    bold.insert(0, STRONG.into());
    fonts.families.insert(FontFamily::Name(STRONG.into()), bold);
    fonts
}

/// A raised area that holds controls, as wide as there is room.
pub fn panel<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new().fill(PANEL).corner_radius(14).inner_margin(16);
    let shown = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    });
    shown.inner
}

/// The button most people want next.
pub fn primary(text: &str) -> Button<'_> {
    Button::new(RichText::new(text).color(INK).font(strong(14.0))).fill(LAVENDER)
}

/// An explanation that matters less than the controls.
pub fn hint(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.label(RichText::new(text).color(MUTED).size(12.5))
}

/// Puts choices of which one counts in a row of their own.
pub fn choices<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new().fill(NIGHT).corner_radius(10).inner_margin(3);
    let shown = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            add(ui)
        })
    });
    shown.inner.inner
}
