//! Effects, colors for single keys, and music.

use ak820::hidraw::Link;
use ak820::keyboard::Backup;
use ak820::keys;
use ak820::lighting::{Change, Color, EFFECTS, Lighting, MAX_LEVEL};
use ak820::session::Snapshot;
use eframe::egui::{
    Align, Color32, Layout, Role, Sense, Slider, Stroke, Ui, WidgetInfo, ecolor::Hsva, vec2,
};

use crate::app::{App, Busy, Tab};
use crate::color_picker::color_button;
use crate::effect_tile;
use crate::keyboard_view::{self, Look};
use crate::text::pretty;
use crate::theme::{choices, hint, panel, primary};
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

/// The width of the column with the options.
const OPTIONS: f32 = 300.0;

pub struct LightingTab {
    /// The color each light has now, by position, if the keyboard told it.
    pub live: Option<Vec<[u8; 3]>>,
    brush: [u8; 3],
    /// Keys touched since the mouse button went down.
    painted: Vec<usize>,
    /// The colors before that.
    before: Vec<u8>,
    music_rainbow: bool,
    music_color: [u8; 3],
}

impl Default for LightingTab {
    fn default() -> Self {
        Self {
            live: None,
            brush: [0, 255, 0],
            painted: Vec::new(),
            before: Vec::new(),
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
        let lit = music || snapshot.stored.lighting.effect().is_some();
        let touched = keyboard_view::show(ui, self.model, lit, |name, middle| Look {
            light: match live {
                Some(lights) => position(name).and_then(|at| visible(lights[at])),
                None if music => None,
                None => still(snapshot, name, middle),
            },
            ..Look::default()
        });
        if touched.screen {
            self.tab = Tab::Screen;
        }
        // Looking all the time in the background could keep a wireless keyboard awake.
        let watched = snapshot.link == Link::Cable || ui.input(|input| input.focused);
        if moving && !music && watched {
            self.worker.look_at_lights();
        }
        ui.add_space(8.0);

        if custom
            && let Some(position) = touched.pressed.or(touched.clicked).and_then(position)
            && !self.lighting.painted.contains(&position)
        {
            if self.lighting.painted.is_empty() {
                self.lighting.before.clone_from(&snapshot.stored.key_colors);
            }
            self.lighting.painted.push(position);
            let light = &mut snapshot.stored.key_colors[position * 4 + 1..][..3];
            light.copy_from_slice(&self.lighting.brush);
        }
        let released = !ui.input(|input| input.pointer.primary_down());
        if released && !self.lighting.painted.is_empty() {
            let keys = std::mem::take(&mut self.lighting.painted);
            let before = std::mem::take(&mut self.lighting.before);
            let paint = Task::Paint(keys, self.lighting.brush);
            self.send_with_undo(paint, Task::Unpaint(before));
        }

        let link = snapshot.link;
        let Backup {
            lighting,
            key_colors,
            ..
        } = &mut snapshot.stored;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let left = ui.available_width() - OPTIONS - 12.0;
            let down = Layout::top_down(Align::Min);
            ui.allocate_ui_with_layout(vec2(left, 0.0), down, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                panel(ui, |ui| self.effects(ui, lighting));
            });
            ui.allocate_ui_with_layout(vec2(OPTIONS, 0.0), down, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                panel(ui, |ui| self.music(ui, link));
                if lighting.effect().is_some() {
                    panel(ui, |ui| self.options(ui, lighting, key_colors));
                }
            });
        });
        ui.add_space(8.0);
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
        // "Point off" goes dark where you type, so it belongs with the ones that wait.
        let typing = |name: &str| WAITING.contains(&name) || name == "point-off";
        let named = |name: &'static str| match name {
            "custom" => (name, "Own colors".into()),
            _ => (name, pretty(&name.replace('-', " "))),
        };
        // The ones that stand still come first.
        let still = ["off", "static", "custom"];
        let names = || EFFECTS.iter().map(|effect| effect.name);
        let moving = names().filter(|name| !still.contains(name) && !typing(name));
        self.tiles(ui, lighting, still.into_iter().chain(moving).map(named));
        ui.add_space(4.0);
        hint(ui, "These answer to your typing");
        self.tiles(ui, lighting, names().filter(|name| typing(name)).map(named));
    }

    fn tiles(
        &mut self,
        ui: &mut Ui,
        lighting: &mut Lighting,
        effects: impl Iterator<Item = (&'static str, String)>,
    ) {
        let gap = ui.spacing().item_spacing.x;
        let room = ui.available_width() + gap;
        let width = room / (room / (90.0 + gap)).floor() - gap - 0.1;
        ui.horizontal_wrapped(|ui| {
            for (name, label) in effects {
                let current = lighting.effect().map_or("off", |effect| effect.name);
                let color = match lighting.is_rainbow() {
                    true => None,
                    false => visible(lighting.color()),
                };
                let chosen = current == name;
                if effect_tile::show(ui, width, name, &label, chosen, color) && !chosen {
                    let effect = Some(name.to_owned());
                    let change = Change {
                        effect,
                        ..Change::default()
                    };
                    self.change(lighting, change);
                }
            }
        });
    }

    fn options(&mut self, ui: &mut Ui, lighting: &mut Lighting, key_colors: &[u8]) {
        let Some(effect) = lighting.effect() else {
            return;
        };
        if let Some(level) = level(ui, "Brightness", lighting.brightness()) {
            let change = Change {
                brightness: Some(level),
                ..Change::default()
            };
            self.change(lighting, change);
        }
        if effect.color {
            let (was, mut color) = (lighting.is_rainbow(), lighting.color());
            let mut rainbow = was;
            let mut changed = false;
            ui.horizontal(|ui| {
                ui.label("Color");
                changed = color_button(ui, &mut color).changed();
                ui.add_space(4.0);
                ui.checkbox(&mut rainbow, "Rainbow");
            });
            changed |= swatches(ui, &mut color, was);
            if changed || rainbow != was {
                let color = match rainbow && !changed {
                    true => Color::Rainbow,
                    false => Color::Rgb(color),
                };
                let change = Change {
                    color: Some(color),
                    ..Change::default()
                };
                self.change(lighting, change);
            }
        }
        if effect.speed
            && let Some(level) = level(ui, "Speed", lighting.speed())
        {
            let change = Change {
                speed: Some(level),
                ..Change::default()
            };
            self.change(lighting, change);
        }
        if !effect.directions.is_empty() {
            ui.horizontal(|ui| {
                ui.label("Direction");
                choices(ui, |ui| {
                    for &direction in effect.directions {
                        let current = lighting.direction() == Some(direction);
                        let label = pretty(&direction.to_string());
                        if ui.selectable_label(current, label).clicked() && !current {
                            let change = Change {
                                direction: Some(direction),
                                ..Change::default()
                            };
                            self.change(lighting, change);
                        }
                    }
                });
            });
        }
        if lighting.shows_key_colors() {
            self.brush(ui, key_colors);
        }
        if WAITING.contains(&effect.name) && self.busy != Some(Busy::Music) {
            hint(
                ui,
                "This effect stays dark until you press keys on your keyboard.",
            );
        }
    }

    fn brush(&mut self, ui: &mut Ui, key_colors: &[u8]) {
        ui.add_space(4.0);
        ui.label("Choose a color, then click keys or drag across them.");
        ui.horizontal(|ui| {
            color_button(ui, &mut self.lighting.brush);
            let dark = self.lighting.brush == [0; 3];
            if ui.selectable_label(dark, "No light").clicked() {
                self.lighting.brush = [0; 3];
            }
        });
        swatches(ui, &mut self.lighting.brush, false);
        if ui.button("Color all keys").clicked() {
            let all = keys::lights().map(|(_, position)| position).collect();
            let paint = Task::Paint(all, self.lighting.brush);
            self.send_with_undo(paint, Task::Unpaint(key_colors.to_vec()));
        }
    }

    fn music(&mut self, ui: &mut Ui, link: Link) {
        ui.label("Dance to your computer's sound");
        ui.add_enabled_ui(link == Link::Cable, |ui| {
            ui.horizontal(|ui| {
                let playing = self.busy == Some(Busy::Music);
                let text = if playing { "Stop music" } else { "Show music" };
                let button = ui.add_enabled(!self.stopping, primary(text));
                if button.clicked() && playing {
                    self.stop_music();
                } else if button.clicked() {
                    let tab = &self.lighting;
                    let color = (!tab.music_rainbow).then_some(tab.music_color);
                    self.send(Task::Music(color));
                }
                ui.checkbox(&mut self.lighting.music_rainbow, "Rainbow bars");
                if !self.lighting.music_rainbow {
                    color_button(ui, &mut self.lighting.music_color);
                }
            });
        });
        if link != Link::Cable {
            hint(ui, "This needs the USB cable.");
        }
    }
}

/// A slider for brightness or speed. Returns the new level.
fn level(ui: &mut Ui, name: &str, mut level: u8) -> Option<u8> {
    let slider = ui.horizontal(|ui| {
        let left = ui.cursor().min.x;
        let label = ui.label(name);
        // Puts the sliders below each other.
        ui.add_space(84.0 - (ui.cursor().min.x - left));
        ui.spacing_mut().slider_width = ui.available_width() - 48.0;
        let slider = Slider::new(&mut level, 0..=MAX_LEVEL);
        ui.add(slider).labelled_by(label.id)
    });
    slider.inner.changed().then_some(level)
}

/// Common colors. Returns whether one was chosen. With `faded`, none of them is in use.
fn swatches(ui: &mut Ui, color: &mut [u8; 3], faded: bool) -> bool {
    let before = *color;
    let mut clicked = false;
    ui.horizontal(|ui| {
        for (name, swatch) in SWATCHES {
            let (rect, response) = ui.allocate_exact_size(vec2(25.0, 25.0), Sense::click());
            let chosen = !faded && before == swatch;
            let enabled = ui.is_enabled();
            response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, chosen, name));
            let painter = ui.painter();
            let [red, green, blue] = swatch;
            let fill = Color32::from_rgb(red, green, blue);
            painter.circle_filled(rect.center(), 9.5, fill);
            if chosen || response.hovered() || response.has_focus() {
                let width = if chosen { 2.5 } else { 1.0 };
                let stroke = Stroke::new(width, ui.visuals().text_color());
                painter.circle_stroke(rect.center(), 11.5, stroke);
            }
            if response.on_hover_text(name).clicked() {
                *color = swatch;
                clicked = true;
            }
        }
    });
    clicked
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
