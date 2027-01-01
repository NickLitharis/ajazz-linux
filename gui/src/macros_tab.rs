//! The list of macros and the step editor.

use ak820::macros::SLOTS;
use ak820::session::Snapshot;
use eframe::egui::{Button, DragValue, TextEdit, Ui};

use crate::app::App;
use crate::keys_tab::{modifier_buttons, picker};
use crate::steps::{self, Step};
use crate::text::pretty;
use crate::worker::Task;

#[derive(Default)]
pub struct MacrosTab {
    open: Option<Draft>,
}

struct Draft {
    slot: usize,
    steps: Vec<Step>,
    /// What the keyboard held when the steps were read. `None` is a new macro.
    stored: Option<Vec<u8>>,
}

impl App {
    pub fn macros_tab(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let stored = &snapshot.stored.macros;
        ui.add_space(8.0);
        if snapshot.macros_damaged || snapshot.unfinished.is_some() {
            ui.label("You can change macros again once they are repaired.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            for (slot, data) in stored {
                let open = self.macros.open.as_ref().is_some_and(|d| d.slot == *slot);
                let name = format!("Macro {}", slot + 1);
                if ui.selectable_label(open, name).clicked() && !open {
                    self.macros.open = Some(Draft {
                        slot: *slot,
                        steps: steps::read(data),
                        stored: Some(data.clone()),
                    });
                }
            }
            let used = |slot: &usize| stored.iter().any(|(s, _)| s == slot);
            let free = (0..SLOTS).find(|slot| !used(slot));
            if let Some(slot) = free
                && ui.button("New macro").clicked()
            {
                self.macros.open = Some(Draft {
                    slot,
                    steps: vec![Step::Text(String::new())],
                    stored: None,
                });
            }
        });
        let Some(mut draft) = self.macros.open.take() else {
            ui.label("A macro types text or presses keys for you. Choose one, or make a new one.");
            return;
        };
        ui.add_space(8.0);
        let now = stored.iter().find(|(slot, _)| *slot == draft.slot);
        if now.is_none() && draft.stored.is_some() {
            return; // It was deleted.
        }
        draft.stored = now.map(|(_, data)| data.clone());
        ui.heading(format!("Macro {}", draft.slot + 1));
        self.run_by(ui, snapshot, draft.slot);
        edit_steps(ui, &mut draft.steps);
        ui.add_space(4.0);
        self.macro_buttons(ui, snapshot, &draft);
        self.macros.open = Some(draft);
    }

    fn run_by(&self, ui: &mut Ui, snapshot: &Snapshot, slot: usize) {
        let keys: Vec<_> = snapshot
            .stored
            .keys_running(slot)
            .map(|key| {
                key.to_string()
                    .split('+')
                    .map(pretty)
                    .collect::<Vec<_>>()
                    .join(" + ")
            })
            .collect();
        ui.label(match keys.is_empty() {
            true => "No key runs this macro yet. Choose one in Keys after saving.".to_owned(),
            false => format!("Runs when you press: {}", keys.join(", ")),
        });
    }

    fn macro_buttons(&mut self, ui: &mut Ui, snapshot: &Snapshot, draft: &Draft) {
        let new = steps::store(&draft.steps);
        ui.horizontal(|ui| {
            let changed = new.as_ref().ok() != draft.stored.as_ref();
            let save = Button::new("Save macro");
            if ui.add_enabled(new.is_ok() && changed, save).clicked() {
                self.send(Task::SetMacro(draft.slot, new.clone().ok()));
            }
            if draft.stored.is_some() {
                let in_use = snapshot.stored.keys_running(draft.slot).next().is_some();
                let delete = ui.add_enabled(!in_use, Button::new("Delete macro"));
                if delete.clicked() {
                    self.send(Task::SetMacro(draft.slot, None));
                }
                delete.on_disabled_hover_text("First give its key another action, in Keys");
            }
            if let Err(problem) = &new {
                ui.label(problem);
            }
        });
        ui.small("Anyone who uses the keyboard can read its macros, so leave out passwords.");
    }
}

fn edit_steps(ui: &mut Ui, steps: &mut Vec<Step>) {
    let (mut remove, mut raise) = (None, None);
    let count = steps.len();
    for (index, step) in steps.iter_mut().enumerate() {
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Remove").clicked() {
                    remove = Some(index);
                }
                let up = ui.add_enabled(index > 0, Button::new("Up"));
                if up.clicked() {
                    raise = Some(index);
                }
                let down = ui.add_enabled(index + 1 < count, Button::new("Down"));
                if down.clicked() {
                    raise = Some(index + 1);
                }
                ui.add_space(8.0);
                edit_step(ui, index, step);
            });
        });
    }
    if let Some(index) = raise {
        steps.swap(index - 1, index);
    }
    if let Some(index) = remove {
        steps.remove(index);
    }
    ui.horizontal(|ui| {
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
                steps.push(step);
            }
        }
    });
}

fn edit_step(ui: &mut Ui, index: usize, step: &mut Step) {
    match step {
        Step::Text(text) => {
            let label = ui.label("Type");
            ui.add(TextEdit::singleline(text).desired_width(360.0))
                .labelled_by(label.id);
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
    }
}
