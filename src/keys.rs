//! Key positions, key actions and their stored form. See PROTOCOL.md.

use std::fmt;

use crate::macros;

pub type Entry = [u8; 4];

const MOUSE: u8 = 1;
const MOUSE_BUTTON: u8 = 1;
const KEYBOARD: u8 = 2;
const MACRO: u8 = 6;
const COMBINATION: u8 = 7;
const TAP_HOLD: u8 = 9;
const TOGGLE: u8 = 10;
const PAIR: u8 = 11;
const FUNCTION: u8 = 13;

const LEFT_CTRL: u8 = 224;
pub const LEFT_SHIFT: u8 = 225;
const RIGHT_WIN: u8 = 231;

/// The Fn key's position. It cannot be remapped.
const FN_POSITION: u8 = 85;

/// Key names and their HID usages.
const NAMES: &[(&str, u8)] = &[
    ("a", 4),
    ("b", 5),
    ("c", 6),
    ("d", 7),
    ("e", 8),
    ("f", 9),
    ("g", 10),
    ("h", 11),
    ("i", 12),
    ("j", 13),
    ("k", 14),
    ("l", 15),
    ("m", 16),
    ("n", 17),
    ("o", 18),
    ("p", 19),
    ("q", 20),
    ("r", 21),
    ("s", 22),
    ("t", 23),
    ("u", 24),
    ("v", 25),
    ("w", 26),
    ("x", 27),
    ("y", 28),
    ("z", 29),
    ("1", 30),
    ("2", 31),
    ("3", 32),
    ("4", 33),
    ("5", 34),
    ("6", 35),
    ("7", 36),
    ("8", 37),
    ("9", 38),
    ("0", 39),
    ("enter", 40),
    ("esc", 41),
    ("backspace", 42),
    ("tab", 43),
    ("space", 44),
    ("minus", 45),
    ("equal", 46),
    ("left-bracket", 47),
    ("right-bracket", 48),
    ("backslash", 49),
    ("semicolon", 51),
    ("quote", 52),
    ("grave", 53),
    ("comma", 54),
    ("period", 55),
    ("slash", 56),
    ("caps-lock", 57),
    ("f1", 58),
    ("f2", 59),
    ("f3", 60),
    ("f4", 61),
    ("f5", 62),
    ("f6", 63),
    ("f7", 64),
    ("f8", 65),
    ("f9", 66),
    ("f10", 67),
    ("f11", 68),
    ("f12", 69),
    ("print-screen", 70),
    ("scroll-lock", 71),
    ("pause", 72),
    ("insert", 73),
    ("home", 74),
    ("page-up", 75),
    ("delete", 76),
    ("end", 77),
    ("page-down", 78),
    ("right", 79),
    ("left", 80),
    ("down", 81),
    ("up", 82),
    ("num-lock", 83),
    ("num-slash", 84),
    ("num-star", 85),
    ("num-minus", 86),
    ("num-plus", 87),
    ("num-enter", 88),
    ("num-1", 89),
    ("num-2", 90),
    ("num-3", 91),
    ("num-4", 92),
    ("num-5", 93),
    ("num-6", 94),
    ("num-7", 95),
    ("num-8", 96),
    ("num-9", 97),
    ("num-0", 98),
    ("num-period", 99),
    ("menu", 101),
    ("f13", 104),
    ("f14", 105),
    ("f15", 106),
    ("f16", 107),
    ("f17", 108),
    ("f18", 109),
    ("f19", 110),
    ("f20", 111),
    ("f21", 112),
    ("f22", 113),
    ("f23", 114),
    ("f24", 115),
    ("left-ctrl", 224),
    ("left-shift", 225),
    ("left-alt", 226),
    ("left-win", 227),
    ("right-ctrl", 228),
    ("right-shift", 229),
    ("right-alt", 230),
    ("right-win", 231),
];

const ALIASES: &[(&str, &str)] = &[
    ("-", "minus"),
    ("=", "equal"),
    ("[", "left-bracket"),
    ("]", "right-bracket"),
    ("\\", "backslash"),
    (";", "semicolon"),
    ("'", "quote"),
    ("`", "grave"),
    (",", "comma"),
    (".", "period"),
    ("/", "slash"),
    ("escape", "esc"),
    ("return", "enter"),
    ("del", "delete"),
    ("ctrl", "left-ctrl"),
    ("shift", "left-shift"),
    ("alt", "left-alt"),
    ("win", "left-win"),
];

/// Table position and default HID usage of every key except Fn, in reading order.
const POSITIONS: &[(u8, u8)] = &[
    (0, 41),
    (1, 58),
    (2, 59),
    (3, 60),
    (4, 61),
    (5, 62),
    (6, 63),
    (7, 64),
    (8, 65),
    (9, 66),
    (10, 67),
    (11, 68),
    (12, 69),
    (106, 76),
    (16, 53),
    (17, 30),
    (18, 31),
    (19, 32),
    (20, 33),
    (21, 34),
    (22, 35),
    (23, 36),
    (24, 37),
    (25, 38),
    (26, 39),
    (27, 45),
    (28, 46),
    (92, 42),
    (104, 74),
    (32, 43),
    (33, 20),
    (34, 26),
    (35, 8),
    (36, 21),
    (37, 23),
    (38, 28),
    (39, 24),
    (40, 12),
    (41, 18),
    (42, 19),
    (43, 47),
    (44, 48),
    (60, 49),
    (105, 75),
    (48, 57),
    (49, 4),
    (50, 22),
    (51, 7),
    (52, 9),
    (53, 10),
    (54, 11),
    (55, 13),
    (56, 14),
    (57, 15),
    (58, 51),
    (59, 52),
    (76, 40),
    (108, 78),
    (64, 225),
    (65, 29),
    (66, 27),
    (67, 6),
    (68, 25),
    (69, 5),
    (70, 17),
    (71, 16),
    (72, 54),
    (73, 55),
    (74, 56),
    (75, 229),
    (90, 82),
    (80, 224),
    (81, 227),
    (82, 226),
    (83, 44),
    (84, 230),
    (87, 228),
    (88, 80),
    (89, 81),
    (91, 79),
];

/// Mouse and media actions.
const OTHER: &[(&str, Entry)] = &[
    // A mouse press with no button. The keyboard treats `02 00 00 00` as the default key.
    ("none", [1, 1, 0, 0]),
    ("mouse-left", [1, 1, 1, 0]),
    ("mouse-right", [1, 1, 2, 0]),
    ("mouse-middle", [1, 1, 4, 0]),
    ("mouse-back", [1, 1, 8, 0]),
    ("mouse-forward", [1, 1, 16, 0]),
    ("scroll-up", [1, 3, 1, 0]),
    ("scroll-down", [1, 3, 255, 0]),
    ("play-pause", media(205)),
    ("stop", media(183)),
    ("previous-track", media(182)),
    ("next-track", media(181)),
    ("volume-up", media(233)),
    ("volume-down", media(234)),
    ("mute", media(226)),
    ("media-player", media(387)),
    ("mail", media(394)),
    ("calculator", media(402)),
    ("my-computer", media(404)),
    ("browser-search", media(545)),
    ("browser-home", media(547)),
    ("browser-back", media(548)),
    ("browser-forward", media(549)),
    ("browser-refresh", media(551)),
    ("browser-favorites", media(554)),
];

const fn media(usage: u16) -> Entry {
    let [low, high] = usage.to_le_bytes();
    [3, low, high, 0]
}

/// The one built-in function that is not offered, because it erases everything.
const FACTORY_RESET: &str = "factory-reset";

/// Built-in functions found on the keyboard's Fn layer.
const FUNCTIONS: &[(u32, &str)] = &[
    (1, FACTORY_RESET),
    (2, "bluetooth-1"),
    (3, "bluetooth-2"),
    (4, "bluetooth-3"),
    (5, "reconnect-wireless"),
    (11, "next-light-effect"),
    (12, "next-light-color"),
    (13, "light-brightness-up"),
    (14, "light-brightness-down"),
    (15, "light-speed-up"),
    (16, "light-speed-down"),
    (17, "lights-off"),
    (22, "lock-win-key"),
    (32, "light-direction"),
    (39, "screen-off"),
    (71, "custom-lights-1"),
    (72, "custom-lights-2"),
    (84, "screen-in-chinese"),
    (85, "screen-in-english"),
    (97, "screen-animation"),
    (98, "custom-lights-3"),
    (99, "record-custom-lights"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Base,
    Fn,
}

/// What a pair of keys sends while both are held, named as users type it.
const PAIR_MODES: [(&str, u8); 4] = [("last", 3), ("first", 1), ("second", 2), ("neither", 4)];

/// A remappable key on one layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    pub layer: Layer,
    pub position: u8,
    pub usage: u8,
}

impl Key {
    /// Parses a key name, with `fn+` in front for the Fn layer.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.to_ascii_lowercase();
        let (layer, name) = match text.strip_prefix("fn+") {
            Some(name) => (Layer::Fn, name),
            None => (Layer::Base, text.as_str()),
        };
        if name == "fn" {
            return Err("the Fn key cannot be remapped".into());
        }
        let usage = usage(name).ok_or(format!("unknown key {name}; see `ak820 keys`"))?;
        let &(position, _) = POSITIONS
            .iter()
            .find(|(_, u)| *u == usage)
            .ok_or(format!("this keyboard has no {name} key"))?;
        // As in the official driver.
        if layer == Layer::Fn && (1..=12).contains(&position) {
            return Err("Fn with F1 to F12 cannot be remapped".into());
        }
        Ok(Self {
            layer,
            position,
            usage,
        })
    }

    /// Where this key's entry is in its layer's table.
    pub fn range(&self) -> std::ops::Range<usize> {
        let start = usize::from(self.position) * 4;
        start..start + 4
    }

    /// The factory entry on the base layer.
    pub fn base_default(&self) -> Entry {
        [KEYBOARD, 0, self.usage, 0]
    }
}

/// The name that `Key::parse` accepts.
impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = match self.layer {
            Layer::Base => "",
            Layer::Fn => "fn+",
        };
        write!(f, "{prefix}{}", name(self.usage).unwrap_or("?"))
    }
}

/// Name and table range of every key except Fn, in reading order.
pub fn all() -> impl Iterator<Item = (&'static str, std::ops::Range<usize>)> {
    POSITIONS.iter().map(|&(position, usage)| {
        let start = usize::from(position) * 4;
        (name(usage).unwrap_or("?"), start..start + 4)
    })
}

/// Every key of `layer` except Fn, in reading order.
pub fn on_layer(layer: Layer) -> impl Iterator<Item = Key> {
    POSITIONS.iter().map(move |&(position, usage)| Key {
        layer,
        position,
        usage,
    })
}

/// Name and position of every key that has a light, which includes Fn.
pub fn lights() -> impl Iterator<Item = (&'static str, usize)> {
    all()
        .map(|(name, range)| (name, range.start / 4))
        .chain([("fn", FN_POSITION.into())])
}

/// Positions of the named keys' lights. `all` selects every key.
pub fn parse_lights(names: &[&str]) -> Result<Vec<usize>, String> {
    if names == ["all"] {
        return Ok(lights().map(|(_, position)| position).collect());
    }
    names
        .iter()
        .map(|name| match name.to_ascii_lowercase().as_str() {
            "fn" => Ok(FN_POSITION.into()),
            name if name.starts_with("fn+") => {
                Err(format!("{name} has no light of its own; use the key alone"))
            }
            name => Key::parse(name).map(|key| key.position.into()),
        })
        .collect()
}

/// Names of every assignable action, except combinations.
pub fn actions() -> impl Iterator<Item = &'static str> {
    let keys = NAMES.iter().map(|(name, _)| *name);
    OTHER.iter().map(|(name, _)| *name).chain(keys)
}

/// Names of the keyboard's own functions that a key can be given.
pub fn functions() -> impl Iterator<Item = &'static str> {
    let names = FUNCTIONS.iter().map(|(_, name)| *name);
    names.filter(|name| *name != FACTORY_RESET)
}

/// The bit for a mouse button such as `mouse-left`.
pub fn mouse_button(name: &str) -> Option<u8> {
    OTHER.iter().find_map(|(n, entry)| match *entry {
        [MOUSE, MOUSE_BUTTON, bit, 0] if *n == name && bit != 0 => Some(bit),
        _ => None,
    })
}

pub fn mouse_button_name(bit: u8) -> Option<&'static str> {
    OTHER
        .iter()
        .find_map(|(name, entry)| (*entry == [MOUSE, MOUSE_BUTTON, bit, 0]).then_some(*name))
}

/// The macro slot that an entry runs.
pub fn macro_slot(entry: Entry) -> Option<u8> {
    match entry {
        [MACRO, slot, ..] => Some(slot),
        _ => None,
    }
}

/// The entry that both keys of a pair hold.
pub fn pair(first: Key, second: Key, mode: &str) -> Result<Entry, String> {
    if first.layer == Layer::Fn || second.layer == Layer::Fn {
        return Err("keys cannot be paired with Fn".into());
    }
    if first == second {
        return Err("a pair needs two different keys".into());
    }
    PAIR_MODES
        .iter()
        .find_map(|&(name, id)| (name == mode).then_some([PAIR, id, first.usage, second.usage]))
        .ok_or(format!(
            "the last word must be last, first, second or neither, not {mode:?}"
        ))
}

/// The usages of the two keys in a pair.
pub fn paired(entry: Entry) -> Option<[u8; 2]> {
    match entry {
        [PAIR, _, first, second] => Some([first, second]),
        _ => None,
    }
}

/// Whether the official driver offers this entry only without Fn.
pub fn is_base_only(entry: Entry) -> bool {
    matches!(entry[0], TAP_HOLD | TOGGLE | PAIR)
}

/// Parses what follows `tap:`, such as `esc,hold:ctrl` or `esc,hold:ctrl:300`.
fn parse_tap_hold(text: &str) -> Result<Entry, String> {
    let (tap, hold) = text
        .split_once(",hold:")
        .ok_or("use tap:<key>,hold:<key>, for example tap:esc,hold:ctrl")?;
    let (hold, ms) = hold.split_once(':').unwrap_or((hold, "400"));
    let time = ms
        .parse::<u16>()
        .ok()
        .filter(|ms| (10..=1000).contains(ms) && ms % 10 == 0)
        .ok_or(format!(
            "the hold time must be 10 to 1000 ms in steps of 10, not {ms:?}"
        ))?;
    Ok([
        TAP_HOLD,
        parse_usage(hold)?,
        parse_usage(tap)?,
        (time / 10) as u8,
    ])
}

fn parse_usage(name: &str) -> Result<u8, String> {
    usage(name).ok_or(format!("unknown key {name:?}; see `ak820 actions`"))
}

/// Parses what follows `macro:`: a number, then optionally `:x<times>` or `:loop`.
fn parse_macro(text: &str) -> Result<Entry, String> {
    let (number, mode) = text.split_once(':').unwrap_or((text, ""));
    let slot = macros::parse_slot(number)? as u8;
    let times = || mode.strip_prefix('x')?.parse().ok().filter(|t| *t > 0);
    match mode {
        "" => Ok([MACRO, slot, 0, 0]),
        "loop" => Ok([MACRO, slot, 2, 0]),
        _ => times().map(|times| [MACRO, slot, 1, times]).ok_or(format!(
            "unknown macro mode {mode:?}; use x1 to x255, or loop"
        )),
    }
}

pub fn usage(name: &str) -> Option<u8> {
    let name = ALIASES
        .iter()
        .find_map(|(alias, full)| (*alias == name).then_some(*full))
        .unwrap_or(name);
    NAMES
        .iter()
        .find_map(|&(n, usage)| (n == name).then_some(usage))
}

pub fn name(usage: u8) -> Option<&'static str> {
    NAMES
        .iter()
        .find_map(|&(name, u)| (u == usage).then_some(name))
}

fn is_modifier(usage: u8) -> bool {
    (LEFT_CTRL..=RIGHT_WIN).contains(&usage)
}

/// Parses an action: a key, a mouse or media action, or modifiers and a key joined by `+`.
pub fn parse_action(text: &str) -> Result<Entry, String> {
    let text = text.to_ascii_lowercase();
    if let Some((_, entry)) = OTHER.iter().find(|(name, _)| *name == text) {
        return Ok(*entry);
    }
    if functions().any(|name| name == text)
        && let Some((id, _)) = FUNCTIONS.iter().find(|(_, name)| *name == text)
    {
        let [_, a, b, c] = id.to_be_bytes();
        return Ok([FUNCTION, a, b, c]);
    }
    if let Some(text) = text.strip_prefix("macro:") {
        return parse_macro(text);
    }
    if let Some(text) = text.strip_prefix("tap:") {
        return parse_tap_hold(text);
    }
    if let Some(key) = text.strip_prefix("toggle:") {
        return Ok([TOGGLE, parse_usage(key)?, 0, 0]);
    }
    let parts = text
        .split('+')
        .map(|part| usage(part).ok_or(format!("unknown action {part:?}; see `ak820 actions`")))
        .collect::<Result<Vec<_>, _>>()?;
    let (&key, modifiers) = parts.split_last().ok_or("missing action")?;
    if modifiers.is_empty() {
        return Ok([KEYBOARD, 0, key, 0]);
    }
    if is_modifier(key) || !modifiers.iter().all(|&m| is_modifier(m)) {
        return Err("a combination is ctrl, shift, alt or win, then one other key".into());
    }
    match *modifiers {
        // The official driver does not offer right-win in combinations.
        _ if modifiers.contains(&RIGHT_WIN) => Err("use left-win in combinations".into()),
        [one] => Ok([COMBINATION, one, 0, key]),
        [one, two] if one != two => Ok([COMBINATION, one, two, key]),
        [_, _] => Err("the same modifier is given twice".into()),
        _ => Err("a combination can have at most two modifiers".into()),
    }
}

/// Describes a stored entry. Entries we cannot name are shown as bytes.
pub fn describe(entry: Entry) -> String {
    if let Some((name, _)) = OTHER.iter().find(|(_, other)| *other == entry) {
        return (*name).to_owned();
    }
    let known = match entry {
        [0, 0, 0, 0] => Some("default".to_owned()),
        [KEYBOARD, 0, usage, 0] => name(usage).map(str::to_owned),
        [COMBINATION, one, two, key] => [one, two, key]
            .into_iter()
            .filter(|&usage| usage != 0)
            .map(name)
            .collect::<Option<Vec<_>>>()
            .map(|names| names.join("+")),
        [MACRO, slot, 0, 0] => Some(format!("macro:{}", u16::from(slot) + 1)),
        [MACRO, slot, 1, times] => Some(format!("macro:{}:x{times}", u16::from(slot) + 1)),
        [MACRO, slot, 2, 0] => Some(format!("macro:{}:loop", u16::from(slot) + 1)),
        [TAP_HOLD, hold, tap, time] => name(tap)
            .zip(name(hold))
            .map(|(tap, hold)| format!("tap:{tap},hold:{hold}:{}", u16::from(time) * 10)),
        [TOGGLE, key, 0, 0] => name(key).map(|key| format!("toggle:{key}")),
        [PAIR, mode, first, second] => PAIR_MODES
            .iter()
            .find_map(|(text, id)| (*id == mode).then_some(text))
            .zip(name(first).zip(name(second)))
            .map(|(mode, (first, second))| format!("(pair {first} {second} {mode})")),
        [FUNCTION, a, b, c] => {
            let id = u32::from_be_bytes([0, a, b, c]);
            FUNCTIONS
                .iter()
                .find_map(|(function, name)| (*function == id).then(|| (*name).to_owned()))
        }
        _ => None,
    };
    let [a, b, c, d] = entry;
    known.unwrap_or_else(|| format!("unknown {a:02x} {b:02x} {c:02x} {d:02x}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn tables_are_unambiguous() {
        let positions: HashSet<_> = POSITIONS.iter().map(|(p, _)| p).collect();
        let usages: HashSet<_> = POSITIONS.iter().map(|(_, u)| u).collect();
        assert_eq!((positions.len(), usages.len()), (80, 80));
        assert!(!positions.contains(&FN_POSITION));
        let names: HashSet<_> = actions().collect();
        assert_eq!(names.len(), NAMES.len() + OTHER.len());
        assert!(
            ALIASES
                .iter()
                .all(|(a, full)| !names.contains(a) && usage(full).is_some())
        );
    }

    #[test]
    fn every_action_round_trips() {
        for action in actions()
            .chain(functions())
            .chain(["left-ctrl+c", "left-ctrl+left-shift+esc"])
        {
            let entry = parse_action(action).unwrap();
            assert_eq!(describe(entry), action);
        }
    }

    #[test]
    fn encodes_like_the_official_driver() {
        for (action, entry) in [
            ("End", [2, 0, 77, 0]),
            ("ctrl+c", [7, 224, 0, 6]),
            ("ctrl+shift+t", [7, 224, 225, 23]),
            ("volume-up", [3, 0xE9, 0, 0]),
            ("calculator", [3, 0x92, 0x01, 0]),
            ("mouse-forward", [1, 1, 16, 0]),
            ("win+[", [7, 227, 0, 47]),
        ] {
            assert_eq!(parse_action(action), Ok(entry), "{action}");
        }
    }

    #[test]
    fn refuses_invalid_actions() {
        for action in [
            "",
            "+",
            "ctrl+",
            "fn",
            "banana",
            "a+b",
            "ctrl+shift",
            "ctrl+ctrl+a",
            "ctrl+shift+alt+a",
            "right-win+a",
            "ctrl+volume-up",
            "factory-reset",
        ] {
            assert!(parse_action(action).is_err(), "{action}");
        }
    }

    #[test]
    fn finds_keys_on_both_layers() {
        let home = Key::parse("Home").unwrap();
        assert_eq!((home.layer, home.range()), (Layer::Base, 416..420));
        assert_eq!(home.base_default(), [2, 0, 74, 0]);
        assert_eq!(Key::parse("fn+home").unwrap().layer, Layer::Fn);
        assert_eq!(Key::parse("f5").unwrap().position, 5);
        for bad in [
            "fn",
            "fn+fn",
            "fn+f5",
            "insert",
            "num-1",
            "volume-up",
            "",
            "fn+",
        ] {
            assert!(Key::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn macro_actions_round_trip() {
        for (text, entry) in [
            ("macro:1", [6, 0, 0, 0]),
            ("macro:100:x255", [6, 99, 1, 255]),
            ("macro:4:loop", [6, 3, 2, 0]),
        ] {
            assert_eq!(parse_action(text), Ok(entry));
            assert_eq!(describe(entry), text);
        }
        for bad in ["macro:", "macro:0", "macro:101", "macro:1:x0", "macro:1:2"] {
            assert!(parse_action(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn encodes_advanced_keys() {
        for (text, entry) in [
            ("tap:esc,hold:left-ctrl:400", [9, 224, 41, 40]),
            ("tap:a,hold:b:1000", [9, 5, 4, 100]),
            ("toggle:c", [10, 6, 0, 0]),
        ] {
            assert_eq!(parse_action(text), Ok(entry));
            assert_eq!(describe(entry), text);
        }
        assert_eq!(parse_action("tap:esc,hold:ctrl"), Ok([9, 224, 41, 40]));
        for bad in [
            "tap:esc",
            "tap:esc,hold:",
            "tap:a,hold:b:0",
            "tap:a,hold:b:15",
            "tap:a,hold:b:1010",
            "toggle:",
            "toggle:volume-up",
        ] {
            assert!(parse_action(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn encodes_pairs() {
        let key = |name| Key::parse(name).unwrap();
        for (mode, id) in [("last", 3), ("first", 1), ("second", 2), ("neither", 4)] {
            let entry = pair(key("a"), key("d"), mode).unwrap();
            assert_eq!(entry, [11, id, 4, 7]);
            assert_eq!(describe(entry), format!("(pair a d {mode})"));
            assert_eq!(paired(entry), Some([4, 7]));
        }
        assert!(pair(key("a"), key("a"), "last").is_err());
        assert!(pair(key("a"), key("fn+d"), "last").is_err());
        assert!(pair(key("a"), key("d"), "both").is_err());
    }

    #[test]
    fn finds_lights() {
        assert_eq!(
            parse_lights(&["W", "fn", "home"]),
            Ok(vec![34, FN_POSITION.into(), 104])
        );
        let all: HashSet<_> = parse_lights(&["all"]).unwrap().into_iter().collect();
        assert_eq!(all.len(), 81);
        for bad in [&["fn+w"][..], &["w", "all"], &["banana"]] {
            assert!(parse_lights(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn describes_stored_functions_and_unknown_entries() {
        assert_eq!(describe([13, 0, 0, 1]), "factory-reset");
        assert_eq!(describe([6, 3, 9, 0]), "unknown 06 03 09 00");
        assert_eq!(describe([0xFE, 0xFF, 0xD9, 0xFF]), "unknown fe ff d9 ff");
        assert_eq!(describe([2, 1, 4, 0]), "unknown 02 01 04 00");
    }
}
