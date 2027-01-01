//! The picture on the keyboard's screen.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ak820::hidraw::Link;
use ak820::screen;
use ak820::session::Snapshot;
use eframe::egui::{
    Color32, ColorImage, Image, TextureHandle, TextureOptions, Ui, load::SizedTexture, vec2,
};

use crate::app::App;
use crate::text::sentence;
use crate::worker::{Purpose, Task};

/// What the keyboard takes to store 4096 bytes.
const MS_PER_PACKET: usize = 170;

#[derive(Default)]
pub struct ScreenTab {
    name: String,
    picture: Option<Result<Arc<[u8]>, String>>,
    /// The time of each frame in milliseconds, and the frame.
    textures: Vec<(u32, TextureHandle)>,
}

impl ScreenTab {
    pub fn start(&mut self, path: &Path) {
        let name = path.file_name().unwrap_or_default();
        *self = Self {
            name: name.to_string_lossy().into_owned(),
            ..Self::default()
        };
    }

    pub fn set(&mut self, picture: Result<Arc<[u8]>, String>) {
        self.picture = Some(picture);
        self.textures.clear();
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
                let texture = SizedTexture::new(texture.id(), vec2(192.0, 192.0));
                ui.add(Image::new(texture).corner_radius(6).alt_text("Preview"));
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
        ui.add_space(8.0);
        let dropped = ui.input(|input| {
            let first = input.raw.dropped_files.first();
            first.map(|file| file.path().to_owned())
        });
        if let Some(path) = dropped {
            self.load_picture(path);
        }
        ui.label("Put a picture or an animation on the keyboard's screen.");
        ui.horizontal(|ui| {
            if ui.button("Choose a picture").clicked() {
                self.worker.choose(Purpose::Picture);
            }
            ui.label("or drop a file here");
        });
        ui.add_space(8.0);
        match self.screen.picture.clone() {
            None if self.screen.name.is_empty() => {}
            None => {
                ui.label("Reading the picture");
            }
            Some(Err(problem)) => {
                ui.colored_label(ui.visuals().error_fg_color, sentence(&problem));
            }
            Some(Ok(data)) => {
                ui.horizontal(|ui| {
                    self.screen.preview(ui, &data);
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(&self.screen.name);
                        let frames = screen::frames(&data).len();
                        let time = match data.len().div_ceil(4096) * MS_PER_PACKET / 1000 + 1 {
                            seconds @ ..90 => format!("{seconds} seconds"),
                            seconds => format!("{} minutes", (seconds + 30) / 60),
                        };
                        ui.label(match frames {
                            1 => format!("Still picture, takes about {time} to send"),
                            _ => format!(
                                "Animation with {frames} frames, takes about {time} to send"
                            ),
                        });
                        ui.label(
                            "This replaces the picture on the keyboard, which cannot be copied \
                             back first.",
                        );
                        let cable = snapshot.link == Link::Cable;
                        let button = eframe::egui::Button::new("Send to keyboard");
                        if ui.add_enabled(cable, button).clicked() {
                            self.send(Task::SendPicture(data));
                        }
                    });
                });
            }
        }
        if snapshot.link != Link::Cable {
            ui.label("Sending a picture needs the USB cable.");
        }
        ui.add_space(8.0);
        ui.label("On the keyboard, Fn+Delete switches between the picture and the clock page.");
    }
}
