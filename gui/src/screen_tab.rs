//! The picture on the keyboard's screen.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ak820::hidraw::Link;
use ak820::screen::{self, Fit};
use ak820::session::Snapshot;
use eframe::egui::{
    Align, Color32, ColorImage, Frame, Image, Layout, Slider, TextureHandle, TextureOptions, Ui,
    Vec2, load::SizedTexture,
};

use crate::app::App;
use crate::text::sentence;
use crate::theme::{MUTED, NIGHT, choices, hint, panel, primary};
use crate::worker::{Loaded, Purpose, Task, Worker};

/// What the keyboard takes to store 4096 bytes.
const MS_PER_PACKET: usize = 170;
/// The size of the preview in the window.
const SHOWN: f32 = 300.0;

/// Where a picture starts that is too wide or too high for the screen.
const MIDDLE: f32 = 0.5;

pub struct ScreenTab {
    path: PathBuf,
    fit: Fit,
    /// What to send and the shape of the original.
    picture: Option<Result<Loaded, String>>,
    /// The time of each frame in milliseconds, and the frame.
    textures: Vec<(u32, TextureHandle)>,
}

impl Default for ScreenTab {
    fn default() -> Self {
        Self {
            path: PathBuf::new(),
            fit: Fit::Fill(MIDDLE),
            picture: None,
            textures: Vec::new(),
        }
    }
}

impl ScreenTab {
    /// Starts to load another picture.
    pub fn start(&mut self, path: PathBuf, worker: &Worker, max_frames: u16) {
        let fit = match self.fit {
            Fit::Whole => Fit::Whole,
            Fit::Fill(_) => Fit::Fill(MIDDLE),
        };
        worker.load_picture(path.clone(), max_frames.into(), fit);
        *self = Self {
            path,
            fit,
            ..Self::default()
        };
    }

    pub fn set(&mut self, path: &Path, fit: Fit, picture: Result<Loaded, String>) {
        // Another choice may have been made in the meantime.
        if self.path == path && self.fit == fit {
            self.picture = Some(picture);
            self.textures.clear();
        }
    }

    /// Lets the user choose how a picture that is not square fits.
    fn fitting(&mut self, ui: &mut Ui, shape: Ordering, worker: &Worker, max_frames: u16) {
        let direction = match shape {
            Ordering::Less => "Up or down",
            Ordering::Equal => return,
            Ordering::Greater => "Left or right",
        };
        let before = self.fit;
        let fill = matches!(before, Fit::Fill(_));
        choices(ui, |ui| {
            if ui.selectable_label(fill, "Fill the screen").clicked() && !fill {
                self.fit = Fit::Fill(MIDDLE);
            }
            if ui
                .selectable_label(!fill, "Show the whole picture")
                .clicked()
            {
                self.fit = Fit::Whole;
            }
        });
        if let Fit::Fill(part) = &mut self.fit {
            ui.horizontal(|ui| {
                let label = ui.label(direction);
                let slider = Slider::new(part, 0.0..=1.0).show_value(false);
                ui.add(slider).labelled_by(label.id);
            });
        }
        if self.fit != before {
            worker.load_picture(self.path.clone(), max_frames.into(), self.fit);
        }
    }

    fn preview(&mut self, ui: &mut Ui, data: &[u8]) {
        if self.textures.is_empty() {
            let size = [screen::SIZE as usize; 2];
            let texture = |(ms, pixels): (u32, &[u8])| {
                let pixels = pixels.as_chunks::<2>().0.iter().map(|bytes| color(*bytes));
                let image = ColorImage::new(size, pixels.collect());
                let options = TextureOptions::LINEAR;
                // The last time is stored as 0.
                let ms = if ms == 0 { 100 } else { ms };
                (ms, ui.ctx().load_texture("frame", image, options))
            };
            self.textures = screen::frames(data).map(texture).collect();
        }
        let total: u32 = self.textures.iter().map(|(ms, _)| ms).sum();
        let mut left = (ui.input(|input| input.time) * 1000.0) as u64 % u64::from(total.max(1));
        for (ms, texture) in &self.textures {
            let ms = u64::from(*ms);
            if left < ms {
                let texture = SizedTexture::new(texture.id(), Vec2::splat(SHOWN));
                ui.add(Image::new(texture).corner_radius(8).alt_text("Preview"));
                if self.textures.len() > 1 {
                    let wait = Duration::from_millis(ms - left);
                    ui.ctx().request_repaint_after(wait);
                }
                return;
            }
            left -= ms;
        }
    }
}

fn color(bytes: [u8; 2]) -> Color32 {
    let pixel = u16::from_le_bytes(bytes);
    let part = |shift: u16, bits: u16| {
        let max = (1 << bits) - 1;
        ((pixel >> shift & max) * 255 / max) as u8
    };
    Color32::from_rgb(part(11, 5), part(5, 6), part(0, 5))
}

impl App {
    pub fn screen_tab(&mut self, ui: &mut Ui, snapshot: &Snapshot) {
        let dropped = ui.input(|input| {
            let first = input.raw.dropped_files.first();
            first.map(|file| file.path().to_owned())
        });
        if let Some(path) = dropped {
            self.load_picture(path);
        }
        ui.heading("Put a picture on the keyboard's screen");
        ui.label("It can be a still picture or an animation.");
        ui.add_space(8.0);
        let picture = self.screen.picture.clone();
        panel(ui, |ui| {
            ui.horizontal_top(|ui| {
                // Looks like the screen itself.
                let bezel = Frame::new().fill(NIGHT).corner_radius(18).inner_margin(14);
                bezel.show(ui, |ui| match &picture {
                    Some(Ok((data, _))) => self.screen.preview(ui, data),
                    _ => {
                        let middle = Layout::centered_and_justified(ui.layout().main_dir());
                        ui.allocate_ui_with_layout(Vec2::splat(SHOWN), middle, |ui| {
                            ui.colored_label(MUTED, "Drop a picture here");
                        });
                    }
                });
                ui.add_space(12.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    self.picture_options(ui, snapshot, picture);
                });
            });
        });
        ui.add_space(4.0);
        hint(
            ui,
            "On the keyboard, Fn+Delete switches between the picture and the clock page.",
        );
    }

    fn picture_options(
        &mut self,
        ui: &mut Ui,
        snapshot: &Snapshot,
        picture: Option<Result<Loaded, String>>,
    ) {
        let cable = snapshot.link == Link::Cable;
        match picture {
            None if self.screen.path.as_os_str().is_empty() => {
                ui.label("The screen takes pictures in PNG, JPEG, GIF, WebP and BMP.");
                ui.label("You see here how it will look before anything is sent.");
            }
            None => {
                ui.label("Reading the picture");
            }
            Some(Err(problem)) => {
                ui.colored_label(ui.visuals().error_fg_color, sentence(&problem));
            }
            Some(Ok((data, shape))) => {
                let name = self.screen.path.file_name().unwrap_or_default();
                ui.heading(name.to_string_lossy());
                let max = snapshot.info.screen_max_frames;
                self.screen.fitting(ui, shape, &self.worker, max);
                let time = match data.len().div_ceil(4096) * MS_PER_PACKET / 1000 + 1 {
                    seconds @ ..90 => format!("{seconds} seconds"),
                    seconds => format!("{} minutes", (seconds + 30) / 60),
                };
                ui.label(match screen::frames(&data).len() {
                    1 => format!("Still picture, takes about {time} to send"),
                    frames => {
                        format!("Animation with {frames} frames, takes about {time} to send")
                    }
                });
                hint(
                    ui,
                    "This replaces the picture on the keyboard, which cannot be copied back first.",
                );
                ui.add_space(8.0);
                let button = primary("Send to keyboard");
                if ui.add_enabled(cable, button).clicked() {
                    self.send(Task::SendPicture(data));
                }
            }
        }
        if ui.button("Choose a picture").clicked() {
            self.worker.choose(Purpose::Picture);
        }
        if !cable {
            hint(ui, "Sending a picture needs the USB cable.");
        }
    }
}
