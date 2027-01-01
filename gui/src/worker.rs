//! Talks to the keyboard on its own thread, so that the window never freezes.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ak820::apps::{self, Apps, Link};
use ak820::keys::{Entry, Key};
use ak820::lighting::Change;
use ak820::profiles;
use ak820::screen::{self, Fit};
use ak820::session::{self, Preview, Snapshot};
use ak820::settings::Setting;
use eframe::egui::Context;

/// How often to look whether the keyboard was plugged in or out.
const LOOK: Duration = Duration::from_secs(2);
/// What the system takes to let the user open a keyboard that was just plugged in.
const SETTLE: Duration = Duration::from_millis(500);
/// The least time between two looks at the lights.
const FRAME: Duration = Duration::from_millis(33);
/// How long to leave the lights alone after they could not be read.
const RETRY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq)]
pub enum Task {
    Reload,
    Light(Change),
    Paint(Vec<usize>, [u8; 3]),
    /// Puts back the colors that the keys had.
    Unpaint(Vec<u8>),
    Music(Option<[u8; 3]>),
    Remap(Key, Option<Entry>),
    Pair(Key, Key, Entry),
    Unpair(Key),
    /// The macro, and the apps that it opens.
    SetMacro(usize, Option<Vec<u8>>, Vec<Link>),
    Set(Setting, u8),
    SetClock,
    Backup(PathBuf),
    Restore(PathBuf),
    SaveProfile(String),
    /// Saves the keyboard as the profile `keep` first, if there is one.
    UseProfile {
        name: String,
        keep: Option<String>,
    },
    DeleteProfile(String),
    SendPicture(Arc<[u8]>),
}

/// What a chosen file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    SaveBackup,
    Restore,
    Picture,
}

/// What to send, and the picture's width compared to its height.
pub type Loaded = (Arc<[u8]>, std::cmp::Ordering);

pub enum Event {
    /// A task ended, and this is what the keyboard holds now.
    Done(Result<String, String>, Result<Box<Snapshot>, String>),
    /// The keyboard was plugged in or out.
    Replugged,
    /// The color each light has now, by position, unless that is unknown.
    Lights(Option<Vec<[u8; 3]>>),
    /// The part of the picture that has been sent, from 0 to 1.
    Progress(f32),
    Chosen(Purpose, PathBuf),
    /// The picture, and how it was asked to fit.
    Picture(PathBuf, Fit, Result<Loaded, String>),
    /// What macros can open.
    Apps(Apps),
}

pub struct Worker {
    /// `None` only while closing.
    tasks: Option<Sender<Task>>,
    events: Receiver<Event>,
    report: Reporter,
    stop_music: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// Wakes the thread that looks at the lights.
    look: SyncSender<()>,
}

#[derive(Clone)]
struct Reporter {
    events: Sender<Event>,
    ctx: Context,
}

impl Reporter {
    fn send(&self, event: Event) {
        // Fails only while the window closes.
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }
}

impl Worker {
    pub fn start(ctx: Context) -> Self {
        let (mut worker, tasks) = Self::idle(ctx);
        let (look, looks) = sync_channel(1);
        worker.look = look;
        let lights = worker.report.clone();
        // Not waited for when the window closes, because it only reads.
        std::thread::spawn(move || watch_lights(&looks, &lights));
        let apps = worker.report.clone();
        std::thread::spawn(move || apps.send(Event::Apps(Apps::load())));
        let (report, stop) = (worker.report.clone(), worker.stop_music.clone());
        worker.thread = Some(std::thread::spawn(move || {
            let mut link = None;
            loop {
                match tasks.recv_timeout(LOOK) {
                    Ok(task) => {
                        let outcome = run(task, &report, &stop);
                        link = session::link();
                        report.send(Event::Done(outcome, session::load().map(Box::new)));
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        let now = session::link();
                        if now != link {
                            link = now;
                            std::thread::sleep(SETTLE);
                            report.send(Event::Replugged);
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        }));
        worker
    }

    /// A worker that leaves its tasks to the caller.
    fn idle(ctx: Context) -> (Self, Receiver<Task>) {
        let (sender, tasks) = channel();
        let (events_sender, events) = channel();
        let worker = Self {
            tasks: Some(sender),
            events,
            report: Reporter {
                events: events_sender,
                ctx,
            },
            stop_music: Arc::default(),
            thread: None,
            look: sync_channel(1).0,
        };
        (worker, tasks)
    }

    #[cfg(test)]
    pub fn for_test(ctx: Context) -> (Self, Receiver<Task>, Sender<Event>) {
        let (worker, tasks) = Self::idle(ctx);
        let events = worker.report.events.clone();
        (worker, tasks, events)
    }

    pub fn send(&self, task: Task) {
        if let Task::Music(_) = task {
            self.stop_music.store(false, Ordering::Relaxed);
        }
        if let Some(tasks) = &self.tasks {
            // The thread only ends when this sender is gone.
            let _ = tasks.send(task);
        }
    }

    /// Asks for one `Event::Lights`.
    pub fn look_at_lights(&self) {
        // Fails if that was already asked.
        let _ = self.look.try_send(());
    }

    pub fn stop_music(&self) {
        self.stop_music.store(true, Ordering::Relaxed);
    }

    pub fn event(&self) -> Option<Event> {
        self.events.try_recv().ok()
    }

    /// Lets the user pick a file without freezing the window.
    pub fn choose(&self, purpose: Purpose) {
        let report = self.report.clone();
        std::thread::spawn(move || {
            let dialog = rfd::FileDialog::new();
            let chosen = match purpose {
                Purpose::SaveBackup => dialog
                    .set_title("Save backup")
                    .set_file_name("ak820-backup.txt")
                    .save_file(),
                Purpose::Restore => dialog
                    .set_title("Choose a backup")
                    .add_filter("Backups", &["txt"])
                    .pick_file(),
                Purpose::Picture => dialog
                    .set_title("Choose a picture")
                    .add_filter("Pictures", &["gif", "png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file(),
            };
            if let Some(path) = chosen {
                report.send(Event::Chosen(purpose, path));
            }
        });
    }

    pub fn load_picture(&self, path: PathBuf, max_frames: usize, fit: Fit) {
        let report = self.report.clone();
        std::thread::spawn(move || {
            let picture = screen::load(&path, max_frames, fit);
            let loaded = picture.map(|picture| (picture.data.into(), picture.shape));
            report.send(Event::Picture(path, fit, loaded));
        });
    }
}

impl Drop for Worker {
    /// Waits for changes that are still being written.
    fn drop(&mut self) {
        self.stop_music();
        self.tasks = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Reads the lights each time the window asks, so that nothing is read while it is hidden.
fn watch_lights(looks: &Receiver<()>, report: &Reporter) {
    let mut preview = None;
    while looks.recv().is_ok() {
        let start = Instant::now();
        let lights = loop {
            let opened = match preview.take() {
                Some(opened) => Ok(opened),
                None => Preview::open(),
            };
            match opened.and_then(|opened| Ok((opened.lights()?, opened))) {
                Ok((Some(lights), opened)) => {
                    preview = Some(opened);
                    break Some(lights);
                }
                Ok((None, opened)) => {
                    preview = Some(opened);
                    std::thread::sleep(FRAME);
                }
                Err(_) => break None,
            }
        };
        if lights.is_none() {
            std::thread::sleep(RETRY);
        }
        report.send(Event::Lights(lights));
        std::thread::sleep(FRAME.saturating_sub(start.elapsed()));
    }
}

/// Returns what to tell the user, which is empty if the window already shows it.
fn run(task: Task, report: &Reporter, stop_music: &AtomicBool) -> Result<String, String> {
    let text = |e: std::io::Error| e.to_string();
    let done = match task {
        Task::Reload => "",
        Task::Light(change) => {
            let keyboard = session::open()?;
            let current = keyboard.lighting().map_err(text)?;
            let wanted = current.with(&change)?;
            if wanted != current {
                keyboard.set_lighting(&wanted).map_err(text)?;
            }
            ""
        }
        Task::Paint(positions, color) => {
            session::open()?
                .set_key_colors(&positions, color)
                .map_err(text)?;
            "Colors changed"
        }
        Task::Unpaint(before) => {
            session::open()?
                .put_back_key_colors(&before)
                .map_err(text)?;
            "Colors put back"
        }
        Task::Music(color) => {
            session::play_music(color, stop_music, |lights| {
                report.send(Event::Lights(Some(lights)));
            })?;
            ""
        }
        Task::Remap(key, new) => {
            session::open()?.remap(key, new).map_err(text)?;
            "Key changed"
        }
        Task::Pair(first, second, entry) => {
            session::open()?.pair(first, second, entry).map_err(text)?;
            "Keys paired"
        }
        Task::Unpair(key) => {
            session::open()?.unpair(key).map_err(text)?;
            "Both keys are back to normal"
        }
        Task::SetMacro(slot, new, links) => {
            apps::connect(&links)?;
            let done = match new {
                Some(_) => "Macro saved",
                None => "Macro deleted",
            };
            session::set_macro(slot, new)?;
            done
        }
        Task::Set(setting, value) => {
            session::open()?.set_setting(setting, value).map_err(text)?;
            ""
        }
        Task::SetClock => {
            session::set_clock()?;
            "Clock set"
        }
        Task::Backup(path) => {
            // The file dialog has already asked whether to replace a file.
            session::backup(&path, true)?;
            return Ok(format!("Backup saved as {}", path.display()));
        }
        Task::Restore(path) => match session::restore(&path, false)?.is_empty() {
            true => "The keyboard already matches the backup",
            false => "Backup restored",
        },
        Task::SaveProfile(name) => {
            profiles::save(&name)?;
            return Ok(format!("Saved {name}"));
        }
        Task::UseProfile { name, keep } => {
            if let Some(keep) = keep {
                profiles::save(&keep)?;
            }
            profiles::switch(&name)?;
            return Ok(format!("Now using {name}"));
        }
        Task::DeleteProfile(name) => {
            profiles::delete(&name)?;
            return Ok(format!("Deleted {name}"));
        }
        Task::SendPicture(data) => {
            session::send_picture(&data, |sent, count| {
                report.send(Event::Progress(f32::from(sent) / f32::from(count)));
            })?;
            "Picture sent. Fn+Delete switches between the picture and the clock page."
        }
    };
    Ok(done.into())
}
