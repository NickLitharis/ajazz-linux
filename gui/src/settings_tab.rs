//! Sleep timer, response time, clock and backups.

use ak820::hidraw::Link;
use ak820::session::Snapshot;
use ak820::settings::Setting;
use eframe::egui::{Grid, Slider, Ui};

use crate::app::App;
use crate::worker::{Purpose, Task};

impl App {
    pub fn settings_tab(&mut self, ui: &mut Ui, snapshot: &mut Snapshot) {
        ui.add_space(8.0);
        Grid::new("settings")
            .num_columns(2)
            .spacing([24.0, 14.0])
            .show(ui, |ui| {
                let label = ui.label("Turn the lights off after");
                ui.vertical(|ui| {
                    let slider = Slider::new(
                        &mut snapshot.stored.settings[Setting::Sleep.offset()],
                        0..=30,
                    )
                    .custom_formatter(|value, _| Setting::Sleep.describe(value as u8));
                    let slider = ui.add(slider).labelled_by(label.id);
                    self.send_when_set(Setting::Sleep, &slider, snapshot);
                    ui.small("Minutes without typing. Only works without the cable.");
                });
                ui.end_row();

                let label = ui.label("Key response");
                ui.vertical(|ui| {
                    let slider = Slider::new(
                        &mut snapshot.stored.settings[Setting::Response.offset()],
                        1..=5,
                    );
                    let slider = ui.add(slider).labelled_by(label.id);
                    self.send_when_set(Setting::Response, &slider, snapshot);
                    ui.small("1 is fastest. Use a higher number if keys repeat by themselves.");
                });
                ui.end_row();

                ui.label("Clock on the screen");
                if ui.button("Set to this computer's time").clicked() {
                    self.send(Task::SetClock);
                }
                ui.end_row();

                ui.label("Backup");
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Save backup").clicked() {
                            self.worker.choose(Purpose::SaveBackup);
                        }
                        if ui.button("Restore a backup").clicked() {
                            self.worker.choose(Purpose::Restore);
                        }
                    });
                    ui.small(
                        "Holds your keys, lighting, macros and settings, but not the picture \
                         on the screen.",
                    );
                });
                ui.end_row();

                ui.label("Keyboard software");
                ui.label(format!("Version {}", snapshot.info.firmware));
                ui.end_row();
                if snapshot.link == Link::Receiver && snapshot.info.battery_level > 0 {
                    ui.label("Battery");
                    ui.label(format!("{}%", snapshot.info.battery_level));
                    ui.end_row();
                }
            });
    }

    /// Sends a slider's value once it is let go.
    fn send_when_set(
        &mut self,
        setting: Setting,
        slider: &eframe::egui::Response,
        snapshot: &Snapshot,
    ) {
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            let value = snapshot.stored.settings[setting.offset()];
            self.send(Task::Set(setting, value));
        }
    }
}
