//! Named setups to switch between.

use ak820::keyboard::Backup;
use ak820::keys::{self, Layer};
use ak820::profiles::{self, Profile};
use ak820::session::Snapshot;
use eframe::egui::{Align, Id, Key, Layout, Modal, TextEdit, Ui};

use crate::app::App;
use crate::keys_tab::is_changed;
use crate::text::{pretty, sentence};
use crate::theme::{hint, panel, primary};
use crate::worker::Task;

#[derive(Default)]
pub struct ProfilesTab {
    /// The name for a new profile.
    name: String,
    asking: Option<Question>,
}

enum Question {
    /// How to save what the keyboard holds now.
    Save,
    /// The profile to use, and the current one if it has changed.
    Switch(String, Option<String>),
    Delete(String),
}

impl ProfilesTab {
    /// Asks for a name. Returns what to do once the user has chosen one.
    fn new_profile(&mut self, ui: &mut Ui, existing: &[Profile]) -> Option<Task> {
        let (chosen, problem) = ui
            .horizontal(|ui| {
                let label = ui.label("Name");
                let field = TextEdit::singleline(&mut self.name).desired_width(220.0);
                let field = ui.add(field).labelled_by(label.id);
                let name = self.name.trim();
                let taken = existing.iter().any(|profile| profile.name == name);
                let problem = match profiles::check(name) {
                    _ if name.is_empty() => Some(String::new()),
                    Ok(()) if taken => Some("You already have a profile with this name.".into()),
                    checked => checked.err().map(|problem| sentence(&problem)),
                };
                let save = ui.add_enabled(problem.is_none(), primary("Save profile"));
                let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                (save.clicked() || enter, problem)
            })
            .inner;
        // Below the field, because a narrow window has no room beside it.
        if let Some(problem) = problem {
            ui.label(problem);
            return None;
        }
        chosen.then(|| Task::SaveProfile(std::mem::take(&mut self.name).trim().to_owned()))
    }
}

impl App {
    pub fn profiles_tab(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        ui.heading("Switch between setups");
        ui.label(
            "A profile holds your keys, lighting, macros and settings, but not the picture on \
             the screen. Profiles are kept on this computer.",
        );
        ui.add_space(8.0);
        // The one in use, and whether the keyboard still holds the same.
        let current = snapshot.current_profile();
        for profile in &snapshot.profiles {
            let in_use = current.is_some_and(|current| current.name == profile.name);
            panel(ui, |ui| {
                ui.horizontal(|ui| self.profile_row(ui, snapshot, profile, in_use));
                if let Ok(saved) = &profile.saved {
                    hint(ui, summary(saved, &snapshot.default_fn_keys));
                }
            });
        }
        if snapshot.profiles.is_empty() {
            panel(ui, |ui| {
                ui.heading("You have no profiles yet");
                ui.label(
                    "Say you want red lights and two macros for games, and quiet white lights \
                     for work. Set the keyboard up for games and save it below as Games. Then \
                     change it for work and save that as Work. From then on, one click switches.",
                );
            });
        }
        panel(ui, |ui| {
            ui.label("Save how your keyboard is now as a new profile:");
            if let Some(task) = self.profiles.new_profile(ui, &snapshot.profiles) {
                self.send(task);
            }
        });
    }

    fn profile_row(&mut self, ui: &mut Ui, snapshot: &Snapshot, profile: &Profile, in_use: bool) {
        let name = &profile.name;
        let same = snapshot.holds(profile);
        ui.heading(name);
        match &profile.saved {
            Err(problem) => {
                let color = ui.visuals().error_fg_color;
                ui.colored_label(color, "Damaged").on_hover_text(problem);
            }
            Ok(_) if in_use && same => {
                hint(ui, "In use");
            }
            Ok(_) if in_use => {
                hint(ui, "In use, with changes");
            }
            Ok(_) => {}
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("Delete").clicked() {
                self.profiles.asking = Some(Question::Delete(name.clone()));
            }
            let usable = profile.saved.is_ok() && !(in_use && same);
            if usable && in_use {
                if ui.button("Undo changes").clicked() {
                    self.ask_to_use(name, snapshot);
                }
                if ui.add(primary("Save changes")).clicked() {
                    self.send(Task::SaveProfile(name.clone()));
                }
            } else if usable && ui.add(primary("Use")).clicked() {
                self.ask_to_use(name, snapshot);
            }
        });
    }

    /// Opens the window that `confirm_profile` shows.
    pub fn ask_to_save(&mut self) {
        self.profiles.asking = Some(Question::Save);
    }

    /// Uses a profile at once if nothing gets lost.
    pub fn ask_to_use(&mut self, name: &str, snapshot: &Snapshot) {
        if snapshot.profiles.iter().any(|p| snapshot.holds(p)) {
            self.send(Task::UseProfile {
                name: name.into(),
                keep: None,
            });
            return;
        }
        let changed = snapshot
            .current_profile()
            .filter(|current| current.name != name)
            .map(|current| current.name.clone());
        self.profiles.asking = Some(Question::Switch(name.into(), changed));
    }

    pub fn confirm_profile(&mut self, ui: &Ui) {
        let Some(question) = self.profiles.asking.take() else {
            return;
        };
        let Ok(snapshot) = &self.snapshot else {
            return; // Unplugged in the meantime.
        };
        let mut task = None;
        let modal = Modal::new(Id::unique("profile")).show(ui.ctx(), |ui| {
            ui.set_width(440.0);
            match &question {
                Question::Save => {
                    ui.heading("Save profile");
                    ui.label("A profile holds your keys, lighting, macros and settings.");
                    let changed = snapshot
                        .current_profile()
                        .filter(|current| !snapshot.holds(current));
                    if let Some(Profile { name, .. }) = changed {
                        ui.add_space(4.0);
                        if ui.button(format!("Save changes in {name}")).clicked() {
                            task = Some(Task::SaveProfile(name.clone()));
                        }
                        ui.add_space(4.0);
                        ui.label("Or save it as a new profile:");
                    }
                    if let Some(new) = self.profiles.new_profile(ui, &snapshot.profiles) {
                        task = Some(new);
                    }
                    if ui.button("Cancel").clicked() {
                        ui.close();
                    }
                }
                Question::Switch(name, changed) => {
                    let switch = |keep| {
                        let name = name.clone();
                        Some(Task::UseProfile { name, keep })
                    };
                    ui.heading(format!("Switch to {name}?"));
                    ui.label("What your keyboard holds now is not saved in a profile.");
                    ui.horizontal(|ui| {
                        if let Some(changed) = changed
                            && ui
                                .add(primary(&format!("Save changes in {changed} first")))
                                .clicked()
                        {
                            task = switch(Some(changed.clone()));
                        }
                        if ui.button("Lose changes").clicked() {
                            task = switch(None);
                        }
                        if ui.button("Cancel").clicked() {
                            ui.close();
                        }
                    });
                }
                Question::Delete(name) => {
                    ui.heading(format!("Delete {name}?"));
                    ui.label("Your keyboard stays as it is now.");
                    ui.horizontal(|ui| {
                        if ui.button("Delete profile").clicked() {
                            task = Some(Task::DeleteProfile(name.clone()));
                        }
                        if ui.button("Cancel").clicked() {
                            ui.close();
                        }
                    });
                }
            }
        });
        if let Some(task) = task {
            self.send(task);
        } else if !modal.should_close() {
            self.profiles.asking = Some(question);
        }
    }
}

/// What a profile holds, such as `Breathing, 3 changed keys, 1 macro`.
fn summary(saved: &Backup, default_fn_keys: &[u8]) -> String {
    let effect = match saved.lighting.effect().map(|effect| effect.name) {
        None => "Lights off".into(),
        Some("custom") => "Own colors".into(),
        Some(name) => pretty(&name.replace('-', " ")),
    };
    let count = |count: usize, thing: &str| match count {
        1 => format!("1 {thing}"),
        count => format!("{count} {thing}s"),
    };
    let keys = [Layer::Base, Layer::Fn]
        .into_iter()
        .flat_map(keys::on_layer);
    let changed = keys.filter(|key| is_changed(saved, default_fn_keys, *key));
    let (changed, macros) = (changed.count(), saved.macros.len());
    let (changed, macros) = (count(changed, "changed key"), count(macros, "macro"));
    format!("{effect}, {changed}, {macros}")
}
