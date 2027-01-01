//! Effects, colors for single keys, and music.

use ak820::hidraw::Link;
use ak820::keys;
use ak820::lighting::{Change, Color, EFFECTS, Lighting};
use ak820::session::Snapshot;
use eframe::egui::{Align, Color32, Grid, Layout, Slider, Ui, ecolor::Hsva};

use crate::app::{App, Busy};
use crate::color_picker::color_button;
use crate::keyboard_view::{self, Look};
use crate::text::pretty;
use crate::worker::Task;

const SWATCHES: [(&str, [u8; 3]); 8] = [
    ("Red", [255, 0, 0]),
    ("Orange", [255, 90, 0]),
    ("Yellow", [255, 200, 0]),
    ("Green", [0, 255, 0]),
    ("Cyan", [0, 255, 255]),
    ("Blue", [0, 0, 255]),
    ("Magenta", [255, 0, 255]),
    ("White", [255, 255, 255]),
];

/// Effects that show nothing until a key is pressed.
const WAITING: [&str; 4] = ["point-on", "fire", "two-birds", "ripples"];

pub struct LightingTab {
    /// The color each light has now, by position, if the keyboard told it.
    pub live: Option<Vec<[u8; 3]>>,
    brush: [u8; 3],
    /// Keys touched since the mouse button went down.
    painted: Vec<usize>,
    music_rainbow: bool,
    music_color: [u8; 3],
}

impl Default for LightingTab {
    fn default() -> Self {
        Self {
            live: None,
            brush: [0, 255, 0],
            painted: Vec::new(),
            music_rainbow: true,
            music_color: [0, 160, 255],
        }
    }
}

impl App {
    pub fn lighting_tab(&mut self, ui: &mut Ui, snapshot: &mut Snapshot) {
        let custom = snapshot.stored.lighting.shows_key_colors();
        let music = self.busy == Some(Busy::Music);
        // Own colors stand still, and painting shows here before the keyboard has it.
        let moving = music || (!custom && snapshot.stored.lighting.effect().is_some());
        let live = self.lighting.live.as_deref().filter(|_| moving);
        let touched = keyboard_view::show(ui, |name, middle| Look {
            light: match live {
                Some(lights) => position(name).and_then(|at| visible(lights[at])),
                None => still(snapshot, name, middle),
            },
            ..Look::default()
        });
        // Looking all the time in the background could keep a wireless keyboard awake.
        let watched = snapshot.link == Link::Cable || ui.input(|input| input.focused);
        if moving && !music && watched {
            self.worker.look_at_lights();
        }
        ui.add_space(8.0);
        let effect = snapshot.stored.lighting.effect();
        if !music && effect.is_some_and(|effect| WAITING.contains(&effect.name)) {
            ui.label("This effect stays dark until you press keys on your keyboard.");
            ui.add_space(8.0);
        }

        if custom
            && let Some(position) = touched.pressed.or(touched.clicked).and_then(position)
            && !self.lighting.painted.contains(&position)
        {
            self.lighting.painted.push(position);
            let light = &mut snapshot.stored.key_colors[position * 4 + 1..][..3];
            light.copy_from_slice(&self.lighting.brush);
        }
        let released = !ui.input(|input| input.pointer.primary_down());
        if released && !self.lighting.painted.is_empty() {
            let keys = std::mem::take(&mut self.lighting.painted);
            self.send(Task::Paint(keys, self.lighting.brush));
        }

        let lighting = &mut snapshot.stored.lighting;
        self.effects(ui, lighting);
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            self.options(ui, lighting);
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                if ui.button("Save profile").clicked() {
                    self.ask_to_save();
                }
            });
        });
        if custom {
            self.brush(ui);
        }
        ui.separator();
        self.music(ui, snapshot.link);
    }

    /// Shows the change at once; `App::ui` sends it.
    fn change(&mut self, lighting: &mut Lighting, change: Change) {
        if let Ok(new) = lighting.with(&change) {
            *lighting = new;
            let unsent = &mut self.unsent;
            unsent.effect = change.effect.or(unsent.effect.take());
            unsent.color = change.color.or(unsent.color);
            unsent.brightness = change.brightness.or(unsent.brightness);
            unsent.speed = change.speed.or(unsent.speed);
            unsent.direction = change.direction.or(unsent.direction);
        }
    }

    fn effects(&mut self, ui: &mut Ui, lighting: &mut Lighting) {
        ui.horizontal_wrapped(|ui| {
            let current = lighting.effect().map(|effect| effect.name);
            let off = (None, "Off".to_owned());
            let effects = EFFECTS.iter().map(|effect| {
                let label = match effect.name {
                    "custom" => "Own colors".into(),
                    name => pretty(&name.replace('-', " ")),
                };
                (Some(effect.name), label)
            });
            for (name, label) in std::iter::once(off).chain(effects) {
                if ui.selectable_label(current == name, label).clicked() && current != name {
                    let effect = Some(name.unwrap_or("off").to_owned());
                    let change = Change {
                        effect,
                        ..Change::default()
                    };
                    self.change(lighting, change);
                }
            }
        });
    }

    fn options(&mut self, ui: &mut Ui, lighting: &mut Lighting) {
        let Some(effect) = lighting.effect() else {
            return;
        };
        Grid::new("options").num_columns(2).show(ui, |ui| {
            let label = ui.label("Brightness");
            let mut level = lighting.brightness();
            let slider = ui.add(Slider::new(&mut level, 1..=6)).labelled_by(label.id);
            if slider.changed() {
                let brightness = Some(level);
                self.change(
                    lighting,
                    Change {
                        brightness,
                        ..Change::default()
                    },
                );
            }
            ui.end_row();
            if effect.speed {
                let label = ui.label("Speed");
                let mut level = lighting.speed();
                let slider = ui.add(Slider::new(&mut level, 1..=6)).labelled_by(label.id);
                if slider.changed() {
                    let speed = Some(level);
                    self.change(
                        lighting,
                        Change {
                            speed,
                            ..Change::default()
                        },
                    );
                }
                ui.end_row();
            }
            if effect.color {
                ui.label("Color");
                ui.horizontal(|ui| {
                    let mut rainbow = lighting.is_rainbow();
                    let mut color = lighting.color();
                    if ui.checkbox(&mut rainbow, "Rainbow").changed() {
                        let color = Some(if rainbow {
                            Color::Rainbow
                        } else {
                            Color::Rgb(color)
                        });
                        self.change(
                            lighting,
                            Change {
                                color,
                                ..Change::default()
                            },
                        );
                    }
                    if !rainbow && color_button(ui, &mut color).changed() {
                        let color = Some(Color::Rgb(color));
                        self.change(
                            lighting,
                            Change {
                                color,
                                ..Change::default()
                            },
                        );
                    }
                });
                ui.end_row();
            }
            if !effect.directions.is_empty() {
                ui.label("Direction");
                ui.horizontal(|ui| {
                    for &direction in effect.directions {
                        let current = lighting.direction() == Some(direction);
                        let label = pretty(&direction.to_string());
                        if ui.selectable_label(current, label).clicked() && !current {
                            let direction = Some(direction);
                            self.change(
                                lighting,
                                Change {
                                    direction,
                                    ..Change::default()
                                },
                            );
                        }
                    }
                });
                ui.end_row();
            }
        });
    }

    fn brush(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.label("Click keys, or drag across them, to give them this color.");
        ui.horizontal(|ui| {
            ui.label("Color");
            color_button(ui, &mut self.lighting.brush);
            ui.add_space(8.0);
            for (name, color) in SWATCHES {
                let [red, green, blue] = color;
                let mut button = eframe::egui::Button::new("")
                    .fill(Color32::from_rgb(red, green, blue))
                    .min_size([26.0, 26.0].into());
                if self.lighting.brush == color {
                    button = button.stroke((3.0, ui.visuals().text_color()));
                }
                if ui.add(button).on_hover_text(name).clicked() {
                    self.lighting.brush = color;
                }
            }
            let dark = self.lighting.brush == [0; 3];
            if ui.selectable_label(dark, "No light").clicked() {
                self.lighting.brush = [0; 3];
            }
            ui.separator();
            if ui.button("Color all keys").clicked() {
                let all = keys::lights().map(|(_, position)| position).collect();
                self.send(Task::Paint(all, self.lighting.brush));
            }
        });
    }

    fn music(&mut self, ui: &mut Ui, link: Link) {
        ui.label("Show the sound your computer plays as bars of light.");
        ui.horizontal(|ui| {
            ui.add_enabled_ui(link == Link::Cable, |ui| {
                if ui.button("Show music").clicked() {
                    let tab = &self.lighting;
                    let color = (!tab.music_rainbow).then_some(tab.music_color);
                    self.send(Task::Music(color));
                }
                ui.checkbox(&mut self.lighting.music_rainbow, "Rainbow bars");
                if !self.lighting.music_rainbow {
                    color_button(ui, &mut self.lighting.music_color);
                }
            });
            if link != Link::Cable {
                ui.label("This needs the USB cable.");
            }
        });
    }
}

/// Where a key's light is.
fn position(name: &str) -> Option<usize> {
    keys::lights().find_map(|(n, position)| (n == name).then_some(position))
}

fn visible([red, green, blue]: [u8; 3]) -> Option<Color32> {
    (red | green | blue != 0).then(|| Color32::from_rgb(red, green, blue))
}

/// Roughly how a key is lit, for when the keyboard did not tell.
fn still(snapshot: &Snapshot, name: &str, middle: f32) -> Option<Color32> {
    let lighting = &snapshot.stored.lighting;
    let effect = lighting.effect()?;
    visible(if lighting.shows_key_colors() {
        let [_, rgb @ ..] = snapshot.stored.key_colors.as_chunks::<4>().0[position(name)?];
        rgb
    } else if effect.color && !lighting.is_rainbow() {
        lighting.color()
    } else {
        Hsva::new(middle * 0.85, 0.85, 0.95, 1.0).to_srgb()
    })
}
