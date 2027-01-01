//! The window: the menu at the side, messages, and the state the pages share.

use std::path::PathBuf;
use std::time::Duration;

use ak820::hidraw::Link;
use ak820::lighting::Change;
use ak820::session::Snapshot;
use eframe::egui::{
    self, Align, Button, CentralPanel, FontId, Frame, Id, Layout, Margin, Modal, Panel, Popup,
    ProgressBar, RectAlign, Role, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui,
    ViewportCommand, WidgetInfo, vec2,
};

use crate::icons;
use crate::keyboard_view::{self, Look};
use crate::keys_tab::KeysTab;
use crate::lighting_tab::LightingTab;
use crate::macros_tab::MacrosTab;
use crate::models::{self, Model};
use crate::profiles_tab::ProfilesTab;
use crate::screen_tab::ScreenTab;
use crate::text::sentence;
use crate::theme::{self, hint, primary};
use crate::worker::{Event, Purpose, Task, Worker};
use ak820::apps::Apps;
use ak820::names::Names;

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

/// A task that takes long.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Busy {
    Music,
    /// The part that has been sent.
    Picture(f32),
}

/// Music lights that stay dark this long mean that nothing is playing, in seconds.
const QUIET: f64 = 2.0;

pub struct App {
    pub worker: Worker,
    /// How to draw the keyboard.
    pub model: &'static Model,
    /// Remembers the model.
    pub model_file: Option<PathBuf>,
    /// What the keyboard holds, or the reason why that is unknown.
    pub snapshot: Result<Box<Snapshot>, String>,
    /// Tasks that have not ended.
    pending: usize,
    pub busy: Option<Busy>,
    /// The music was told to stop, but has not yet.
    pub stopping: bool,
    /// When music was last heard, in the window's time.
    heard: Option<f64>,
    pub message: Option<Result<String, String>>,
    /// When the message appeared, in the window's time.
    said: Option<f64>,
    /// What takes back the last change, if it can be.
    undo: Option<Task>,
    pub tab: Tab,
    /// The page that was drawn last.
    shown: Tab,
    /// Lighting changes that wait for the mouse button to be released.
    pub unsent: Change,
    /// A backup that waits for a yes.
    restoring: Option<PathBuf>,
    /// Asking whether to close the window without saving the macros.
    closing: bool,
    pub lighting: LightingTab,
    pub keys: KeysTab,
    pub macros: MacrosTab,
    pub names: Names,
    /// What macros can open.
    pub apps: Apps,
    pub screen: ScreenTab,
    pub profiles: ProfilesTab,
}

impl App {
    pub fn new(worker: Worker, model_file: Option<PathBuf>, names_file: Option<PathBuf>) -> Self {
        let mut app = Self {
            worker,
            model: model_file
                .as_deref()
                .map_or(&models::MODELS[0], models::chosen),
            model_file,
            snapshot: Err(String::new()),
            pending: 0,
            busy: None,
            stopping: false,
            heard: None,
            message: None,
            said: None,
            undo: None,
            tab: Tab::Lighting,
            shown: Tab::Lighting,
            unsent: Change::default(),
            restoring: None,
            closing: false,
            lighting: LightingTab::default(),
            keys: KeysTab::default(),
            macros: MacrosTab::default(),
            names: Names::open(names_file),
            apps: Apps::default(),
            screen: ScreenTab::default(),
            profiles: ProfilesTab::default(),
        };
        app.send(Task::Reload);
        app
    }

    /// Starts a task. Music ends first, because nothing else can use the keyboard meanwhile.
    pub fn send(&mut self, task: Task) {
        self.stop_music();
        match task {
            Task::Music(_) => {
                self.busy = Some(Busy::Music);
                self.heard = None;
                self.lighting.live = None;
            }
            Task::SendPicture(_) => self.busy = Some(Busy::Picture(0.0)),
            _ => {}
        }
        self.message = None;
        self.undo = None;
        self.pending += 1;
        self.worker.send(task);
    }

    /// Starts a task that `undo` takes back.
    pub fn send_with_undo(&mut self, task: Task, undo: Task) {
        self.send(task);
        self.undo = Some(undo);
    }

    pub fn stop_music(&mut self) {
        if self.busy == Some(Busy::Music) {
            self.worker.stop_music();
            self.busy = None;
            self.stopping = true;
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Done(outcome, snapshot) => {
                self.pending -= 1;
                // A task sent after music stops it, so the busy one is always the last one.
                if self.pending == 0 {
                    self.busy = None;
                    self.stopping = false;
                }
                if outcome.is_err() {
                    self.undo = None;
                }
                match outcome {
                    Ok(text) if text.is_empty() => {}
                    outcome => {
                        self.message = Some(outcome);
                        self.said = None;
                    }
                }
                // While more changes are on their way, the window is ahead of the keyboard.
                if self.pending == 0 {
                    self.snapshot = snapshot;
                    if let Ok(snapshot) = &mut self.snapshot {
                        if !snapshot.macros_damaged && snapshot.unfinished.is_none() {
                            self.macros.follow(&snapshot.stored.macros, &self.apps);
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
            Event::Picture(path, fit, result) => self.screen.set(&path, fit, result),
            Event::Apps(apps) => self.apps = apps,
        }
    }

    pub fn load_picture(&mut self, path: PathBuf) {
        if let Ok(snapshot) = &self.snapshot {
            let max = snapshot.info.screen_max_frames;
            self.screen.start(path, &self.worker, max);
        }
    }

    fn side(&mut self, ui: &mut Ui, snapshot: &Result<Box<Snapshot>, String>) {
        ui.heading("AK820 Pro");
        let idle = self.pending == 0;
        hint(
            ui,
            match snapshot {
                Err(_) if idle => "Not connected".into(),
                Err(_) => "Connecting".to_owned(),
                Ok(snapshot) => match (snapshot.link, snapshot.info.battery_level) {
                    (Link::Cable, _) => "Connected by cable".into(),
                    (Link::Receiver, 0) => "Connected wirelessly".into(),
                    (Link::Receiver, level) => format!("Wireless, battery {level}%"),
                },
            },
        );
        ui.add_space(12.0);
        for (tab, name) in TABS {
            self.menu_entry(ui, tab, name);
        }
        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
            let full = vec2(ui.available_width(), 0.0);
            let reload = Button::new("Reload").min_size(full);
            let reload = ui.add_enabled(idle, reload);
            if reload.on_hover_text("Read the keyboard again").clicked() {
                self.send(Task::Reload);
            }
            // The Profiles page has all of this already.
            if let Ok(snapshot) = snapshot
                && self.tab != Tab::Profiles
            {
                let free = !matches!(self.busy, Some(Busy::Picture(_)));
                ui.add_enabled_ui(free, |ui| self.profile(ui, snapshot));
            }
        });
    }

    fn menu_entry(&mut self, ui: &mut Ui, tab: Tab, name: &str) {
        let size = vec2(ui.available_width(), 40.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let chosen = self.tab == tab;
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, name));
        if response.clicked() {
            self.tab = tab;
        }
        let (fill, color, font) = if chosen {
            (theme::LAVENDER, theme::INK, theme::strong(14.5))
        } else if response.hovered() {
            let color = ui.visuals().text_color();
            (theme::CONTROL, color, FontId::proportional(14.5))
        } else {
            (theme::PANEL, theme::MUTED, FontId::proportional(14.5))
        };
        let painter = ui.painter();
        painter.rect_filled(rect, 10.0, fill);
        if response.has_focus() {
            let stroke = Stroke::new(2.0, ui.visuals().text_color());
            painter.rect_stroke(rect, 10.0, stroke, StrokeKind::Inside);
        }
        let middle = rect.left_center();
        icons::draw(painter, middle + vec2(22.0, 0.0), tab, color);
        let at = middle + vec2(44.0, 0.0);
        painter.text(at, egui::Align2::LEFT_CENTER, name, font, color);
    }

    /// Switches between profiles on any page. Drawn from the bottom up.
    fn profile(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let full = vec2(ui.available_width(), 0.0);
        let save = Button::new("Save profile").min_size(full);
        if ui.add(save).clicked() {
            self.ask_to_save();
        }
        if snapshot.profiles.is_empty() {
            return;
        }
        let current = snapshot.current_profile();
        let name = current.map_or("Choose a profile", |current| &current.name);
        let button = ui.add(Button::new(name).truncate().min_size(full));
        let menu = Popup::menu(&button).align(RectAlign::TOP_START);
        menu.width(button.rect.width()).show(|ui| {
            let list = ScrollArea::vertical().max_height(360.0);
            list.auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().button_padding = vec2(10.0, 6.0);
                for profile in &snapshot.profiles {
                    let in_use = current.is_some_and(|current| current.name == profile.name);
                    let entry = Button::selectable(in_use, &*profile.name).truncate();
                    let usable = profile.saved.is_ok();
                    if ui.add_enabled(usable, entry).clicked() && !in_use {
                        self.ask_to_use(&profile.name, snapshot);
                    }
                }
            });
        });
        let arrow = button.rect.right_center() - vec2(14.0, 0.0);
        let points = [vec2(-4.0, -2.0), vec2(4.0, -2.0), vec2(0.0, 3.0)].map(|at| arrow + at);
        let color = ui.visuals().text_color();
        let arrow = Shape::convex_polygon(points.into(), color, Stroke::NONE);
        ui.painter().add(arrow);
        let changed = current.is_some_and(|current| !snapshot.holds(current));
        hint(
            ui,
            match changed {
                true => "Profile (changed)",
                false => "Profile",
            },
        );
    }

    /// Takes away messages that are no longer news.
    fn forget_message(&mut self, ui: &Ui) {
        if self.tab != self.shown {
            self.shown = self.tab;
            if self.undo.is_none() {
                self.message = None;
            }
        }
        if let Some(Ok(_)) = self.message {
            let now = ui.input(|input| input.time);
            let age = now - *self.said.get_or_insert(now);
            let left = if self.undo.is_some() { 30.0 } else { 6.0 } - age;
            if left <= 0.0 {
                self.message = None;
                self.undo = None;
            } else {
                let left = Duration::from_secs_f64(left);
                ui.ctx().request_repaint_after(left);
            }
        }
    }

    /// Shows a message that no task brought.
    pub fn say(&mut self, message: Result<String, String>) {
        self.message = Some(message);
        self.said = None;
    }

    fn bottom_bar(&mut self, ui: &mut Ui) {
        self.forget_message(ui);
        // Keeps the rest of the window still when a button appears here.
        ui.set_min_height(ui.spacing().interact_size.y);
        match self.busy {
            Some(Busy::Music) => {
                ui.horizontal(|ui| {
                    let now = ui.input(|input| input.time);
                    let lights = self.lighting.live.iter().flatten();
                    if self.heard.is_none() || lights.flatten().any(|part| *part > 0) {
                        self.heard = Some(now);
                    }
                    let quiet = self.heard.is_some_and(|heard| now - heard > QUIET);
                    ui.label(match quiet {
                        true => "No sound is playing on this computer. Play some music.",
                        false => "Showing music on the keys. Any change you make stops it.",
                    });
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                    // The Lighting page has this button already.
                    if self.tab != Tab::Lighting && ui.button("Stop music").clicked() {
                        self.stop_music();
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
                    let undo = ui.horizontal(|ui| {
                        ui.label(text);
                        let possible = self.undo.is_some() && self.pending == 0;
                        possible && ui.button("Undo").clicked()
                    });
                    if undo.inner
                        && let Some(task) = self.undo.take()
                    {
                        self.send(task);
                    }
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
                if ui.add(primary("Restore backup")).clicked() {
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
            let macros = self.macros.unsaved().is_some();
            ui.label(match macros {
                true => "You have macros that are not saved on the keyboard. Closing loses them.",
                false => "You have keys that are not saved on the keyboard. Closing loses them.",
            });
            ui.horizontal(|ui| {
                if ui.add(primary("Keep editing")).clicked() {
                    if macros {
                        self.macros.open_unsaved();
                    }
                    self.tab = if macros { Tab::Macros } else { Tab::Keys };
                    ui.close();
                }
                if ui.button("Close without saving").clicked() {
                    self.macros = MacrosTab::default();
                    self.keys = KeysTab::default();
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
        ui.scope(|ui| {
            ui.disable();
            ui.set_opacity(0.3);
            keyboard_view::show(ui, self.model, false, |_, _| Look::default());
        });
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            if self.pending > 0 {
                ui.heading("Reading the keyboard");
                return;
            }
            ui.heading("Cannot reach the keyboard");
            ui.label(sentence(problem));
            hint(
                ui,
                "This window connects by itself when you plug the keyboard in.",
            );
            ui.add_space(4.0);
            if ui.add(primary("Try again")).clicked() {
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
        if closing && (sending || self.macros.unsaved().is_some() || self.keys.unsaved()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = !sending;
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // Taken out while the pages use it, because they also change the rest of `self`.
        let mut taken = std::mem::replace(&mut self.snapshot, Err(String::new()));
        let side = Frame::new().fill(theme::PANEL).inner_margin(16);
        Panel::left("menu")
            .frame(side)
            .resizable(false)
            .show_separator_line(false)
            .exact_size(204.0)
            .show(ui, |ui| self.side(ui, &taken));
        let night = ui.visuals().panel_fill;
        let messages = Frame::new().fill(night).inner_margin(Margin {
            left: 24,
            right: 24,
            top: 4,
            bottom: 8,
        });
        Panel::bottom("messages")
            .frame(messages)
            .show_separator_line(false)
            .show(ui, |ui| self.bottom_bar(ui));
        let page = Frame::new().fill(night).inner_margin(Margin {
            left: 20,
            right: 4,
            top: 20,
            bottom: 0,
        });
        CentralPanel::default()
            .frame(page)
            .show(ui, |ui| match &mut taken {
                Err(problem) => self.disconnected(ui, problem),
                Ok(snapshot) => {
                    let free = !matches!(self.busy, Some(Busy::Picture(_)));
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        // Room for the scroll bar.
                        ui.set_max_width(ui.available_width() - 16.0);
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
            });
        self.snapshot = taken;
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
