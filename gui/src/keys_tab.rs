//! What each key does.

use ak820::keys::{self, Entry, Key, Layer};
use ak820::session::Snapshot;
use eframe::egui::{
    self, Button, ComboBox, DragValue, Id, PopupCloseBehavior, Response, RichText, ScrollArea,
    TextEdit, Ui,
};

use crate::app::{App, Tab};
use crate::keyboard_view::{self, Look};
use crate::steps::MODIFIERS;
use crate::text::{action, pretty};
use crate::theme::{choices, hint, panel, primary};
use crate::worker::Task;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Single,
    Combination,
    Macro,
    TapHold,
    Toggle,
    Pair,
}

impl Kind {
    fn is_base_only(self) -> bool {
        matches!(self, Kind::TapHold | Kind::Toggle | Kind::Pair)
    }
}

const KINDS: [(Kind, &str); 6] = [
    (Kind::Single, "One action"),
    (Kind::Combination, "Combination"),
    (Kind::Macro, "Macro"),
    (Kind::TapHold, "Tap and hold"),
    (Kind::Toggle, "Stay pressed"),
    (Kind::Pair, "Pair"),
];

const PAIR_MODES: [(&str, &str); 4] = [
    ("last", "The one pressed last counts"),
    ("first", "The first key always counts"),
    ("second", "The second key always counts"),
    ("neither", "Neither counts"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    Once,
    Times,
    Loop,
}

/// An action being put together. Each kind keeps its own choices.
#[derive(PartialEq)]
struct Draft {
    kind: Kind,
    single: String,
    modifiers: [bool; 4],
    key: String,
    slot: Option<usize>,
    repeat: Repeat,
    times: u8,
    tap: String,
    hold: String,
    hold_ms: u16,
    toggle: String,
    partner: String,
    mode: &'static str,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            kind: Kind::Single,
            single: "none".into(),
            modifiers: [true, false, false, false],
            key: "c".into(),
            slot: None,
            repeat: Repeat::Once,
            times: 2,
            tap: "esc".into(),
            hold: "left-ctrl".into(),
            hold_ms: 400,
            toggle: "w".into(),
            partner: "d".into(),
            mode: "last",
        }
    }
}

impl Draft {
    /// Starts from what the key does now.
    fn new(entry: Entry) -> Self {
        let mut draft = Self::default();
        let text = keys::describe(entry);
        if let Some(slot) = keys::macro_slot(entry) {
            draft.kind = Kind::Macro;
            draft.slot = Some(slot.into());
            (draft.repeat, draft.times) = match entry {
                [_, _, 1, times] => (Repeat::Times, times),
                [_, _, 2, _] => (Repeat::Loop, 2),
                _ => (Repeat::Once, 2),
            };
        } else if let Some((tap, rest)) = text
            .strip_prefix("tap:")
            .and_then(|text| text.split_once(",hold:"))
        {
            let (hold, ms) = rest.split_once(':').unwrap_or((rest, "400"));
            draft.kind = Kind::TapHold;
            draft.tap = tap.into();
            draft.hold = hold.into();
            draft.hold_ms = ms.parse().unwrap_or(400);
        } else if let Some(key) = text.strip_prefix("toggle:") {
            draft.kind = Kind::Toggle;
            draft.toggle = key.into();
        } else if let Some((modifiers, key)) = text.rsplit_once('+') {
            let held: Vec<_> = modifiers.split('+').collect();
            if held
                .iter()
                .all(|name| MODIFIERS.iter().any(|(m, _)| m == name))
            {
                draft.kind = Kind::Combination;
                draft.modifiers = MODIFIERS.map(|(name, _)| held.contains(&name));
                draft.key = key.into();
            }
        } else if keys::actions().any(|name| name == text) {
            draft.single = text;
        }
        draft
    }

    fn task(&self, key: Key) -> Result<Task, String> {
        let text = match self.kind {
            Kind::Single => self.single.clone(),
            Kind::Combination => {
                let held = MODIFIERS.iter().zip(self.modifiers).filter(|(_, on)| *on);
                let mut names: Vec<_> = held.map(|((name, _), _)| *name).collect();
                if names.is_empty() {
                    return Err("Choose Ctrl, Shift, Alt or Win".into());
                }
                names.push(&self.key);
                names.join("+")
            }
            Kind::Macro => {
                let number = self.slot.ok_or("Choose a macro")? + 1;
                match self.repeat {
                    Repeat::Once => format!("macro:{number}"),
                    Repeat::Times => format!("macro:{number}:x{}", self.times),
                    Repeat::Loop => format!("macro:{number}:loop"),
                }
            }
            Kind::TapHold => format!("tap:{},hold:{}:{}", self.tap, self.hold, self.hold_ms),
            Kind::Toggle => format!("toggle:{}", self.toggle),
            Kind::Pair => {
                let partner = Key::parse(&self.partner)?;
                let entry = keys::pair(key, partner, self.mode)?;
                return Ok(Task::Pair(key, partner, entry));
            }
        };
        Ok(Task::Remap(key, Some(keys::parse_action(&text)?)))
    }
}

pub struct KeysTab {
    layer: Layer,
    /// The chosen key, what it did when it was chosen, and its new action.
    chosen: Option<(Key, Entry, Draft)>,
}

impl Default for KeysTab {
    fn default() -> Self {
        Self {
            layer: Layer::Base,
            chosen: None,
        }
    }
}

impl KeysTab {
    /// Keeps the chosen key, and its new action unless it only works without Fn.
    fn switch(&mut self, layer: Layer, snapshot: &Snapshot) {
        if layer == self.layer {
            return;
        }
        self.layer = layer;
        self.chosen = self.chosen.take().and_then(|(key, shown, draft)| {
            let name = key.to_string();
            let key = find(name.strip_prefix("fn+").unwrap_or(&name), layer)?;
            let entry = snapshot.stored.entry(key);
            let untouched = draft == Draft::new(shown);
            let possible = layer == Layer::Base || !draft.kind.is_base_only();
            let draft = match possible && !untouched && keys::paired(entry).is_none() {
                true => draft,
                false => Draft::new(entry),
            };
            Some((key, entry, draft))
        });
    }
}

fn find(name: &str, layer: Layer) -> Option<Key> {
    match layer {
        Layer::Base => Key::parse(name),
        Layer::Fn => Key::parse(&format!("fn+{name}")),
    }
    .ok()
}

fn is_changed(snapshot: &Snapshot, key: Key) -> bool {
    let entry = snapshot.stored.entry(key);
    let default = match key.layer {
        Layer::Base => key.base_default(),
        Layer::Fn => ak820::keyboard::entry(&snapshot.default_fn_keys, key),
    };
    entry != default && entry != [0; 4]
}

fn full_name(key: Key) -> String {
    key.to_string()
        .split('+')
        .map(pretty)
        .collect::<Vec<_>>()
        .join(" + ")
}

impl App {
    pub fn keys_tab(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let mut layer = self.keys.layer;
        choices(ui, |ui| {
            ui.selectable_value(&mut layer, Layer::Base, "Key alone");
            ui.selectable_value(&mut layer, Layer::Fn, "Together with Fn");
        });
        self.keys.switch(layer, snapshot);
        let selected = self.keys.chosen.as_ref().map(|(key, ..)| *key);
        let touched = keyboard_view::show(ui, self.model, |name, _| {
            let Some(key) = find(name, layer) else {
                return Look {
                    enabled: false,
                    ..Look::default()
                };
            };
            let entry = snapshot.stored.entry(key);
            let changed = is_changed(snapshot, key);
            // On the Fn layer, most keys do something even by default.
            let plain = entry == key.base_default() || entry == [0; 4];
            Look {
                fill: changed.then_some(keyboard_view::VIOLET),
                note: if plain { String::new() } else { action(entry) },
                selected: selected == Some(key),
                ..Look::default()
            }
        });
        if let Some(key) = touched.clicked.and_then(|name| find(name, layer)) {
            let entry = snapshot.stored.entry(key);
            self.keys.chosen = Some((key, entry, Draft::new(entry)));
        }
        if touched.screen {
            self.tab = Tab::Screen;
        }
        ui.add_space(8.0);

        let Some((key, shown, mut draft)) = self.keys.chosen.take() else {
            panel(ui, |ui| {
                ui.heading("Click a key to change what it does");
                ui.label("Keys you have changed are violet.");
            });
            return;
        };
        let entry = snapshot.stored.entry(key);
        if entry != shown {
            draft = Draft::new(entry);
        }
        panel(ui, |ui| {
            self.key_editor(ui, snapshot, key, &mut draft, &mut layer);
        });
        self.keys.chosen = Some((key, entry, draft));
        self.keys.switch(layer, snapshot);
    }

    fn key_editor(
        &mut self,
        ui: &mut Ui,
        snapshot: &Snapshot,
        key: Key,
        draft: &mut Draft,
        layer: &mut Layer,
    ) {
        let entry = snapshot.stored.entry(key);
        ui.horizontal(|ui| {
            ui.heading("When you press");
            let name = full_name(key);
            let name = name.strip_prefix("Fn + ").unwrap_or(&name);
            let has_fn = find(&key.to_string().replace("fn+", ""), Layer::Fn).is_some();
            choices(ui, |ui| {
                ui.selectable_value(layer, Layer::Base, format!("{name} alone"));
                ui.add_enabled_ui(has_fn, |ui| {
                    ui.selectable_value(layer, Layer::Fn, format!("Fn + {name}"));
                });
            });
            hint(
                ui,
                match is_changed(snapshot, key) {
                    true => format!("now does: {}", action(entry)),
                    false => "does what it did from the factory".into(),
                },
            );
        });
        if keys::paired(entry).is_some() {
            ui.label("To give this key another action, take the pair apart first.");
            if ui.button("Take the pair apart").clicked() {
                self.send(Task::Unpair(key));
            }
            return;
        }
        choices(ui, |ui| {
            for (kind, name) in KINDS {
                if key.layer == Layer::Base || !kind.is_base_only() {
                    ui.selectable_value(&mut draft.kind, kind, name);
                }
            }
        });
        ui.add_space(4.0);
        self.draft_editor(ui, snapshot, key, draft);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let task = draft.task(key);
            let same = matches!(&task, Ok(Task::Remap(_, Some(new))) if *new == entry);
            let save = ui.add_enabled(task.is_ok() && !same, primary("Save key"));
            match task {
                Ok(task) if save.clicked() => self.send(task),
                Err(problem) => {
                    ui.label(problem);
                }
                Ok(_) => {}
            }
            let changed = is_changed(snapshot, key);
            let reset = Button::new("Back to factory action");
            if ui.add_enabled(changed, reset).clicked() {
                self.send(Task::Remap(key, None));
            }
        });
    }

    fn draft_editor(&mut self, ui: &mut Ui, snapshot: &Snapshot, key: Key, draft: &mut Draft) {
        let real_keys = || keys::actions().filter(|name| keys::usage(name).is_some());
        match draft.kind {
            Kind::Single => {
                ui.horizontal(|ui| {
                    let label = ui.label("The key does");
                    picker(ui, &label, "single", &mut draft.single, keys::actions());
                });
            }
            Kind::Combination => {
                ui.horizontal(|ui| {
                    modifier_buttons(ui, &mut draft.modifiers);
                    let label = ui.label("and");
                    let plain = real_keys().filter(|name| !is_modifier(name));
                    picker(ui, &label, "combination", &mut draft.key, plain);
                });
            }
            Kind::Macro => {
                let stored = &snapshot.stored.macros;
                if stored.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label("There are no macros yet.");
                        if ui.button("Go to Macros").clicked() {
                            self.tab = Tab::Macros;
                        }
                    });
                    draft.slot = None;
                    return;
                }
                if !stored.iter().any(|(slot, _)| Some(*slot) == draft.slot) {
                    draft.slot = Some(stored[0].0);
                }
                ui.horizontal(|ui| {
                    ui.label("The key runs");
                    for (slot, _) in stored {
                        let name = format!("Macro {}", slot + 1);
                        ui.selectable_value(&mut draft.slot, Some(*slot), name);
                    }
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut draft.repeat, Repeat::Once, "once");
                    let label = ui.radio_value(&mut draft.repeat, Repeat::Times, "several times:");
                    let several = draft.repeat == Repeat::Times;
                    ui.add_enabled(several, DragValue::new(&mut draft.times).range(1..=255))
                        .labelled_by(label.id);
                    let text = "until you press the key again";
                    ui.radio_value(&mut draft.repeat, Repeat::Loop, text);
                });
            }
            Kind::TapHold => {
                ui.horizontal(|ui| {
                    let label = ui.label("A quick tap is");
                    picker(ui, &label, "tap", &mut draft.tap, real_keys());
                    let label = ui.label("and holding it is");
                    picker(ui, &label, "hold", &mut draft.hold, real_keys());
                });
                ui.horizontal(|ui| {
                    let label = ui.label("It counts as held after");
                    let time = DragValue::new(&mut draft.hold_ms).range(10..=1000);
                    ui.add(time.speed(10.0).suffix(" ms")).labelled_by(label.id);
                    draft.hold_ms = draft.hold_ms / 10 * 10;
                });
            }
            Kind::Toggle => {
                ui.horizontal(|ui| {
                    let label = ui.label("A tap keeps this key pressed until you tap again:");
                    picker(ui, &label, "toggle", &mut draft.toggle, real_keys());
                });
            }
            Kind::Pair => {
                if draft.partner == key.to_string() {
                    draft.partner = if draft.partner == "d" { "a" } else { "d" }.into();
                }
                ui.label("Decide what counts while you hold both keys, for moving in games.");
                ui.horizontal(|ui| {
                    let label = ui.label(format!("{} and", full_name(key)));
                    let partners = keys::on_layer(Layer::Base)
                        .filter(|other| *other != key)
                        .filter_map(|other| keys::name(other.usage));
                    picker(ui, &label, "partner", &mut draft.partner, partners);
                });
                for (mode, text) in PAIR_MODES {
                    ui.radio_value(&mut draft.mode, mode, text);
                }
            }
        }
    }
}

fn is_modifier(name: &str) -> bool {
    ["ctrl", "shift", "alt", "win"]
        .iter()
        .any(|end| name.ends_with(end))
}

pub fn modifier_buttons(ui: &mut Ui, modifiers: &mut [bool; 4]) {
    for ((_, label), on) in MODIFIERS.iter().zip(modifiers) {
        ui.toggle_value(on, *label);
    }
}

/// A list of key names that can be searched. `label` is the text in front of it.
pub fn picker(
    ui: &mut Ui,
    label: &Response,
    id: impl std::hash::Hash + Copy + std::fmt::Debug,
    chosen: &mut String,
    options: impl Iterator<Item = &'static str>,
) {
    named_picker(ui, label, id, chosen, options, option_name);
}

/// A list with a search field, for options that are shown under another name.
pub fn named_picker<'a>(
    ui: &mut Ui,
    label: &Response,
    id: impl std::hash::Hash + Copy + std::fmt::Debug,
    chosen: &mut String,
    options: impl Iterator<Item = &'a str>,
    option_name: impl Fn(&str) -> String,
) {
    let search_id = Id::unique(("search", id));
    let list = ComboBox::from_id_salt(id)
        .selected_text(option_name(chosen))
        .width(150.0)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let mut search: String = ui
                .data_mut(|data| data.get_temp(search_id))
                .unwrap_or_default();
            let field = ui.add(TextEdit::singleline(&mut search).hint_text("Search"));
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if field.changed() {
                ui.data_mut(|data| data.insert_temp(search_id, search.clone()));
            } else if !field.has_focus() && ui.memory(|memory| memory.focused().is_none()) {
                field.request_focus();
            }
            let wanted = search.to_lowercase();
            // Keeps its size, so that the list stays in place while searching.
            let area = ScrollArea::vertical().max_height(220.0);
            area.auto_shrink([true, false]).show(ui, |ui| {
                // What Enter chooses: the exact name, or else the first one shown.
                let mut best = None;
                for name in options {
                    let label = option_name(name);
                    if !label.to_lowercase().contains(&wanted) {
                        continue;
                    }
                    let current = *chosen == name;
                    if best.is_none() || label.to_lowercase() == wanted {
                        best = Some(name);
                    }
                    let clicked = ui.selectable_label(current, RichText::new(label)).clicked();
                    if clicked {
                        *chosen = name.into();
                        egui::Popup::close_all(ui.ctx());
                    }
                }
                match best {
                    Some(name) if enter => {
                        *chosen = name.into();
                        egui::Popup::close_all(ui.ctx());
                    }
                    Some(_) => {}
                    None => {
                        ui.label("No match");
                    }
                }
            });
        });
    if list.inner.is_none() {
        // The list is closed, and starts without a search next time.
        ui.data_mut(|data| data.remove::<String>(search_id));
    }
    list.response.labelled_by(label.id);
}

fn option_name(name: &str) -> String {
    match name {
        "none" => "Nothing".into(),
        name => pretty(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_starts_from_the_stored_action() {
        let key = Key::parse("home").unwrap();
        for text in [
            "x",
            "volume-up",
            "none",
            "ctrl+shift+t",
            "macro:3",
            "macro:3:x5",
            "macro:3:loop",
            "tap:esc,hold:ctrl:300",
            "toggle:w",
        ] {
            let entry = keys::parse_action(text).unwrap();
            let task = Draft::new(entry).task(key).unwrap();
            assert_eq!(task, Task::Remap(key, Some(entry)), "{text}");
        }
    }
}
