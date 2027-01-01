//! What each key does.

use ak820::keyboard::Backup;
use ak820::keys::{self, Entry, Key, Layer};
use ak820::session::Snapshot;
use eframe::egui::{
    self, Button, ComboBox, DragValue, Id, PopupCloseBehavior, Response, ScrollArea, TextEdit, Ui,
    vec2,
};

use crate::app::{App, Tab};
use crate::keyboard_view::{self, Look};
use crate::steps::MODIFIERS;
use crate::text::{self, action, named};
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Repeat {
    Once,
    Times,
    Loop,
}

/// An action being put together. Each kind keeps its own choices.
struct Draft {
    /// What the key did at first.
    original: Entry,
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
            original: [0; 4],
            kind: Kind::Single,
            single: "none".into(),
            modifiers: [true, false, false, false],
            key: "c".into(),
            slot: None,
            repeat: Repeat::Once,
            times: 2,
            tap: "caps-lock".into(),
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
    fn new(key: Key, entry: Entry) -> Self {
        let text = keys::describe(entry);
        let mut draft = Self {
            original: entry,
            single: text.clone(),
            ..Self::default()
        };
        // Most people want to add something to the key itself.
        if let Some(name) = keys::name(key.usage).filter(|name| !is_modifier(name)) {
            draft.key = name.into();
            draft.tap = name.into();
            draft.toggle = name.into();
        }
        if text.starts_with("macro:")
            && let Some(slot) = keys::macro_slot(entry)
        {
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
        }
        draft
    }

    /// Whether the key has to be saved to get this action.
    fn is_unsaved(&self, key: Key) -> bool {
        let old = Self::new(key, self.original);
        self.kind != old.kind || self.task(key) != old.task(key)
    }

    /// Takes the action along to another key. Returns whether it can work there.
    fn move_to(&mut self, key: Key, entry: Entry) -> bool {
        if self.single == keys::describe(self.original) {
            self.single = keys::describe(entry);
        }
        self.original = entry;
        let built_in = self.kind == Kind::Single && keys::functions().any(|f| f == self.single);
        keys::paired(entry).is_none()
            && match key.layer {
                Layer::Base => !built_in,
                Layer::Fn => !self.kind.is_base_only(),
            }
    }

    fn task(&self, key: Key) -> Result<Task, String> {
        let text = match self.kind {
            // Also keeps what has no name.
            Kind::Single if self.single == keys::describe(self.original) => {
                return Ok(Task::Remap(key, Some(self.original)));
            }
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
    /// The chosen key and its new action.
    chosen: Option<(Key, Draft)>,
    /// Other keys with an action that is not saved.
    others: Vec<(Key, Draft)>,
}

impl Default for KeysTab {
    fn default() -> Self {
        Self {
            layer: Layer::Base,
            chosen: None,
            others: Vec::new(),
        }
    }
}

impl KeysTab {
    pub fn unsaved(&self) -> bool {
        let mut drafts = self.chosen.iter().chain(&self.others);
        drafts.any(|(key, draft)| draft.is_unsaved(*key))
    }

    /// Forgets drafts for keys that got another action in the meantime.
    fn follow(&mut self, snapshot: &Snapshot) {
        let current = |key| snapshot.stored.entry(key);
        self.others
            .retain(|(key, draft)| draft.original == current(*key));
        if let Some((key, draft)) = &mut self.chosen
            && draft.original != current(*key)
        {
            *draft = Draft::new(*key, current(*key));
        }
    }

    /// Chooses a key, and keeps the work on the one before.
    fn choose(&mut self, key: Key, snapshot: &Snapshot) {
        self.others.extend(
            self.chosen
                .take()
                .filter(|(old, draft)| draft.is_unsaved(*old)),
        );
        let kept = self.others.iter().position(|(other, _)| *other == key);
        self.chosen = Some(match kept {
            Some(index) => self.others.swap_remove(index),
            None => (key, Draft::new(key, snapshot.stored.entry(key))),
        });
    }

    /// Keeps the chosen key, and takes its new action along if that works there.
    fn switch(&mut self, layer: Layer, snapshot: &Snapshot) {
        if layer == self.layer {
            return;
        }
        self.layer = layer;
        let Some(&(old, _)) = self.chosen.as_ref() else {
            return;
        };
        let name = old.to_string();
        let Some(key) = find(name.strip_prefix("fn+").unwrap_or(&name), layer) else {
            // The key has nothing to change there.
            self.others.extend(
                self.chosen
                    .take()
                    .filter(|(old, draft)| draft.is_unsaved(*old)),
            );
            return;
        };
        self.choose(key, snapshot);
        let fresh = |(key, draft): &(Key, Draft)| !draft.is_unsaved(*key);
        if let Some(index) = self.others.iter().position(|(other, _)| *other == old)
            && self.chosen.as_ref().is_some_and(fresh)
        {
            let (old, mut draft) = self.others.swap_remove(index);
            let entry = snapshot.stored.entry(key);
            let before = draft.original;
            if draft.move_to(key, entry) {
                self.chosen = Some((key, draft));
            } else {
                draft.move_to(old, before);
                self.others.push((old, draft));
            }
        }
    }
}

fn find(name: &str, layer: Layer) -> Option<Key> {
    match layer {
        Layer::Base => Key::parse(name),
        Layer::Fn => Key::parse(&format!("fn+{name}")),
    }
    .ok()
}

/// Whether a key does something else than from the factory.
pub fn is_changed(stored: &Backup, default_fn_keys: &[u8], key: Key) -> bool {
    let entry = stored.entry(key);
    let default = match key.layer {
        Layer::Base => key.base_default(),
        Layer::Fn => ak820::keyboard::entry(default_fn_keys, key),
    };
    entry != default && entry != [0; 4]
}

impl App {
    pub fn keys_tab(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let mut layer = self.keys.layer;
        choices(ui, |ui| {
            ui.selectable_value(&mut layer, Layer::Base, "Key alone");
            ui.selectable_value(&mut layer, Layer::Fn, "Together with Fn");
        });
        self.keys.follow(snapshot);
        self.keys.switch(layer, snapshot);
        let selected = self.keys.chosen.as_ref().map(|(key, _)| *key);
        let touched = keyboard_view::show(ui, self.model, false, |name, _| {
            let Some(key) = find(name, layer) else {
                return Look {
                    enabled: false,
                    ..Look::default()
                };
            };
            let entry = snapshot.stored.entry(key);
            let changed = is_changed(&snapshot.stored, &snapshot.default_fn_keys, key);
            // On the Fn layer, most keys do something even by default.
            let plain = entry == key.base_default() || entry == [0; 4];
            let mut drafts = self.keys.chosen.iter().chain(&self.keys.others);
            let (note, about) = if drafts.any(|(k, draft)| *k == key && draft.is_unsaved(key)) {
                let about = "The new action of this key is not saved yet";
                ("Not saved".into(), about.into())
            } else if plain {
                (String::new(), String::new())
            } else {
                let name = |slot| self.macro_name(snapshot, slot);
                let title = |slot| self.macro_title(snapshot, slot);
                (text::note(entry, name), action(entry, title))
            };
            Look {
                fill: changed.then_some(keyboard_view::VIOLET),
                note,
                about,
                selected: selected == Some(key),
                ..Look::default()
            }
        });
        if let Some(key) = touched.clicked.and_then(|name| find(name, layer)) {
            self.keys.choose(key, snapshot);
        }
        if touched.screen {
            self.tab = Tab::Screen;
        }
        ui.add_space(8.0);

        let Some((key, mut draft)) = self.keys.chosen.take() else {
            panel(ui, |ui| {
                ui.heading("Click a key to change what it does");
                ui.label("Keys you have changed are violet.");
            });
            return;
        };
        panel(ui, |ui| {
            self.key_editor(ui, snapshot, key, &mut draft, &mut layer);
        });
        self.keys.chosen = Some((key, draft));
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
            let name = text::key(key);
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
                match is_changed(&snapshot.stored, &snapshot.default_fn_keys, key) {
                    true => format!(
                        "now does: {}",
                        action(entry, |slot| self.macro_title(snapshot, slot))
                    ),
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
            let back = Task::Remap(key, (entry != [0; 4]).then_some(entry));
            match task {
                Ok(task @ Task::Remap(..)) if save.clicked() => {
                    self.send_with_undo(task, back.clone());
                }
                Ok(task) if save.clicked() => self.send(task),
                Err(problem) => {
                    ui.label(problem);
                }
                Ok(_) => {}
            }
            let changed = is_changed(&snapshot.stored, &snapshot.default_fn_keys, key);
            let reset = Button::new("Back to factory action");
            if ui.add_enabled(changed, reset).clicked() {
                self.send_with_undo(Task::Remap(key, None), back);
            }
            if draft.is_unsaved(key) && ui.button("Undo changes").clicked() {
                *draft = Draft::new(key, entry);
            }
        });
    }

    fn draft_editor(&mut self, ui: &mut Ui, snapshot: &Snapshot, key: Key, draft: &mut Draft) {
        let real_keys = || keys::actions().filter(|name| keys::usage(name).is_some());
        match draft.kind {
            Kind::Single => {
                ui.horizontal(|ui| {
                    let label = ui.label("The key does");
                    // Without Fn, the keyboard may not know its own functions.
                    let own = keys::functions().filter(|_| key.layer == Layer::Fn);
                    let all = keys::actions().chain(own);
                    picker(ui, &label, "single", &mut draft.single, all);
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
                ui.horizontal_wrapped(|ui| {
                    ui.label("The key runs");
                    for (slot, _) in stored {
                        let name = self.macro_title(snapshot, *slot);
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
                let partners = keys::on_layer(Layer::Base)
                    .filter(|other| *other != key)
                    .filter_map(|other| keys::name(other.usage));
                ui.horizontal_wrapped(|ui| {
                    let label = ui.label(format!("While you hold both {} and", text::key(key)));
                    picker(ui, &label, "partner", &mut draft.partner, partners);
                    for (mode, text) in [
                        ("last", "the last one pressed counts".to_owned()),
                        ("first", format!("{} counts", text::key(key))),
                        ("second", format!("{} counts", named(&draft.partner))),
                        ("neither", "neither counts".to_owned()),
                    ] {
                        ui.radio_value(&mut draft.mode, mode, text);
                    }
                    hint(ui, "Useful for moving in games.");
                });
            }
        }
    }
}

fn is_modifier(name: &str) -> bool {
    ["ctrl", "shift", "alt", "win"]
        .iter()
        .any(|end| name.ends_with(end))
}

/// The headings in the list of actions, in order. The first ones need none.
const GROUPS: [&str; 11] = [
    "",
    "Letters",
    "Numbers",
    "Other keys",
    "Ctrl, Shift, Alt and Win",
    "F keys",
    "Number pad",
    "Mouse",
    "Sound",
    "Apps and browser",
    "The keyboard itself",
];

/// The place in `GROUPS` of an action.
fn group(name: &str) -> usize {
    let starts = |starts: &[&str]| starts.iter().any(|start| name.starts_with(start));
    match name.as_bytes() {
        b"none" => 0,
        [b'a'..=b'z'] => 1,
        [b'0'..=b'9'] => 2,
        [b'f', b'0'..=b'9', ..] => 5,
        _ if is_modifier(name) && name != "lock-win-key" => 4,
        _ if starts(&["num-"]) => 6,
        _ if starts(&["mouse-", "scroll-up", "scroll-down"]) => 7,
        _ if starts(&[
            "play-",
            "stop",
            "previous-",
            "next-track",
            "volume-",
            "mute",
        ]) =>
        {
            8
        }
        _ if starts(&["media-", "mail", "calculator", "my-computer", "browser-"]) => 9,
        _ if keys::functions().any(|function| function == name) => 10,
        _ => 3,
    }
}

pub fn modifier_buttons(ui: &mut Ui, modifiers: &mut [bool; 4]) {
    for ((_, label), on) in MODIFIERS.iter().zip(modifiers) {
        ui.toggle_value(on, *label);
    }
}

/// The height of the options in a list.
const LIST_HEIGHT: f32 = 340.0;

/// A list of key names that can be searched. `label` is the text in front of it.
pub fn picker(
    ui: &mut Ui,
    label: &Response,
    id: impl std::hash::Hash + Copy + std::fmt::Debug,
    chosen: &mut String,
    options: impl Iterator<Item = &'static str>,
) {
    let mut options: Vec<_> = options.collect();
    options.sort_by_key(|name| group(name));
    named_picker(ui, label, id, chosen, options.into_iter(), group, named);
}

/// A list with a search field, for options that are shown under another name. The `group` of
/// an option is the place of its heading in `GROUPS`. Options without one get a line each.
pub fn named_picker<'a>(
    ui: &mut Ui,
    label: &Response,
    id: impl std::hash::Hash + Copy + std::fmt::Debug,
    chosen: &mut String,
    options: impl Iterator<Item = &'a str>,
    group: impl Fn(&str) -> usize,
    option_name: impl Fn(&str) -> String,
) {
    let search_id = Id::unique(("search", id));
    let list = ComboBox::from_id_salt(id)
        .selected_text(option_name(chosen))
        .width(150.0)
        .height(LIST_HEIGHT + 80.0)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.set_width(440.0);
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
            let found: Vec<_> = options
                .map(|name| (name, option_name(name)))
                .filter(|(_, label)| label.to_lowercase().contains(&wanted))
                .collect();
            let mut picked = None;
            let area = ScrollArea::vertical().max_height(LIST_HEIGHT);
            area.auto_shrink(false).show(ui, |ui| {
                for names in found.chunk_by(|(a, _), (b, _)| group(a) == group(b)) {
                    let mut entry = |ui: &mut Ui, (name, label): &(&'a str, String)| {
                        if ui.selectable_label(*chosen == *name, label).clicked() {
                            picked = Some(*name);
                        }
                    };
                    match GROUPS[group(names[0].0)] {
                        "" => names.iter().for_each(|name| entry(ui, name)),
                        heading => {
                            hint(ui, heading);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().button_padding = vec2(8.0, 4.0);
                                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                                names.iter().for_each(|name| entry(ui, name));
                            });
                        }
                    }
                }
                if found.is_empty() {
                    ui.label("No match");
                }
            });
            if enter {
                // The exact name, or else the first one shown.
                let exact = found
                    .iter()
                    .find(|(_, label)| label.to_lowercase() == wanted);
                picked = exact.or(found.first()).map(|(name, _)| *name);
            }
            if let Some(name) = picked {
                *chosen = name.into();
                egui::Popup::close_all(ui.ctx());
            }
        });
    if list.inner.is_none() {
        // The list is closed, and starts without a search next time.
        ui.data_mut(|data| data.remove::<String>(search_id));
    }
    list.response.labelled_by(label.id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_starts_from_the_stored_action() {
        let key = Key::parse("home").unwrap();
        let check = |entry| {
            let draft = Draft::new(key, entry);
            assert_eq!(draft.task(key), Ok(Task::Remap(key, Some(entry))));
            assert!(!draft.is_unsaved(key));
        };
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
            "bluetooth-1",
        ] {
            check(keys::parse_action(text).unwrap());
        }
        // Nobody knows what these do, and they stay as they are all the same.
        check([0xFE, 0xFF, 0xD9, 0xFF]);
        check([0x0D, 0, 0, 0x4B]);
    }
}
