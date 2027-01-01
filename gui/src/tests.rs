//! Clicks through the window with a pretend keyboard.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};

use ak820::apps::Apps;
use ak820::hidraw::Link;
use ak820::keyboard::Backup;
use ak820::keys::{self, Key};
use ak820::lighting::{Change, Lighting};
use ak820::macros;
use ak820::profiles::Profile;
use ak820::protocol::{DeviceInfo, Version};
use ak820::session::Snapshot;
use eframe::egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::app::App;
use crate::worker::{Event, Task, Worker};

struct Window {
    harness: Harness<'static, App>,
    tasks: Receiver<Task>,
    events: Sender<Event>,
}

impl Window {
    fn open(snapshot: Snapshot) -> Self {
        Self::with_model_file(snapshot, None)
    }

    fn with_model_file(snapshot: Snapshot, file: Option<PathBuf>) -> Self {
        let mut ends = None;
        let harness = Harness::builder()
            .with_size([1180.0, 820.0])
            .build_eframe(|cc| {
                crate::theme::apply(&cc.egui_ctx);
                let (worker, tasks, events) = Worker::for_test(cc.egui_ctx.clone());
                ends = Some((tasks, events));
                App::new(worker, file, None)
            });
        let (tasks, events) = ends.unwrap();
        let mut window = Self {
            harness,
            tasks,
            events,
        };
        assert_eq!(window.tasks(), [Task::Reload]);
        window.done(Ok(""), snapshot);
        window
    }

    fn tasks(&self) -> Vec<Task> {
        self.tasks.try_iter().collect()
    }

    fn done(&mut self, outcome: Result<&str, &str>, snapshot: Snapshot) {
        let outcome = outcome.map(Into::into).map_err(Into::into);
        let event = Event::Done(outcome, Ok(Box::new(snapshot)));
        self.events.send(event).unwrap();
        self.harness.run();
    }

    fn done_reload(&mut self, snapshot: Snapshot) {
        self.click("Reload");
        assert_eq!(self.tasks(), [Task::Reload]);
        self.done(Ok(""), snapshot);
    }

    fn click(&mut self, label: &str) {
        self.harness.get_by_label(label).click();
        self.harness.run();
    }

    /// Opens a macro whose title starts like this.
    fn open_macro(&mut self, title: &str) {
        let node = self.harness.get_by(|node| {
            let label = node.label().unwrap_or_default();
            node.role() == Role::Button && label.starts_with(title)
        });
        node.click();
        self.harness.run();
    }
}

fn snapshot(effect: &str) -> Snapshot {
    let change = Change {
        effect: Some(effect.into()),
        ..Change::default()
    };
    Snapshot {
        link: Link::Cable,
        info: DeviceInfo {
            vendor_id: 0x0C45,
            product_id: 0,
            firmware: Version(0x120),
            macro_space: 3072,
            work_mode: 0,
            battery_level: 0,
            charge_status: 0,
            current_profile: 0,
            max_profile: 0,
            screen_max_frames: 132,
            screen_direction: 0,
            frame_version: 0,
            lighting_version: 0,
            firmware_status: 0,
        },
        stored: Backup {
            settings: vec![1; 56],
            keys: vec![0; 512],
            fn_keys: vec![0; 512],
            lighting: Lighting::from([0; 16]).with(&change).unwrap(),
            key_colors: vec![0; 512],
            macro_index: vec![0; 400],
            macros: vec![(0, macros::parse(&["text:Hi"]).unwrap())],
        },
        macros_damaged: false,
        default_fn_keys: vec![0; 512],
        unfinished: None,
        profiles: Vec::new(),
        profile: None,
    }
}

fn light(change: Change) -> Vec<Task> {
    vec![Task::Light(change)]
}

#[test]
fn choosing_an_effect_shows_it_before_the_keyboard_answers() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Own colors");
    let effect = Some("custom".into());
    let change = Change {
        effect,
        ..Change::default()
    };
    assert_eq!(window.tasks(), light(change));
    window.harness.get_by_label("Color all keys");

    // An answer to the first change must not undo a second one.
    window.click("Off");
    window.done(Ok(""), snapshot("custom"));
    assert!(window.harness.query_by_label("Color all keys").is_none());
    window.done(Ok(""), snapshot("off"));
    assert!(window.harness.query_by_label("Brightness").is_none());
}

#[test]
fn dragging_across_keys_paints_them_together() {
    let mut window = Window::open(snapshot("custom"));
    let [q, w] = ["Q", "W"].map(|key| window.harness.get_by_label(key).rect().center());
    window.harness.hover_at(q);
    window.harness.drag_at(q);
    window.harness.run();
    window.harness.hover_at(w);
    window.harness.run();
    assert_eq!(window.tasks(), []);
    window.harness.drop_at(w);
    window.harness.run();
    let position = |key| keys::lights().find(|(name, _)| *name == key).unwrap().1;
    let painted = vec![position("q"), position("w")];
    assert_eq!(window.tasks(), [Task::Paint(painted, [0, 255, 0])]);
}

#[test]
fn a_key_can_run_a_macro() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Keys");
    window.click("Home");
    window.click("Macro");
    window.click("until you press the key again");
    window.click("Save key");
    let key = Key::parse("home").unwrap();
    let entry = keys::parse_action("macro:1:loop").unwrap();
    assert_eq!(window.tasks(), [Task::Remap(key, Some(entry))]);
}

#[test]
fn a_macro_can_move_to_fn_before_saving() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Keys");
    window.click("T");
    window.click("Macro");
    window.click("Fn + T");
    window.click("Save key");
    let key = Key::parse("fn+t").unwrap();
    let entry = keys::parse_action("macro:1").unwrap();
    assert_eq!(window.tasks(), [Task::Remap(key, Some(entry))]);

    // An action that does not work with Fn does not come along.
    window.click("T alone");
    window.click("Stay pressed");
    window.click("Together with Fn");
    assert!(window.harness.query_by_label("Stay pressed").is_none());
    assert_eq!(window.tasks(), []);
}

#[test]
fn a_searched_action_can_be_chosen() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Keys");
    window.click("Together with Fn");
    window.click("Home");
    window.harness.get_by_value("Factory action").click();
    window.harness.run();
    let search = window.harness.get_by_role(eframe::egui::Role::TextInput);
    search.type_text("volume u");
    window.harness.run();
    window.click("Volume Up");
    window.click("Save key");
    let key = Key::parse("fn+home").unwrap();
    let entry = keys::parse_action("volume-up").unwrap();
    assert_eq!(window.tasks(), [Task::Remap(key, Some(entry))]);
}

#[test]
fn a_macro_in_use_cannot_be_deleted() {
    let mut used = snapshot("breathing");
    let key = Key::parse("home").unwrap();
    let [a, b, c, d] = keys::parse_action("macro:1").unwrap();
    used.stored.keys[usize::from(key.position) * 4..][..4].copy_from_slice(&[a, b, c, d]);
    let mut window = Window::open(used);
    window.click("Macros");
    window.open_macro("Macro 1");
    window.harness.get_by_label("Runs when you press: Home");
    window.click("Delete macro");
    assert_eq!(window.tasks(), []);
    window.done_reload(snapshot("breathing"));
    window.click("Delete macro");
    assert_eq!(window.tasks(), [Task::SetMacro(0, None, vec![])]);
}

#[test]
fn adds_a_step_to_a_macro() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Macros");
    window.open_macro("Macro 1");
    window.click("Save macro");
    assert_eq!(window.tasks(), [], "nothing has changed yet");
    window.click("Press a key");
    window.click("Save macro");
    let new = macros::parse(&["text:Hi", "enter"]).unwrap();
    assert_eq!(window.tasks(), [Task::SetMacro(0, Some(new), vec![])]);
}

#[test]
fn a_change_stops_the_music() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Show music");
    assert_eq!(window.tasks(), [Task::Music(None)]);
    window.harness.get_by_label("Stop music");
    window.click("Off");
    let change = Change {
        effect: Some("off".into()),
        ..Change::default()
    };
    assert_eq!(window.tasks(), light(change));
    // Starting again has to wait until the first one has ended.
    window.click("Show music");
    assert_eq!(window.tasks(), []);
    window.done(Ok(""), snapshot("breathing"));
    window.done(Ok(""), snapshot("off"));
    window.click("Show music");
    assert_eq!(window.tasks(), [Task::Music(None)]);
    window.click("Keys");
    window.click("Stop music");
    window.done(Err("the sound recording stopped"), snapshot("off"));
    window.harness.get_by_label("The sound recording stopped");
}

#[test]
fn a_built_in_action_stays_until_another_is_chosen() {
    let fn_home = Key::parse("fn+home").unwrap();
    let mut built_in = snapshot("breathing");
    for (name, entry) in [
        ("bluetooth-1", [0; 4]),
        ("unknown", [0xFE, 0xFF, 0xD9, 0xFF]),
    ] {
        let entry = match name {
            "unknown" => entry,
            name => keys::parse_action(name).unwrap(),
        };
        let at = usize::from(fn_home.position) * 4;
        built_in.stored.fn_keys[at..][..4].copy_from_slice(&entry);
        let mut window = Window::open(built_in.clone());
        window.click("Keys");
        window.click("Together with Fn");
        window.click("Home");
        window.click("Save key");
        assert_eq!(window.tasks(), [], "{name}");
        window.click("Macro");
        window.click("Save key");
        let new = keys::parse_action("macro:1").unwrap();
        assert_eq!(window.tasks(), [Task::Remap(fn_home, Some(new))]);
        window.done(Ok("Key changed"), snapshot("breathing"));
        window.click("Undo");
        assert_eq!(window.tasks(), [Task::Remap(fn_home, Some(entry))]);
    }
}

#[test]
fn another_key_does_not_lose_the_first() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Keys");
    window.click("T");
    window.click("Macro");
    window.click("Home");
    window.click("Save key");
    assert_eq!(window.tasks(), []);
    window.click("T");
    window.click("Save key");
    let key = Key::parse("t").unwrap();
    let entry = keys::parse_action("macro:1").unwrap();
    assert_eq!(window.tasks(), [Task::Remap(key, Some(entry))]);
    window.click("Undo changes");
    window.click("Save key");
    assert_eq!(window.tasks(), []);
}

#[test]
fn painting_and_deleting_can_be_undone() {
    let mut window = Window::open(snapshot("custom"));
    let before = snapshot("custom").stored.key_colors;
    window.click("Q");
    assert_eq!(window.tasks().len(), 1);
    window.done(Ok("Colors changed"), snapshot("custom"));
    window.click("Undo");
    assert_eq!(window.tasks(), [Task::Unpaint(before)]);
    window.done(Ok("Colors put back"), snapshot("custom"));
    assert!(window.harness.query_by_label("Undo").is_none());

    window.click("Macros");
    window.click("Delete macro");
    window.tasks();
    let mut without = snapshot("custom");
    let (_, hi) = without.stored.macros.remove(0);
    window.done(Ok("Macro deleted"), without);
    window.click("Undo");
    assert_eq!(window.tasks(), [Task::SetMacro(0, Some(hi), vec![])]);
}

#[test]
fn messages_go_away() {
    let mut window = Window::open(snapshot("custom"));
    window.done_reload(snapshot("custom"));
    window.click("Reload");
    window.done(Ok("Profile saved"), snapshot("custom"));
    window.harness.get_by_label("Profile saved");
    window.click("Keys");
    assert!(window.harness.query_by_label("Profile saved").is_none());
}

#[test]
fn a_macro_gets_a_name() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Macros");
    window.harness.get_by_label("Macro 1: types “Hi”");
    let first = |window: &Window, type_name: bool| {
        let field = window.harness.get_all_by_role(Role::TextInput).next();
        match type_name {
            true => field.unwrap().type_text("Greeting"),
            false => field.unwrap().click(),
        }
    };
    first(&window, false);
    window.harness.run();
    first(&window, true);
    window.harness.run();
    window.click("Save macro");
    assert_eq!(window.tasks(), [], "the keyboard does not keep names");
    window.harness.get_by_label("Name saved");
    window.click("Keys");
    window.click("T");
    window.click("Macro");
    window.harness.get_by_label("Greeting");
}

#[test]
fn music_can_be_stopped_when_an_earlier_change_ends_late() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Waves");
    window.click("Show music");
    window.done(Ok(""), snapshot("waves"));
    window.harness.get_by_label("Stop music");
}

#[test]
fn a_macro_can_open_an_app() {
    let mut window = Window::open(snapshot("static"));
    let installed = [
        ("org.mozilla.firefox.desktop", "Firefox"),
        ("x.desktop", "X"),
    ];
    let installed = installed.map(|(id, name)| (id.into(), name.into()));
    let apps = Apps::with_installed(installed.into());
    window.events.send(Event::Apps(apps)).unwrap();
    window.click("Macros");
    window.open_macro("Macro 1");
    window.click("Open an app");
    // Cannot be saved before an app is chosen.
    window.harness.get_by_label("Choose an app");
    window.click("Save macro");
    assert_eq!(window.tasks(), []);

    window.harness.get_by_role(Role::ComboBox).click();
    window.harness.run();
    window.click("Firefox");
    window.click("Save macro");
    let tasks = window.tasks();
    let [Task::SetMacro(0, Some(new), links)] = &tasks[..] else {
        panic!("{tasks:?}");
    };
    assert_eq!(*new, macros::parse(&["text:Hi", "f14"]).unwrap());
    assert_eq!(links[0].app, "org.mozilla.firefox.desktop");

    // The saved macro still shows the app, not the combination.
    let mut saved = snapshot("static");
    saved.stored.macros = vec![(0, new.clone())];
    window.done(Ok("Macro saved"), saved);
    window.harness.get_by_role(Role::ComboBox);
}

#[test]
fn opening_another_macro_keeps_unsaved_work() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Macros");
    window.open_macro("Macro 1");
    window.click("Press a key");
    window.click("New macro");
    window.click("Press a key");
    window.click("New macro");
    window.harness.get_by_label("Macro 3 (not saved)");
    window.open_macro("Macro 2");
    window.click("Save macro");
    let enter = macros::parse(&["enter"]).unwrap();
    assert_eq!(
        window.tasks(),
        [Task::SetMacro(1, Some(enter.clone()), vec![])]
    );
    let mut saved = snapshot("breathing");
    saved.stored.macros.push((1, enter));
    window.done(Ok("Macro saved"), saved);

    window.open_macro("Macro 1");
    window.click("Undo changes");
    assert!(
        window
            .harness
            .query_by_label("Macro 1: types “Hi” and more (not saved)")
            .is_none()
    );
    window.open_macro("Macro 3");
    window.click("Discard");
    assert!(
        window
            .harness
            .query_by_label("Macro 3 (not saved)")
            .is_none()
    );
}

#[test]
fn closing_asks_about_unsaved_macros() {
    use eframe::egui::{ViewportCommand, ViewportEvent, ViewportId};
    fn close(window: &mut Window) -> bool {
        let viewport = |window: &mut Window, close: bool| {
            let viewports = &mut window.harness.input_mut().viewports;
            let events = &mut viewports.get_mut(&ViewportId::ROOT).unwrap().events;
            events.clear();
            events.extend(close.then_some(ViewportEvent::Close));
        };
        viewport(window, true);
        window.harness.step();
        let output = &window.harness.output().viewport_output[&ViewportId::ROOT];
        let refused = output.commands.contains(&ViewportCommand::CancelClose);
        viewport(window, false);
        window.harness.run();
        !refused
    }

    let mut window = Window::open(snapshot("breathing"));
    window.click("Macros");
    window.open_macro("Macro 1");
    window.click("New macro");
    assert!(close(&mut window), "nothing was written yet");

    window.click("Press a key");
    window.click("Settings");
    assert!(!close(&mut window));
    window.click("Keep editing");
    window
        .harness
        .get_by_label("Macro 2: presses Enter (not saved)");

    window.click("Save macro");
    window.click("Settings");
    let mut saved = snapshot("breathing");
    let enter = macros::parse(&["enter"]).unwrap();
    saved.stored.macros.push((1, enter));
    window.done(Ok("Macro saved"), saved);
    assert!(close(&mut window), "everything is saved");

    window.click("Macros");
    window.click("Press a key");
    assert!(!close(&mut window));
    window.click("Close without saving");
    assert!(close(&mut window), "the user agreed");
}

#[test]
fn effects_that_wait_for_keys_say_so() {
    let hint = "This effect stays dark until you press keys on your keyboard.";
    for (effect, waits) in [("ripples", true), ("waves", false)] {
        let window = Window::open(snapshot(effect));
        let shown = window.harness.query_by_label(hint).is_some();
        assert_eq!(shown, waits, "{effect}");
    }
}

#[test]
fn a_color_can_be_typed_or_picked_on_the_wheel() {
    use ak820::lighting::Color;
    let color = |rgb| {
        Task::Light(Change {
            color: Some(Color::Rgb(rgb)),
            ..Change::default()
        })
    };
    let mut window = Window::open(snapshot("static"));
    window.click("Choose color");
    let hex = window.harness.get_by_role(eframe::egui::Role::TextInput);
    hex.focus();
    window.harness.run();
    window
        .harness
        .key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
    let hex = window.harness.get_by_role(eframe::egui::Role::TextInput);
    hex.type_text("#12aB");
    window.harness.run();
    assert_eq!(window.tasks(), [], "not a whole color yet");
    let hex = window.harness.get_by_role(eframe::egui::Role::TextInput);
    hex.type_text("f0");
    window.harness.run();
    assert_eq!(window.tasks(), [color([0x12, 0xAB, 0xF0])]);

    window.click("Color wheel"); // Clicks the middle.
    let sent = window.tasks();
    assert_eq!(sent, [color([0xF0; 3])], "the shade stays");
}

#[test]
fn the_lighting_tab_saves_profiles() {
    use eframe::egui::{Key, Role};
    let holding = |effect: &str| {
        let mut holding = snapshot(effect);
        holding.profiles = vec![Profile {
            name: "Games".into(),
            saved: Ok(snapshot("waves").stored),
        }];
        holding.profile = Some("Games".into());
        holding
    };
    let save = |name: &str| [Task::SaveProfile(name.into())];
    let type_name = |window: &mut Window, name: &str| {
        window.harness.get_by_role(Role::TextInput).focus();
        window.harness.run();
        window.harness.get_by_role(Role::TextInput).type_text(name);
        window.harness.run();
        window.harness.key_press(Key::Enter);
        window.harness.run();
    };

    let mut window = Window::open(holding("fire"));
    window.click("Save profile");
    window.click("Save changes in Games");
    assert_eq!(window.tasks(), save("Games"));
    assert!(window.harness.query_by_label("Cancel").is_none());

    window.done(Ok(""), holding("waves"));
    window.click("Save profile");
    let changes = window.harness.query_by_label("Save changes in Games");
    assert!(changes.is_none(), "nothing changed");
    type_name(&mut window, "Games");
    assert_eq!(window.tasks(), [], "the name is taken");
    type_name(&mut window, " 2 ");
    assert_eq!(window.tasks(), save("Games 2"));
    assert!(window.harness.query_by_label("Cancel").is_none());
}

#[test]
fn profiles_ask_before_losing_changes() {
    let holding = |effect: &str, current: &str| {
        let mut holding = snapshot(effect);
        holding.profiles = [("Games", "waves"), ("Work", "static")]
            .map(|(name, effect)| Profile {
                name: name.into(),
                saved: Ok(snapshot(effect).stored),
            })
            .into();
        holding.profile = Some(current.into());
        holding
    };
    let use_work = |keep: Option<&str>| Task::UseProfile {
        name: "Work".into(),
        keep: keep.map(Into::into),
    };

    let mut window = Window::open(holding("waves", "Games"));
    window.click("Profiles");
    window.harness.get_by_label("In use");
    let uses = |window: &Window| -> Vec<_> {
        let all = window.harness.get_all_by_label("Use");
        all.map(|button| button.rect().center()).collect()
    };
    let press = |window: &mut Window| {
        let at = *uses(window).last().unwrap();
        window.harness.hover_at(at);
        window.harness.drag_at(at);
        window.harness.drop_at(at);
        window.harness.run();
    };
    press(&mut window);
    assert_eq!(window.tasks(), [use_work(None)], "nothing is lost");

    window.done(Ok(""), holding("fire", "Games"));
    window.harness.get_by_label("In use, with changes");
    press(&mut window);
    assert_eq!(window.tasks(), []);
    window.click("Cancel");
    assert_eq!(window.tasks(), []);
    press(&mut window);
    window.click("Save changes in Games first");
    assert_eq!(window.tasks(), [use_work(Some("Games"))]);
    assert!(window.harness.query_by_label("Cancel").is_none());
}

#[test]
fn a_new_profile_needs_its_own_name() {
    let mut taken = snapshot("waves");
    taken.profiles = vec![Profile {
        name: "Games".into(),
        saved: Err("damaged".into()),
    }];
    let mut window = Window::open(taken);
    window.click("Profiles");
    window.harness.get_by_label("Damaged");
    let name = window.harness.get_by_role(eframe::egui::Role::TextInput);
    name.type_text("Games");
    window.harness.run();
    window.click("Save profile");
    assert_eq!(window.tasks(), []);
    let name = window.harness.get_by_role(eframe::egui::Role::TextInput);
    name.click();
    window.harness.run();
    let name = window.harness.get_by_role(eframe::egui::Role::TextInput);
    name.type_text(" Work"); // The double click selected the old name.
    window.harness.run();
    window.click("Save profile");
    assert_eq!(window.tasks(), [Task::SaveProfile("Work".into())]);
}

#[test]
fn a_search_starts_empty_every_time() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Keys");
    window.click("Home");
    for _ in 0..2 {
        let list = window.harness.get_by_role(eframe::egui::Role::ComboBox);
        list.click();
        window.harness.run();
        assert!(window.harness.query_by_label("No match").is_none());
        let search = window.harness.get_by_role(eframe::egui::Role::TextInput);
        search.type_text("zzz");
        window.harness.run();
        window.harness.get_by_label("No match");
        window.harness.key_press(eframe::egui::Key::Escape);
        window.harness.run();
    }
}

#[test]
fn enter_chooses_the_exact_name() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Keys");
    window.click("Z");
    let list = window.harness.get_by_role(eframe::egui::Role::ComboBox);
    list.click();
    window.harness.run();
    let search = window.harness.get_by_role(eframe::egui::Role::TextInput);
    search.type_text("home"); // "Browser Home" comes first in the list.
    window.harness.run();
    window.harness.key_press(eframe::egui::Key::Enter);
    window.harness.run();
    let list = window.harness.get_by_role(eframe::egui::Role::ComboBox);
    assert_eq!(list.value().as_deref(), Some("Home"));
}

#[test]
fn plugging_in_reloads() {
    let mut window = Window::open(snapshot("breathing"));
    window.events.send(Event::Replugged).unwrap();
    window.harness.run();
    assert_eq!(window.tasks(), [Task::Reload]);
}

#[test]
fn a_lost_keyboard_can_be_tried_again() {
    let mut window = Window::open(snapshot("breathing"));
    window.click("Reload");
    let event = Event::Done(Ok(String::new()), Err("it is gone".into()));
    window.events.send(event).unwrap();
    window.harness.run();
    window.harness.get_by_label("It is gone");
    window.tasks();
    window.click("Try again");
    assert_eq!(window.tasks(), [Task::Reload]);
}

#[test]
fn repairing_macros_asks_first() {
    let mut damaged = snapshot("breathing");
    damaged.macros_damaged = true;
    damaged.unfinished = Some("/rescue.txt".into());
    let mut window = Window::open(damaged);
    window.click("Repair macros");
    assert_eq!(window.tasks(), []);
    window.click("Restore backup");
    assert_eq!(window.tasks(), [Task::Restore("/rescue.txt".into())]);
    assert!(window.harness.query_by_label("Restore backup").is_none());
}

#[test]
fn remembers_the_keyboard_model() {
    let folder = std::env::temp_dir().join(format!("ak820-model-{}", std::process::id()));
    let file = folder.join("model");
    let open = || Window::with_model_file(snapshot("static"), Some(file.clone()));
    let mut window = open();
    assert_eq!(window.harness.state().model.name, "White Purple");
    window.click("Settings");
    window.click("Grey Beige Red");
    assert_eq!(window.harness.state().model.name, "Grey Beige Red");
    assert_eq!(window.tasks(), [], "the keyboard stays as it is");
    let reopened = open().harness.state().model.name;
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(reopened, "Grey Beige Red");
}
