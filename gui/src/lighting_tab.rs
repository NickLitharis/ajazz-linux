//! Effects, colors for single keys, and music.

use ak820::hidraw::Link;
use ak820::keys;
use ak820::lighting::{Change, Color, EFFECTS, Lighting};
use ak820::session::Snapshot;
use eframe::egui::{Color32, Grid, Slider, Ui, ecolor::Hsva};

use crate::app::App;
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

pub struct LightingTab {
    brush: [u8; 3],
    /// Keys touched since the mouse button went down.
    painted: Vec<usize>,
    music_rainbow: bool,
    music_color: [u8; 3],
}

impl Default for LightingTab {
    fn default() -> Self {
        Self {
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
        let touched = keyboard_view::show(ui, |name, middle| Look {
            light: light(snapshot, name, middle),
            ..Look::default()
        });
        ui.add_space(8.0);

        if custom && let Some(name) = touched.pressed.or(touched.clicked) {
            let position = keys::lights().find_map(|(n, p)| (n == name).then_some(p));
            if let Some(position) = position
                && !self.lighting.painted.contains(&position)
            {
                self.lighting.painted.push(position);
                let light = &mut snapshot.stored.key_colors[position * 4 + 1..][..3];
                light.copy_from_slice(&self.lighting.brush);
            }
        }
        let released = !ui.input(|input| input.pointer.primary_down());
        if released && !self.lighting.painted.is_empty() {
            let keys = std::mem::take(&mut self.lighting.painted);
            self.send(Task::Paint(keys, self.lighting.brush));
        }

        let lighting = &mut snapshot.stored.lighting;
        self.effects(ui, lighting);
        self.options(ui, lighting);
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
        ui.add_space(4.0);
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
                    if !rainbow && ui.color_edit_button_srgb(&mut color).changed() {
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
            ui.color_edit_button_srgb(&mut self.lighting.brush)
                .on_hover_text("Choose any color");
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
                    ui.color_edit_button_srgb(&mut self.lighting.music_color);
                }
            });
            if link != Link::Cable {
                ui.label("This needs the USB cable.");
            }
        });
    }
}

/// Roughly how a key is lit. Moving effects are shown standing still.
fn light(snapshot: &Snapshot, name: &str, middle: f32) -> Option<Color32> {
    let lighting = &snapshot.stored.lighting;
    let effect = lighting.effect()?;
    let [red, green, blue] = if lighting.shows_key_colors() {
        let position = keys::lights().find_map(|(n, p)| (n == name).then_some(p))?;
        let colors = snapshot.stored.key_colors.as_chunks::<4>().0;
        match colors[position] {
            [_, 0, 0, 0] => return None,
            [_, rgb @ ..] => rgb,
        }
    } else if effect.color && !lighting.is_rainbow() {
        lighting.color()
    } else {
        Hsva::new(middle * 0.85, 0.85, 0.95, 1.0).to_srgb()
    };
    Some(Color32::from_rgb(red, green, blue))
}
