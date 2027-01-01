//! Named setups to switch between.

use ak820::profiles::{self, Profile};
use ak820::session::Snapshot;
use eframe::egui::{Button, Grid, Id, Key, Modal, RichText, TextEdit, Ui};

use crate::app::App;
use crate::text::sentence;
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
                let save = ui.add_enabled(problem.is_none(), Button::new("Save profile"));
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
        ui.add_space(8.0);
        ui.label(
            "A profile holds your keys, lighting, macros and settings, but not the picture on \
             the screen. Profiles are kept on this computer.",
        );
        ui.add_space(8.0);
        // The one in use, and whether the keyboard still holds the same.
        let current = snapshot.current_profile();
        if !snapshot.profiles.is_empty() {
            Grid::new("profiles")
                .num_columns(3)
                .spacing([24.0, 10.0])
                .show(ui, |ui| {
                    for profile in &snapshot.profiles {
                        let name = &profile.name;
                        let in_use = current.is_some_and(|current| current.name == *name);
                        let same = snapshot.holds(profile);
                        ui.label(RichText::new(name).strong());
                        match &profile.saved {
                            Err(problem) => {
                                let color = ui.visuals().error_fg_color;
                                ui.colored_label(color, "Damaged").on_hover_text(problem);
                            }
                            Ok(_) if in_use && same => {
                                ui.label("In use");
                            }
                            Ok(_) if in_use => {
                                ui.label("In use, with changes");
                            }
                            Ok(_) => {
                                ui.label("");
                            }
                        }
                        ui.horizontal(|ui| {
                            let usable = profile.saved.is_ok() && !(in_use && same);
                            let text = if in_use { "Undo changes" } else { "Use" };
                            if usable && ui.button(text).clicked() {
                                self.ask_to_use(name, snapshot);
                            }
                            if in_use && !same && ui.button("Save changes").clicked() {
                                self.send(Task::SaveProfile(name.clone()));
                            }
                            if ui.button("Delete").clicked() {
                                self.profiles.asking = Some(Question::Delete(name.clone()));
                            }
                        });
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            ui.separator();
        }

        ui.label("Save how your keyboard is now as a new profile:");
        if let Some(task) = self.profiles.new_profile(ui, &snapshot.profiles) {
            self.send(task);
        }
    }

    /// Opens the window that `confirm_profile` shows.
    pub fn ask_to_save(&mut self) {
        self.profiles.asking = Some(Question::Save);
    }

    /// Uses a profile at once if nothing gets lost.
    fn ask_to_use(&mut self, name: &str, snapshot: &Snapshot) {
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
                                .button(format!("Save changes in {changed} first"))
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
