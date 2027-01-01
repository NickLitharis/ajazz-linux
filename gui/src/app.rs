//! The window: tabs, connection, messages, and the state they share.

use std::path::PathBuf;

use ak820::hidraw::Link;
use ak820::lighting::Change;
use ak820::session::Snapshot;
use eframe::egui::{
    self, Align, CentralPanel, Id, Layout, Modal, Panel, ProgressBar, RichText, ScrollArea, Ui,
    ViewportCommand,
};

use crate::keys_tab::KeysTab;
use crate::lighting_tab::LightingTab;
use crate::macros_tab::MacrosTab;
use crate::profiles_tab::ProfilesTab;
use crate::screen_tab::ScreenTab;
use crate::text::sentence;
use crate::worker::{Event, Purpose, Task, Worker};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Lighting,
    Keys,
    Macros,
    Screen,
    Profiles,
    Settings,
}

const TABS: [(Tab, &str); 6] = [
    (Tab::Lighting, "Lighting"),
    (Tab::Keys, "Keys"),
    (Tab::Macros, "Macros"),
    (Tab::Screen, "Screen"),
    (Tab::Profiles, "Profiles"),
    (Tab::Settings, "Settings"),
];

/// A task during which nothing else can be changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Busy {
    Music,
    /// The part that has been sent.
    Picture(f32),
}

pub struct App {
    pub worker: Worker,
    /// What the keyboard holds, or the reason why that is unknown.
    pub snapshot: Result<Box<Snapshot>, String>,
    /// Tasks that have not ended.
    pending: usize,
    pub busy: Option<Busy>,
    pub message: Option<Result<String, String>>,
    pub tab: Tab,
    /// Lighting changes that wait for the mouse button to be released.
    pub unsent: Change,
    /// A backup that waits for a yes.
    restoring: Option<PathBuf>,
    /// Asking whether to close the window without saving the macros.
    closing: bool,
    pub lighting: LightingTab,
    pub keys: KeysTab,
    pub macros: MacrosTab,
    pub screen: ScreenTab,
    pub profiles: ProfilesTab,
}

impl App {
    pub fn new(worker: Worker) -> Self {
        let mut app = Self {
            worker,
            snapshot: Err(String::new()),
            pending: 0,
            busy: None,
            message: None,
            tab: Tab::Lighting,
            unsent: Change::default(),
            restoring: None,
            closing: false,
            lighting: LightingTab::default(),
            keys: KeysTab::default(),
            macros: MacrosTab::default(),
            screen: ScreenTab::default(),
            profiles: ProfilesTab::default(),
        };
        app.send(Task::Reload);
        app
    }

    pub fn send(&mut self, task: Task) {
        match task {
            Task::Music(_) => self.busy = Some(Busy::Music),
            Task::SendPicture(_) => self.busy = Some(Busy::Picture(0.0)),
            _ => {}
        }
        self.message = None;
        self.pending += 1;
        self.worker.send(task);
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Done(outcome, snapshot) => {
                self.pending -= 1;
                // Nothing can be sent after a busy task, so it is always the last one.
                if self.pending == 0 {
                    self.busy = None;
                }
                match outcome {
                    Ok(text) if text.is_empty() => {}
                    outcome => self.message = Some(outcome),
                }
                // While more changes are on their way, the window is ahead of the keyboard.
                if self.pending == 0 {
                    self.snapshot = snapshot;
                    if let Ok(snapshot) = &mut self.snapshot {
                        if !snapshot.macros_damaged && snapshot.unfinished.is_none() {
                            self.macros.follow(&snapshot.stored.macros);
                        }
                        let lighting = &mut snapshot.stored.lighting;
                        if let Ok(ahead) = lighting.with(&self.unsent) {
                            *lighting = ahead;
                        }
                    }
                }
            }
            Event::Replugged if self.pending == 0 => self.send(Task::Reload),
            Event::Replugged => {}
            Event::Lights(lights) => self.lighting.live = lights,
            Event::Progress(part) => self.busy = Some(Busy::Picture(part)),
            Event::Chosen(Purpose::SaveBackup, path) => self.send(Task::Backup(path)),
            Event::Chosen(Purpose::Restore, path) => self.restoring = Some(path),
            Event::Chosen(Purpose::Picture, path) => self.load_picture(path),
            Event::Picture(result) => self.screen.set(result),
        }
    }

    pub fn load_picture(&mut self, path: PathBuf) {
        if let Ok(snapshot) = &self.snapshot {
            self.screen.start(&path);
            let max = snapshot.info.screen_max_frames.into();
            self.worker.load_picture(path, max);
        }
    }

    fn top_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (tab, name) in TABS {
                let text = RichText::new(name).size(16.0);
                ui.selectable_value(&mut self.tab, tab, text);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let idle = self.pending == 0;
                if ui.add_enabled(idle, egui::Button::new("Reload")).clicked() {
                    self.send(Task::Reload);
                }
                match &self.snapshot {
                    Err(_) => ui.label(if idle { "Not connected" } else { "Connecting" }),
                    Ok(snapshot) => ui.label(match (snapshot.link, snapshot.info.battery_level) {
                        (Link::Cable, _) => "Connected by cable".into(),
                        (Link::Receiver, 0) => "Connected wirelessly".into(),
                        (Link::Receiver, level) => {
                            format!("Connected wirelessly, battery {level}%")
                        }
                    }),
                };
            });
        });
    }

    fn bottom_bar(&mut self, ui: &mut Ui) {
        // Keeps the rest of the window still when a button appears here.
        ui.set_min_height(ui.spacing().interact_size.y);
        match self.busy {
            Some(Busy::Music) => {
                ui.horizontal(|ui| {
                    ui.label("Showing music on the keys.");
                    if ui.button("Stop music").clicked() {
                        self.worker.stop_music();
                    }
                });
            }
            Some(Busy::Picture(part)) => {
                ui.horizontal(|ui| {
                    ui.label("Sending the picture. Keep the cable connected.");
                    ui.add(ProgressBar::new(part).show_percentage());
                });
            }
            None => match &self.message {
                None => {
                    ui.label("");
                }
                Some(Ok(text)) => {
                    ui.label(text);
                }
                Some(Err(text)) => {
                    ui.colored_label(ui.visuals().error_fg_color, sentence(text));
                }
            },
        }
    }

    fn damage_notice(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let color = ui.visuals().warn_fg_color;
        if let Some(path) = &snapshot.unfinished {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    color,
                    "A macro change was interrupted. Your macros may be damaged.",
                );
                if ui.button("Repair macros").clicked() {
                    self.restoring = Some(path.clone());
                }
            });
        } else if snapshot.macros_damaged {
            ui.colored_label(
                color,
                "The macros are damaged. Restore a backup in Settings to repair them.",
            );
        }
    }

    fn confirm_restore(&mut self, ui: &Ui) {
        let Some(path) = self.restoring.clone() else {
            return;
        };
        let modal = Modal::new(Id::unique("restore")).show(ui.ctx(), |ui| {
            ui.set_width(420.0);
            ui.heading("Restore this backup?");
            ui.label(path.display().to_string());
            ui.label(
                "Your keys, lighting, macros and settings go back to how they were when it \
                 was saved. Anything you changed since then is lost.",
            );
            ui.horizontal(|ui| {
                if ui.button("Restore backup").clicked() {
                    self.send(Task::Restore(path));
                    ui.close();
                }
                if ui.button("Cancel").clicked() {
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            self.restoring = None;
        }
    }

    fn confirm_close(&mut self, ui: &Ui) {
        if !self.closing {
            return;
        }
        let modal = Modal::new(Id::unique("close")).show(ui.ctx(), |ui| {
            ui.set_width(420.0);
            ui.heading("Close without saving?");
            ui.label("You have macros that are not saved on the keyboard. Closing loses them.");
            ui.horizontal(|ui| {
                if ui.button("Keep editing").clicked() {
                    self.macros.open_unsaved();
                    self.tab = Tab::Macros;
                    ui.close();
                }
                if ui.button("Close without saving").clicked() {
                    self.macros = MacrosTab::default();
                    ui.send_viewport_cmd(ViewportCommand::Close);
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            self.closing = false;
        }
    }

    fn disconnected(&mut self, ui: &mut Ui, problem: &str) {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            if self.pending > 0 {
                ui.label("Reading the keyboard");
                return;
            }
            ui.heading("Cannot reach the keyboard");
            ui.label(sentence(problem));
            ui.label("This window connects by itself when you plug the keyboard in.");
            if ui.button("Try again").clicked() {
                self.send(Task::Reload);
            }
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Some(event) = self.worker.event() {
            self.handle(event);
        }
        let closing = ctx.input(|input| input.viewport().close_requested());
        // Half a picture would stay on the screen.
        let sending = matches!(self.busy, Some(Busy::Picture(_)));
        if closing && (sending || self.macros.unsaved().is_some()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = !sending;
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        Panel::top("tabs").show(ui, |ui| {
            ui.add_space(6.0);
            self.top_bar(ui);
            ui.add_space(4.0);
        });
        Panel::bottom("messages").show(ui, |ui| {
            ui.add_space(4.0);
            self.bottom_bar(ui);
            ui.add_space(4.0);
        });
        CentralPanel::default().show(ui, |ui| {
            // Taken out while the tabs use it, because they also change the rest of `self`.
            let mut taken = std::mem::replace(&mut self.snapshot, Err(String::new()));
            match &mut taken {
                Err(problem) => self.disconnected(ui, problem),
                Ok(snapshot) => {
                    let free = self.busy.is_none();
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        ui.add_enabled_ui(free, |ui| {
                            self.damage_notice(ui, snapshot);
                            match self.tab {
                                Tab::Lighting => self.lighting_tab(ui, snapshot),
                                Tab::Keys => self.keys_tab(ui, snapshot),
                                Tab::Macros => self.macros_tab(ui, snapshot),
                                Tab::Screen => self.screen_tab(ui, snapshot),
                                Tab::Profiles => self.profiles_tab(ui, snapshot),
                                Tab::Settings => self.settings_tab(ui, snapshot),
                            }
                        });
                    });
                }
            }
            self.snapshot = taken;
        });
        self.confirm_restore(ui);
        self.confirm_close(ui);
        self.confirm_profile(ui);
        // Dragging a slider or a color makes many changes; only the last one is sent.
        if self.unsent != Change::default() && !ui.input(|input| input.pointer.any_down()) {
            let change = std::mem::take(&mut self.unsent);
            self.send(Task::Light(change));
        }
    }
}
