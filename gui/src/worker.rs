//! Talks to the keyboard on its own thread, so that the window never freezes.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use ak820::keys::{Entry, Key};
use ak820::lighting::Change;
use ak820::screen;
use ak820::session::{self, Snapshot};
use ak820::settings::Setting;
use eframe::egui::Context;

/// How often to look whether the keyboard was plugged in or out.
const LOOK: Duration = Duration::from_secs(2);
/// What the system takes to let the user open a keyboard that was just plugged in.
const SETTLE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq)]
pub enum Task {
    Reload,
    Light(Change),
    Paint(Vec<usize>, [u8; 3]),
    Music(Option<[u8; 3]>),
    Remap(Key, Option<Entry>),
    Pair(Key, Key, Entry),
    Unpair(Key),
    SetMacro(usize, Option<Vec<u8>>),
    Set(Setting, u8),
    SetClock,
    Backup(PathBuf),
    Restore(PathBuf),
    SendPicture(Arc<[u8]>),
}

/// What a chosen file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    SaveBackup,
    Restore,
    Picture,
}

pub enum Event {
    /// A task ended, and this is what the keyboard holds now.
    Done(Result<String, String>, Result<Box<Snapshot>, String>),
    /// The keyboard was plugged in or out.
    Replugged,
    /// The part of the picture that has been sent, from 0 to 1.
    Progress(f32),
    Chosen(Purpose, PathBuf),
    Picture(Result<Arc<[u8]>, String>),
}

pub struct Worker {
    /// `None` only while closing.
    tasks: Option<Sender<Task>>,
    events: Receiver<Event>,
    report: Reporter,
    stop_music: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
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

    pub fn load_picture(&self, path: PathBuf, max_frames: usize) {
        let report = self.report.clone();
        std::thread::spawn(move || {
            let data = screen::load(&path, max_frames).map(Arc::from);
            report.send(Event::Picture(data));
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
            ""
        }
        Task::Music(color) => {
            session::play_music(color, stop_music)?;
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
        Task::SetMacro(slot, new) => {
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
        Task::SendPicture(data) => {
            session::send_picture(&data, |sent, count| {
                report.send(Event::Progress(f32::from(sent) / f32::from(count)));
            })?;
            "Picture sent. Fn+Delete switches between the picture and the clock page."
        }
    };
    Ok(done.into())
}
