//! The keyboard's picture, sleep timer, response time, clock and backups.

use ak820::session::Snapshot;
use ak820::settings::Setting;
use eframe::egui::{Align, Layout, Response, Slider, Ui, UiBuilder};

use crate::app::App;
use crate::theme::{hint, panel};
use crate::worker::{Purpose, Task};

impl App {
    pub fn settings_tab(&mut self, ui: &mut Ui, snapshot: &mut Snapshot) {
        panel(ui, |ui| {
            ui.label("Your keyboard");
            hint(ui, "Changes the picture of the keyboard in this window.");
            ui.add_space(6.0);
            self.model_picker(ui);
        });
        let about = "Only works without the cable. Counts from the last key you press.";
        row(ui, "Turn the lights off after", about, |ui, label| {
            let value = &mut snapshot.stored.settings[Setting::Sleep.offset()];
            let slider = Slider::new(value, 0..=30)
                .custom_formatter(|value, _| Setting::Sleep.describe(value as u8));
            let slider = ui.add(slider).labelled_by(label.id);
            self.send_when_set(Setting::Sleep, &slider, snapshot);
        });
        let about = "1 is fastest. Use a higher number if keys repeat by themselves.";
        row(ui, "Key response", about, |ui, label| {
            let value = &mut snapshot.stored.settings[Setting::Response.offset()];
            let slider = ui.add(Slider::new(value, 1..=5)).labelled_by(label.id);
            self.send_when_set(Setting::Response, &slider, snapshot);
        });
        let about = "The keyboard's screen can show the time.";
        row(ui, "Clock on the screen", about, |ui, _| {
            if ui.button("Set to this computer's time").clicked() {
                self.send(Task::SetClock);
            }
        });
        let about = "A file with your keys, lighting, macros and settings, but not the picture \
                     on the screen.";
        row(ui, "Backup", about, |ui, _| {
            if ui.button("Save backup").clicked() {
                self.worker.choose(Purpose::SaveBackup);
            }
            if ui.button("Restore a backup").clicked() {
                self.worker.choose(Purpose::Restore);
            }
        });
        ui.add_space(4.0);
        let firmware = snapshot.info.firmware;
        hint(ui, format!("Keyboard software version {firmware}"));
    }

    /// Sends a slider's value once it is let go.
    fn send_when_set(&mut self, setting: Setting, slider: &Response, snapshot: &Snapshot) {
        if slider.drag_stopped() || (slider.changed() && !slider.dragged()) {
            let value = snapshot.stored.settings[setting.offset()];
            self.send(Task::Set(setting, value));
        }
    }
}

/// A setting with its name and explanation at the left. `add` gets the name's label.
fn row(ui: &mut Ui, name: &str, about: &str, add: impl FnOnce(&mut Ui, Response)) {
    panel(ui, |ui| {
        let area = ui.available_rect_before_wrap();
        let (left, right) = area.split_left_right_at_fraction(0.55);
        let down = Layout::top_down(Align::Min);
        let mut text = ui.new_child(UiBuilder::new().max_rect(left).layout(down));
        let label = text.label(name);
        hint(&mut text, about);
        let height = text.min_rect().height();
        let mut right = right;
        right.set_height(height);
        let across = Layout::left_to_right(Align::Center);
        let mut controls = ui.new_child(UiBuilder::new().max_rect(right).layout(across));
        controls.add_space(24.0);
        add(&mut controls, label);
        let used = text.min_rect().union(controls.min_rect());
        ui.advance_cursor_after_rect(used);
    });
}
