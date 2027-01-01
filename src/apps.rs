//! Lets macros open apps. A keyboard can only press keys, so the macro presses a combination
//! that no keyboard has, and a custom shortcut of the Cinnamon desktop opens the app.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SHORTCUTS: &str = "org.cinnamon.desktop.keybindings";
const SHORTCUT: &str = "org.cinnamon.desktop.keybindings.custom-keybinding";
const SHORTCUT_PATH: &str = "/org/cinnamon/desktop/keybindings/custom-keybindings";

/// Keys that Linux knows under another name. F13 often opens the system settings, and the keys
/// after F18 control the microphone and touchpad.
const KEYS: [(&str, &str); 5] = [
    ("f14", "XF86Launch5"),
    ("f15", "XF86Launch6"),
    ("f16", "XF86Launch7"),
    ("f17", "XF86Launch8"),
    ("f18", "XF86Launch9"),
];
/// Leaves out Alt and Ctrl with Shift, which can switch the keyboard layout.
const HELD: [(&str, &str); 5] = [
    ("", ""),
    ("left-ctrl+", "<Primary>"),
    ("left-shift+", "<Shift>"),
    ("left-alt+", "<Alt>"),
    ("left-ctrl+left-alt+", "<Primary><Alt>"),
];

/// A combination that can open an app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signal(usize);

impl Signal {
    pub const COUNT: usize = KEYS.len() * HELD.len();

    fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).map(Self)
    }

    /// The step that `macros::parse` accepts.
    pub fn step(self) -> String {
        let (held, key) = (HELD[self.0 / KEYS.len()], KEYS[self.0 % KEYS.len()]);
        format!("{}{}", held.0, key.0)
    }

    /// The name that Cinnamon uses.
    fn accelerator(self) -> String {
        let (held, key) = (HELD[self.0 / KEYS.len()], KEYS[self.0 % KEYS.len()]);
        format!("{}{}", held.1, key.1)
    }
}

/// A combination and the app that it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub signal: Signal,
    /// The file name of the app in the menu.
    pub app: String,
}

/// What macros can open.
#[derive(Debug, Default)]
pub struct Apps {
    /// Whether this desktop can do it.
    pub supported: bool,
    /// File names and names, sorted by name.
    pub installed: Vec<(String, String)>,
    links: Vec<Link>,
    /// Combinations that the user gave to something else.
    taken: Vec<Signal>,
}

impl Apps {
    pub fn load() -> Self {
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        if !desktop.split(':').any(|name| name == "X-Cinnamon") {
            return Self::default();
        }
        let Ok(shortcuts) = shortcuts() else {
            return Self::default();
        };
        Self::new(installed(&folders()), &shortcuts)
    }

    fn new(installed: Vec<(String, String)>, shortcuts: &[Shortcut]) -> Self {
        let mut apps = Self {
            supported: true,
            installed,
            ..Self::default()
        };
        for signal in Signal::all() {
            let Some(shortcut) = shortcuts.iter().find(|shortcut| shortcut.has(signal)) else {
                continue;
            };
            match launched(&shortcut.command) {
                Some(app) => apps.links.push(Link { signal, app }),
                None => apps.taken.push(signal),
            }
        }
        apps
    }

    /// For tests: a desktop with these apps and no shortcuts.
    pub fn with_installed(installed: Vec<(String, String)>) -> Self {
        Self::new(installed, &[])
    }

    pub fn name<'a>(&'a self, app: &'a str) -> &'a str {
        let found = self.installed.iter().find(|(id, _)| id == app);
        found.map_or(app, |(_, name)| name)
    }

    /// The app that a macro step opens.
    pub fn opened_by(&self, step: &str) -> Option<&Link> {
        self.links.iter().find(|link| link.signal.step() == step)
    }

    /// Chooses the combination for an app, or `None` if all are in use.
    pub fn signal(&mut self, app: &str) -> Option<Signal> {
        if let Some(link) = self.links.iter().find(|link| link.app == app) {
            return Some(link.signal);
        }
        let signal = Signal::all().find(|signal| {
            !self.taken.contains(signal) && self.links.iter().all(|link| link.signal != *signal)
        })?;
        let app = app.to_owned();
        self.links.push(Link { signal, app });
        Some(signal)
    }
}

/// Makes the desktop open the app of each link.
pub fn connect(links: &[Link]) -> Result<(), String> {
    for link in links {
        let shortcuts = shortcuts()?;
        let command = command(&link.app);
        if let Some(present) = shortcuts.iter().find(|shortcut| shortcut.has(link.signal)) {
            if present.command == command {
                continue;
            }
            return Err(
                "another shortcut took the place of this app; open this window again".into(),
            );
        }
        let list = setting(&["get", SHORTCUTS, "custom-list"])?;
        let mut entries = strings(&list);
        // Cinnamon only accepts names of this form.
        let last = entries
            .iter()
            .filter_map(|entry| entry.strip_prefix("custom")?.parse::<u32>().ok())
            .max();
        let entry = format!("custom{}", last.map_or(0, |last| last + 1));
        let place = format!("{SHORTCUT}:{SHORTCUT_PATH}/{entry}/");
        let name = format!("AK820 macro: {}", link.app.trim_end_matches(".desktop"));
        let binding = format!("[{}]", quote(&link.signal.accelerator()));
        setting(&["set", &place, "name", &quote(&name)])?;
        setting(&["set", &place, "command", &quote(&command)])?;
        setting(&["set", &place, "binding", &binding])?;
        // Comes last, because Cinnamon reads the shortcuts when the list changes.
        entries.push(entry);
        let entries: Vec<_> = entries.iter().map(|entry| quote(entry)).collect();
        let list = format!("[{}]", entries.join(", "));
        setting(&["set", SHORTCUTS, "custom-list", &list])?;
    }
    Ok(())
}

struct Shortcut {
    command: String,
    bindings: Vec<String>,
}

impl Shortcut {
    fn has(&self, signal: Signal) -> bool {
        self.bindings.contains(&signal.accelerator())
    }
}

fn shortcuts() -> Result<Vec<Shortcut>, String> {
    strings(&setting(&["get", SHORTCUTS, "custom-list"])?)
        .iter()
        .filter(|entry| *entry != "__dummy__")
        .map(|entry| {
            let place = format!("{SHORTCUT}:{SHORTCUT_PATH}/{entry}/");
            let command = strings(&setting(&["get", &place, "command"])?);
            Ok(Shortcut {
                command: command.concat(),
                bindings: strings(&setting(&["get", &place, "binding"])?),
            })
        })
        .collect()
}

fn setting(arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("gsettings")
        .args(arguments)
        .output()
        .map_err(|e| format!("cannot run gsettings: {e}"))?;
    if !output.status.success() {
        let problem = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cannot use shortcuts: {}", problem.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The strings in a value that gsettings printed.
fn strings(value: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = value.chars();
    while let Some(quote) = chars.find(|c| matches!(c, '\'' | '"')) {
        let mut text = String::new();
        while let Some(c) = chars.next().filter(|c| *c != quote) {
            text.extend(if c == '\\' { chars.next() } else { Some(c) });
        }
        found.push(text);
    }
    found
}

/// Writes a string the way gsettings reads it.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

fn command(app: &str) -> String {
    format!("gtk-launch '{}'", app.replace('\'', "'\\''"))
}

/// The app that a command made by `command` opens.
fn launched(command: &str) -> Option<String> {
    let app = command.strip_prefix("gtk-launch '")?.strip_suffix('\'')?;
    Some(app.replace("'\\''", "'"))
}

/// Where apps are, the most important folder first.
fn folders() -> Vec<PathBuf> {
    let own = match std::env::var_os("XDG_DATA_HOME").filter(|path| !path.is_empty()) {
        Some(path) => Some(path.into()),
        None => std::env::home_dir().map(|home| home.join(".local/share")),
    };
    let shared = std::env::var_os("XDG_DATA_DIRS").filter(|paths| !paths.is_empty());
    let shared = shared.unwrap_or("/usr/local/share:/usr/share".into());
    own.into_iter()
        .chain(std::env::split_paths(&shared))
        .map(|folder| folder.join("applications"))
        .collect()
}

fn installed(folders: &[PathBuf]) -> Vec<(String, String)> {
    let mut found = BTreeMap::new();
    for folder in folders {
        collect(folder, "", &mut found);
    }
    let mut apps: Vec<_> = found
        .into_iter()
        .filter_map(|(id, name)| Some((id, name?)))
        .collect();
    apps.sort_by_cached_key(|(_, name)| name.to_lowercase());
    apps
}

/// Also notes hidden apps, because they hide the same app in later folders.
fn collect(folder: &Path, prefix: &str, found: &mut BTreeMap<String, Option<String>>) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = file.path();
        let Ok(name) = file.file_name().into_string() else {
            continue;
        };
        let id = format!("{prefix}{name}");
        // Does not follow links to folders, which could go in circles.
        if file.file_type().is_ok_and(|kind| kind.is_dir()) {
            collect(&path, &format!("{id}-"), found);
        } else if path.extension() == Some(OsStr::new("desktop"))
            && !found.contains_key(&id)
            && let Ok(text) = fs::read_to_string(&path)
        {
            found.insert(id, menu_name(&text));
        }
    }
}

/// The name of an app, if the menu shows it.
fn menu_name(text: &str) -> Option<String> {
    let entry: BTreeMap<_, _> = text
        .lines()
        .skip_while(|line| line.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    let is = |key, wanted| entry.get(key) == Some(&wanted);
    let here = |key| {
        let desktops = entry.get(key)?;
        Some(desktops.split(';').any(|name| name == "X-Cinnamon"))
    };
    let shown = is("Type", "Application")
        && !is("NoDisplay", "true")
        && !is("Hidden", "true")
        && here("OnlyShowIn") != Some(false)
        && here("NotShowIn") != Some(true);
    entry
        .get("Name")
        .filter(|name| shown && !name.is_empty())
        .map(|name| (*name).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macros;

    #[test]
    fn the_keyboard_can_send_every_signal() {
        for signal in Signal::all() {
            let step = signal.step();
            assert!(macros::parse(&[&step]).is_ok(), "{step}");
        }
    }

    #[test]
    fn odd_names_survive_the_settings() {
        for app in ["firefox.desktop", "Assassin's \"Creed\" \\ 2.desktop"] {
            let command = command(app);
            let read = strings(&quote(&command)).concat();
            assert_eq!(launched(&read).as_deref(), Some(app));
        }
        // gsettings prints this form when there are single quotes inside.
        assert_eq!(strings("\"gtk-launch 'a'\"\n"), ["gtk-launch 'a'"]);
        assert_eq!(
            strings("['custom1', '__dummy__']"),
            ["custom1", "__dummy__"]
        );
        assert!(strings("@as []").is_empty());
    }

    #[test]
    fn each_app_gets_its_own_free_signal() {
        let shortcut = |command: &str, binding: &str| Shortcut {
            command: command.into(),
            bindings: vec![binding.into()],
        };
        let shortcuts = [
            shortcut("my-script", "XF86Launch5"),
            shortcut("gtk-launch 'a.desktop'", "XF86Launch6"),
        ];
        let mut apps = Apps::new(Vec::new(), &shortcuts);
        assert_eq!(apps.signal("a.desktop"), Some(Signal(1)));
        assert_eq!(apps.signal("b.desktop"), Some(Signal(2)));
        assert_eq!(apps.signal("b.desktop"), Some(Signal(2)));
        assert_eq!(apps.opened_by("f15").unwrap().app, "a.desktop");
        assert_eq!(apps.opened_by("f14"), None);
        for number in 3..Signal::COUNT {
            assert!(apps.signal(&number.to_string()).is_some());
        }
        assert_eq!(apps.signal("one too many"), None);
    }

    #[test]
    fn lists_only_what_the_menu_shows() {
        let app = |more: &str| menu_name(&format!("[Desktop Entry]\nType=Application\n{more}"));
        let text = "Name=Files\nName[el]=Αρχεία\n[Desktop Action new]\nName=New window";
        assert_eq!(app(text).as_deref(), Some("Files"));
        assert_eq!(app("Name=A\nOnlyShowIn=X-Cinnamon;"), Some("A".into()));
        for hidden in [
            "NoDisplay=true",
            "Hidden=true",
            "OnlyShowIn=KDE;",
            "NotShowIn=X-Cinnamon;",
        ] {
            assert_eq!(app(&format!("Name=A\n{hidden}")), None, "{hidden}");
        }
    }
}
