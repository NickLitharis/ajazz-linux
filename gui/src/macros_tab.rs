//! The list of macros and the step editor.

use std::collections::BTreeMap;

use ak820::apps::Apps;
use ak820::macros::SLOTS;
use ak820::names::MAX_NAME;
use ak820::session::Snapshot;
use eframe::egui::{Align, Button, DragValue, Layout, TextEdit, Ui, vec2};

use crate::app::App;
use crate::keys_tab::{modifier_buttons, named_picker, picker};
use crate::steps::{self, Step};
use crate::text::{self, sentence};
use crate::theme::{hint, panel, primary};
use crate::worker::Task;

/// The width of the list.
const LIST: f32 = 270.0;

const NO_APPS: &str = "Only works on the Cinnamon desktop of Linux Mint";

#[derive(Default)]
pub struct MacrosTab {
    open: Option<usize>,
    /// Every macro that was opened, so that looking at another one loses nothing.
    drafts: BTreeMap<usize, Draft>,
}

struct Draft {
    name: String,
    /// The name when it was last saved.
    saved_name: String,
    steps: Vec<Step>,
    /// What the keyboard holds. `None` is a new macro.
    stored: Option<Vec<u8>>,
    /// A step whose text field gets the cursor.
    focus: Option<usize>,
}

impl Draft {
    fn new(step: Step) -> Self {
        Self {
            name: String::new(),
            saved_name: String::new(),
            steps: vec![step],
            stored: None,
            focus: Some(0),
        }
    }

    fn is_saved(&self) -> bool {
        self.stored.is_some()
            && self.name == self.saved_name
            && steps::store(&self.steps).ok() == self.stored
    }

    /// Follows what the keyboard holds now. Returns false if the macro was deleted.
    fn follow(&mut self, now: Option<&Vec<u8>>, apps: &Apps) -> bool {
        if now == self.stored.as_ref() {
            return true;
        }
        let Some(now) = now else {
            return false;
        };
        if self.is_saved() {
            self.steps = steps::read(now, apps);
        }
        self.stored = Some(now.clone());
        true
    }
}

impl MacrosTab {
    /// Follows what the keyboard holds now.
    pub fn follow(&mut self, stored: &[(usize, Vec<u8>)], apps: &Apps) {
        self.drafts
            .retain(|slot, draft| draft.follow(held(stored, *slot), apps));
    }

    /// The first macro with work that is not on the keyboard.
    pub fn unsaved(&self) -> Option<usize> {
        let empty = |step: &Step| matches!(step, Step::Text(text) if text.is_empty());
        self.drafts.iter().find_map(|(slot, draft)| {
            let blank = draft.name.is_empty() && draft.steps.iter().all(empty);
            let untouched = draft.stored.is_none() && blank;
            (!draft.is_saved() && !untouched).then_some(*slot)
        })
    }

    pub fn open_unsaved(&mut self) {
        self.open = self.unsaved();
    }
}

fn held(stored: &[(usize, Vec<u8>)], slot: usize) -> Option<&Vec<u8>> {
    stored
        .iter()
        .find_map(|(s, data)| (*s == slot).then_some(data))
}

impl App {
    /// What a macro is called where there is little room.
    pub fn macro_name(&self, snapshot: &Snapshot, slot: usize) -> String {
        let data = held(&snapshot.stored.macros, slot);
        let name = data.and_then(|data| self.names.get(data));
        name.map_or_else(|| format!("Macro {}", slot + 1), Into::into)
    }

    /// Its name, or else its number and what it does.
    pub fn macro_title(&self, snapshot: &Snapshot, slot: usize) -> String {
        let data = held(&snapshot.stored.macros, slot);
        let name = data.and_then(|data| self.names.get(data));
        let steps = data.map(|data| steps::read(data, &self.apps));
        let steps = steps.unwrap_or_default();
        steps::title(slot, name.unwrap_or_default(), &steps, &self.apps)
    }

    pub fn macros_tab(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let stored = &snapshot.stored.macros;
        if snapshot.macros_damaged || snapshot.unfinished.is_some() {
            ui.label("You can change macros again once they are repaired.");
            return;
        }
        ui.heading("Let one key do a whole series");
        ui.label("A macro types text, presses keys or opens apps for you.");
        ui.add_space(8.0);
        let tab = &mut self.macros;
        if tab.open.is_none() {
            let first = stored.iter().map(|(slot, _)| *slot).min();
            tab.open = first.or(tab.drafts.keys().next().copied());
        }
        ui.horizontal_top(|ui| {
            let down = Layout::top_down(Align::Min);
            ui.allocate_ui_with_layout(vec2(LIST, 0.0), down, |ui| {
                panel(ui, |ui| self.macro_list(ui, snapshot));
            });
            ui.add_space(4.0);
            let rest = vec2(ui.available_width(), 0.0);
            ui.allocate_ui_with_layout(rest, down, |ui| {
                panel(ui, |ui| self.macro_editor(ui, snapshot));
            });
        });
    }

    fn macro_list(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let held = |slot| held(&snapshot.stored.macros, slot);
        ui.with_layout(Layout::top_down_justified(Align::Min), |ui| {
            for slot in 0..SLOTS {
                let (title, saved) = match (self.macros.drafts.get(&slot), held(slot)) {
                    (None, None) => continue,
                    (None, Some(_)) => (self.macro_title(snapshot, slot), true),
                    (Some(draft), _) => {
                        let title = steps::title(slot, &draft.name, &draft.steps, &self.apps);
                        (title, draft.is_saved())
                    }
                };
                let name = match saved {
                    true => title,
                    false => format!("{title} (not saved)"),
                };
                let chosen = self.macros.open == Some(slot);
                if ui.add(Button::selectable(chosen, name).wrap()).clicked() {
                    self.macros.open = Some(slot);
                }
            }
            let MacrosTab { open, drafts } = &mut self.macros;
            let free = (0..SLOTS).find(|slot| held(*slot).is_none() && !drafts.contains_key(slot));
            if let Some(slot) = free
                && open.is_some()
                && ui.button("New macro").clicked()
            {
                *open = Some(slot);
                drafts.insert(slot, Draft::new(Step::Text(String::new())));
            }
            if open.is_none() {
                ui.label("No macros yet.");
            }
        });
    }

    /// Helps with the first macro.
    fn first_macro(&mut self, ui: &mut Ui) {
        ui.heading("Make your first macro");
        ui.label("What should it do first? You can add more steps after that.");
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            let open = Step::Open {
                app: String::new(),
                signal: None,
            };
            for (name, step, possible) in [
                ("Type text", Step::Text(String::new()), true),
                ("Press a key", Step::press("enter"), true),
                ("Open an app", open, self.apps.supported),
            ] {
                let button = ui.add_enabled(possible, Button::new(name));
                if button.clicked() {
                    self.macros.open = Some(0);
                    self.macros.drafts.insert(0, Draft::new(step));
                }
                button.on_disabled_hover_text(NO_APPS);
            }
        });
        ui.add_space(4.0);
        hint(ui, "When it is saved, choose the key that runs it in Keys.");
    }

    fn macro_editor(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let MacrosTab { open, drafts } = &mut self.macros;
        let opened = open.and_then(|slot| {
            let draft = drafts.remove(&slot).or_else(|| {
                let data = held(&snapshot.stored.macros, slot)?;
                let name = self.names.get(data).unwrap_or_default();
                Some(Draft {
                    name: name.into(),
                    saved_name: name.into(),
                    steps: steps::read(data, &self.apps),
                    stored: Some(data.clone()),
                    focus: None,
                })
            })?;
            Some((slot, draft))
        });
        let Some((slot, mut draft)) = opened else {
            *open = None;
            self.first_macro(ui);
            return;
        };
        ui.horizontal(|ui| {
            let label = ui.label("Name");
            let automatic = steps::title(slot, "", &draft.steps, &self.apps);
            let field = TextEdit::singleline(&mut draft.name)
                .hint_text(automatic)
                .char_limit(MAX_NAME)
                .desired_width(300.0);
            ui.add(field).labelled_by(label.id);
        });
        self.run_by(ui, snapshot, slot);
        ui.add_space(8.0);
        edit_steps(ui, &mut draft, &mut self.apps);
        ui.add_space(8.0);
        if self.macro_buttons(ui, snapshot, slot, &mut draft) {
            self.macros.drafts.insert(slot, draft);
        }
    }

    fn run_by(&self, ui: &mut Ui, snapshot: &Snapshot, slot: usize) {
        let keys: Vec<_> = snapshot.stored.keys_running(slot).map(text::key).collect();
        hint(
            ui,
            match keys.is_empty() {
                true => "No key runs this macro yet. Choose one in Keys after saving.".to_owned(),
                false => format!("Runs when you press: {}", keys.join(", ")),
            },
        );
    }

    /// Returns whether to keep the draft.
    fn macro_buttons(
        &mut self,
        ui: &mut Ui,
        snapshot: &Snapshot,
        slot: usize,
        draft: &mut Draft,
    ) -> bool {
        let new = steps::store(&draft.steps);
        let mut keep = true;
        ui.horizontal(|ui| {
            let changed = new.as_ref().ok() != draft.stored.as_ref();
            let renamed = draft.name != draft.saved_name;
            let save = ui.add_enabled(new.is_ok() && (changed || renamed), primary("Save macro"));
            if let Ok(data) = &new
                && save.clicked()
            {
                if changed {
                    let links = steps::links(&draft.steps);
                    self.send(Task::SetMacro(slot, Some(data.clone()), links));
                }
                let named = self.names.set(data, &draft.name);
                draft.saved_name.clone_from(&draft.name);
                match named {
                    Ok(()) if changed => {}
                    named => self.say(named.map(|()| "Name saved".into())),
                }
            }
            if changed || renamed || draft.stored.is_none() {
                let text = match draft.stored {
                    Some(_) => "Undo changes",
                    None => "Discard",
                };
                keep = !ui.button(text).clicked();
            }
            if draft.stored.is_some() {
                let in_use = snapshot.stored.keys_running(slot).next().is_some();
                let delete = ui.add_enabled(!in_use, Button::new("Delete macro"));
                if delete.clicked() {
                    let back = Task::SetMacro(slot, draft.stored.clone(), Vec::new());
                    self.send_with_undo(Task::SetMacro(slot, None, Vec::new()), back);
                }
                if in_use {
                    hint(
                        ui,
                        "To delete it, first give its key another action in Keys.",
                    );
                }
            }
            if let Err(problem) = &new {
                ui.label(sentence(problem));
            }
        });
        ui.add_space(4.0);
        hint(
            ui,
            "Anyone who uses the keyboard can read its macros, so leave out passwords.\n\
             Text only comes out right while your computer is set to an English (US) layout.",
        );
        keep
    }
}

fn edit_steps(ui: &mut Ui, draft: &mut Draft, apps: &mut Apps) {
    let Draft { steps, focus, .. } = draft;
    let focused = focus.take();
    let (mut remove, mut raise) = (None, None);
    let count = steps.len();
    for (index, step) in steps.iter_mut().enumerate() {
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                edit_step(ui, index, step, focused == Some(index), apps);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Remove").clicked() {
                        remove = Some(index);
                    }
                    let down = ui.add_enabled(index + 1 < count, Button::new("Down"));
                    if down.clicked() {
                        raise = Some(index + 1);
                    }
                    let up = ui.add_enabled(index > 0, Button::new("Up"));
                    if up.clicked() {
                        raise = Some(index);
                    }
                });
            });
            ui.separator();
        });
    }
    if let Some(index) = raise {
        steps.swap(index - 1, index);
    }
    if let Some(index) = remove {
        steps.remove(index);
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Add a step:");
        let new = [
            ("Type text", Step::Text(String::new())),
            ("Press a key", Step::press("enter")),
            ("Wait", Step::Wait(500)),
            ("Hold a key down", Step::Down("left-shift".into())),
            ("Let a key go", Step::Up("left-shift".into())),
        ];
        for (name, step) in new {
            if ui.button(name).clicked() {
                *focus = Some(steps.len());
                steps.push(step);
            }
        }
        let open = ui.add_enabled(apps.supported, Button::new("Open an app"));
        if open.clicked() {
            steps.push(Step::Open {
                app: String::new(),
                signal: None,
            });
        }
        open.on_disabled_hover_text(NO_APPS);
    });
}

fn edit_step(ui: &mut Ui, index: usize, step: &mut Step, focus: bool, apps: &mut Apps) {
    match step {
        Step::Text(text) => {
            let label = ui.label("Type");
            let field = ui
                .add(TextEdit::singleline(text).desired_width(300.0))
                .labelled_by(label.id);
            if focus {
                field.request_focus();
            }
        }
        Step::Press { modifiers, key } => {
            let label = ui.label("Press");
            modifier_buttons(ui, modifiers);
            picker(ui, &label, ("press", index), key, steps::buttons());
        }
        Step::Wait(ms) => {
            ui.label("Wait");
            ui.add(
                DragValue::new(ms)
                    .range(1..=59_000)
                    .speed(10.0)
                    .suffix(" ms"),
            );
        }
        Step::Down(key) => {
            let label = ui.label("Hold down");
            picker(ui, &label, ("down", index), key, steps::buttons());
        }
        Step::Up(key) => {
            let label = ui.label("Let go of");
            picker(ui, &label, ("up", index), key, steps::buttons());
        }
        Step::Open { app, signal } => {
            let label = ui.label("Open");
            let before = app.clone();
            let options = apps.installed.iter().map(|(id, _)| id.as_str());
            let shown = |app: &str| match app {
                "" => "Choose an app".into(),
                app => apps.name(app).into(),
            };
            named_picker(ui, &label, ("open", index), app, options, |_| 0, shown);
            if *app != before {
                *signal = apps.signal(app);
            }
        }
    }
}
