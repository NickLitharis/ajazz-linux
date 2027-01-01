#![forbid(unsafe_code)]

mod app;
mod color_picker;
mod effect_tile;
mod icons;
mod keyboard_view;
mod keys_tab;
mod lighting_tab;
mod macros_tab;
mod models;
mod profiles_tab;
mod screen_tab;
mod settings_tab;
mod steps;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod worker;

use ak820::names;
use eframe::egui;

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../packaging/ak820.png"));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("ak820")
            .with_icon(icon.expect("the icon is a valid PNG"))
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([940.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "AK820 Pro",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            let worker = worker::Worker::start(cc.egui_ctx.clone());
            Ok(Box::new(app::App::new(
                worker,
                models::file(),
                names::file(),
            )))
        }),
    )
}
