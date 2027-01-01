#![forbid(unsafe_code)]

mod app;
mod keyboard_view;
mod keys_tab;
mod lighting_tab;
mod macros_tab;
mod screen_tab;
mod settings_tab;
mod steps;
#[cfg(test)]
mod tests;
mod text;
mod theme;
mod worker;

use eframe::egui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("ak820")
            .with_inner_size([960.0, 740.0])
            .with_min_inner_size([820.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "AK820 Pro",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            let worker = worker::Worker::start(cc.egui_ctx.clone());
            Ok(Box::new(app::App::new(worker)))
        }),
    )
}
