//! Whole operations on the connected keyboard, for the command line and the window app.

use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

use crate::hidraw::{self, Interface, Link};
use crate::keyboard::{self, Backup, Keyboard};
use crate::music;
use crate::profiles::{self, Profile};
use crate::protocol::{DeviceInfo, Write};

/// Everything there is to know about the connected keyboard.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub link: Link,
    pub info: DeviceInfo,
    /// Without macros if they are damaged.
    pub stored: Backup,
    pub macros_damaged: bool,
    pub default_fn_keys: Vec<u8>,
    /// The backup left behind by a macro change that did not finish.
    pub unfinished: Option<PathBuf>,
    pub profiles: Vec<Profile>,
    /// The name of the profile that was saved or used last.
    pub profile: Option<String>,
}

impl Snapshot {
    /// Whether the keyboard holds exactly what `profile` does.
    pub fn holds(&self, profile: &Profile) -> bool {
        let saved = profile.saved.as_ref();
        !self.macros_damaged && saved.is_ok_and(|saved| *saved == self.stored)
    }

    pub fn current_profile(&self) -> Option<&Profile> {
        let name = self.profile.as_ref()?;
        self.profiles.iter().find(|profile| profile.name == *name)
    }
}

pub fn interfaces() -> Result<Vec<Interface>, String> {
    let found = hidraw::interfaces().map_err(|e| format!("cannot list HID devices: {e}"))?;
    if found.is_empty() {
        return Err("no AK820 Pro found; connect its USB cable or its wireless receiver".into());
    }
    Ok(found)
}

pub fn open() -> Result<Keyboard<File>, String> {
    open_interface(hidraw::control(&interfaces()?)?).map(Keyboard)
}

fn open_interface(interface: &Interface) -> Result<File, String> {
    hidraw::open(interface).map_err(|e| format!("cannot open {}: {e}", interface.node.display()))
}

pub fn load() -> Result<Snapshot, String> {
    let found = interfaces()?;
    let control = hidraw::control(&found)?;
    let keyboard = open_interface(control).map(Keyboard)?;
    let (info, _) = keyboard.device_info().map_err(|e| e.to_string())?;
    let (stored, macros_damaged) = keyboard
        .read_all(info.macro_space)
        .map_err(|e| e.to_string())?;
    Ok(Snapshot {
        link: control.link,
        info,
        stored,
        macros_damaged,
        default_fn_keys: keyboard.default_fn_keys().map_err(|e| e.to_string())?,
        unfinished: rescue_file().ok().filter(|path| path.exists()),
        profiles: profiles::list().unwrap_or_default(),
        profile: profiles::current(),
    })
}

/// Where a backup is kept while macros are being changed.
fn rescue_file() -> Result<PathBuf, String> {
    user_folder("XDG_STATE_HOME", ".local/state").map(|path| path.join("before-macro-change.txt"))
}

/// Our folder in the one `variable` names, or else in `default` in the home folder.
pub(crate) fn user_folder(variable: &str, default: &str) -> Result<PathBuf, String> {
    let parent = match std::env::var_os(variable).map(PathBuf::from) {
        Some(path) if path.is_absolute() => path,
        _ => std::env::home_dir()
            .ok_or("cannot find your home folder")?
            .join(default),
    };
    Ok(parent.join("ak820"))
}

pub(crate) fn create_parent(path: &Path) -> Result<(), String> {
    match path.parent() {
        Some(folder) => fs::create_dir_all(folder)
            .map_err(|e| format!("cannot create {}: {e}", folder.display())),
        None => Ok(()),
    }
}

/// Stores a macro, or deletes it if `new` is `None`.
pub fn set_macro(slot: usize, new: Option<Vec<u8>>) -> Result<(), String> {
    let rescue = rescue_file()?;
    create_parent(&rescue)?;
    open()?
        .set_macro(slot, new, &rescue)
        .map_err(|e| e.to_string())
}

/// How the keyboard is connected, without opening it.
pub fn link() -> Option<Link> {
    let found = interfaces().ok()?;
    hidraw::control(&found).ok().map(|control| control.link)
}

/// Saves everything to a file, and returns what was saved. Fails if the file exists, unless
/// it may be replaced.
pub fn backup(path: &Path, replace: bool) -> Result<Backup, String> {
    let cannot_write = |e| format!("cannot write {}: {e}", path.display());
    if !replace && fs::exists(path).map_err(cannot_write)? {
        return Err(format!("{} already exists", path.display()));
    }
    let keyboard = open()?;
    let (info, raw_info) = keyboard.device_info().map_err(|e| e.to_string())?;
    let read = || keyboard.backup(info.macro_space).map_err(|e| e.to_string());
    let backup = read()?;
    if read()? != backup {
        return Err("two reads gave different results; nothing was saved".into());
    }
    if replace {
        // The old backup stays whole until the new one is.
        let part = path.with_added_extension("part");
        let _ = fs::remove_file(&part); // Left by an earlier try that was cut short.
        backup.save(&info, &raw_info, &part).map_err(cannot_write)?;
        fs::rename(&part, path).map_err(cannot_write)?;
    } else {
        backup.save(&info, &raw_info, path).map_err(cannot_write)?;
    }
    Ok(backup)
}

/// Writes whatever differs from a backup, and returns those regions.
pub fn restore(path: &Path, dry_run: bool) -> Result<Vec<Write>, String> {
    let shown = path.display();
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {shown}: {e}"))?;
    let (firmware, saved) = Backup::from_text(&text).map_err(|e| format!("{shown}: {e}"))?;
    let keyboard = open()?;
    let (info, _) = keyboard.device_info().map_err(|e| e.to_string())?;
    if info.firmware.to_string() != firmware {
        return Err(format!(
            "the backup is from firmware {firmware}, but the keyboard has {}",
            info.firmware
        ));
    }
    if saved.macro_space_needed()? > info.macro_space.into() {
        return Err("the backup's macros do not fit in the keyboard".into());
    }
    let differences = || {
        keyboard
            .differences(&saved, info.macro_space)
            .map_err(|e| e.to_string())
    };
    let regions = differences()?;
    if dry_run {
        return Ok(regions);
    }
    for &region in &regions {
        keyboard
            .restore(region, &saved)
            .map_err(|e| format!("{e}\nThe restore is incomplete. Run it again to finish."))?;
    }
    let left = if regions.is_empty() {
        Vec::new()
    } else {
        differences()?
    };
    if !left.is_empty() {
        return Err(format!("written, but these still differ: {left:?}"));
    }
    // The macros are whole again, so an unfinished change no longer matters.
    let rescue = rescue_file()?;
    match fs::remove_file(&rescue) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            Err(format!("cannot remove {}: {e}", rescue.display()))
        }
        _ => Ok(regions),
    }
}

/// Sets the keyboard's clock to this computer's local time.
pub fn set_clock() -> Result<(), String> {
    // The standard library has no time zones.
    let output = Command::new("date")
        .arg("+%y %m %d %H %M %S %w")
        .output()
        .map_err(|e| format!("cannot run date: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let parts: Vec<u8> = text.split_whitespace().flat_map(str::parse).collect();
    let time: [u8; 7] = parts
        .try_into()
        .map_err(|_| format!("unexpected answer from date: {text:?}"))?;
    open()?.set_clock(time).map_err(|e| e.to_string())
}

/// Replaces the screen's picture with `data` from `screen::load`.
/// Calls `progress` with the packets sent and the total.
pub fn send_picture(data: &[u8], progress: impl FnMut(u16, u16)) -> Result<(), String> {
    let found = interfaces()?;
    let interface = found
        .iter()
        .find(|interface| interface.is_screen())
        .ok_or("the screen can only be changed through the USB cable")?;
    // Stays open, so that no other program changes anything while the picture is sent.
    let _control = open_interface(hidraw::control(&found)?)?;
    let device = open_interface(interface)?;
    keyboard::send_picture(&device, data, progress)
        .map_err(|e| format!("{e}\nThe picture is incomplete. Send it again."))
}

/// Reads the colors that the keys have right now, without getting in the way of changes.
pub struct Preview {
    keyboard: Keyboard<File>,
    link: Link,
}

impl Preview {
    pub fn open() -> Result<Self, String> {
        let found = interfaces()?;
        let control = hidraw::control(&found)?;
        let device = hidraw::open_shared(control)
            .map_err(|e| format!("cannot open {}: {e}", control.node.display()))?;
        Ok(Self {
            keyboard: Keyboard(device),
            link: control.link,
        })
    }

    /// The color of each light by position, or `None` while something else uses the keyboard.
    pub fn lights(&self) -> Result<Option<Vec<[u8; 3]>>, String> {
        let device = &self.keyboard.0;
        match device.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(e.to_string()),
        }
        hidraw::discard_waiting(device);
        let lights = self.keyboard.lights(self.link);
        device.unlock().map_err(|e| e.to_string())?;
        lights.map(Some).map_err(|e| e.to_string())
    }
}

/// Shows the computer's sound on the keys until `stop` is set. Calls `shown` with the color
/// of each light by position.
pub fn play_music(
    color: Option<[u8; 3]>,
    stop: &AtomicBool,
    shown: impl FnMut(Vec<[u8; 3]>),
) -> Result<(), String> {
    let found = interfaces()?;
    let control = hidraw::control(&found)?;
    // The receiver needs a different command, which is not supported yet.
    if control.link != Link::Cable {
        return Err("music lighting only works through the USB cable".into());
    }
    let keyboard = open_interface(control).map(Keyboard)?;
    let mut recorder = Command::new("parec")
        .args(["--device=@DEFAULT_MONITOR@", "--format=float32le"])
        .args(["--channels=1", "--latency-msec=20"])
        .arg(format!("--rate={}", music::SAMPLE_RATE))
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run parec (package pulseaudio-utils): {e}"))?;
    let sound = recorder.stdout.take().expect("stdout is piped");
    let result = show_sound(&keyboard, sound, color, stop, shown);
    // Fails only if it has already stopped.
    let _ = recorder.kill();
    let _ = recorder.wait();
    result
}

fn show_sound(
    keyboard: &Keyboard<File>,
    mut sound: ChildStdout,
    color: Option<[u8; 3]>,
    stop: &AtomicBool,
    mut shown: impl FnMut(Vec<[u8; 3]>),
) -> Result<(), String> {
    let mut visualizer = music::Visualizer::new(color);
    let mut bytes = vec![0; music::HOP * 4];
    let mut filled = 0;
    let wait = Timespec {
        tv_sec: 0,
        tv_nsec: 200_000_000,
    };
    while !stop.load(Ordering::Relaxed) {
        // No sound arrives while nothing plays, and `stop` must still work then.
        let mut fds = [PollFd::new(&sound, PollFlags::IN)];
        match poll(&mut fds, Some(&wait)) {
            Ok(0) | Err(rustix::io::Errno::INTR) => continue,
            Ok(_) => {}
            Err(e) => return Err(format!("cannot wait for sound: {e}")),
        }
        match sound.read(&mut bytes[filled..]) {
            Ok(0) => return Err("the sound recording stopped".into()),
            Ok(count) => filled += count,
            Err(e) => return Err(format!("the sound recording stopped: {e}")),
        }
        if filled < bytes.len() {
            continue;
        }
        filled = 0;
        let (samples, _) = bytes.as_chunks::<4>();
        let samples: Vec<f32> = samples.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let lights = visualizer.update(&samples);
        keyboard.show_lights(&lights).map_err(|e| e.to_string())?;
        let mut colors = vec![[0; 3]; keyboard::LIGHTS];
        for &[position, ref rgb @ ..] in lights.as_chunks::<4>().0 {
            colors[usize::from(position)] = *rgb;
        }
        shown(colors);
    }
    Ok(())
}
