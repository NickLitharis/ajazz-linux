//! Lighting effects, and which options each one supports. See PROTOCOL.md.

use std::fmt;

const LEN: usize = 16;
const EFFECT: usize = 0;
const COLOR: std::ops::Range<usize> = 1..4;
const RAINBOW: usize = 8;
const BRIGHTNESS: usize = 9;
const SPEED: usize = 10;
const DIRECTION: usize = 11;

/// The keyboard has levels 1 to 6, where 1 is dark. We show them as 0, 2, 4, 6, 8 and 10.
pub const MAX_BRIGHTNESS: u8 = 10;

const OFF: u8 = 0;
const CUSTOM: u8 = 128;
/// What the keyboard stores after being set to `CUSTOM`.
const STORED_CUSTOM: u8 = 20;
const INTERCHANGE: u8 = 10;

pub struct Effect {
    pub name: &'static str,
    id: u8,
    pub color: bool,
    pub speed: bool,
    /// Supported directions. The first is the default when the effect is selected.
    pub directions: &'static [Direction],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Direction {
    Right = 0,
    Left = 1,
    Up = 2,
    Down = 3,
}

const DIRECTIONS: [(&str, Direction); 4] = [
    ("right", Direction::Right),
    ("left", Direction::Left),
    ("up", Direction::Up),
    ("down", Direction::Down),
];

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(DIRECTIONS[*self as usize].0)
    }
}

const fn effect(id: u8, name: &'static str) -> Effect {
    Effect {
        name,
        id,
        color: true,
        speed: true,
        directions: &[],
    }
}

const SIDEWAYS: &[Direction] = &[Direction::Right, Direction::Left];

pub const EFFECTS: [Effect; 20] = [
    Effect {
        speed: false,
        ..effect(1, "static")
    },
    effect(2, "point-on"),
    effect(3, "point-off"),
    effect(4, "starry-sky"),
    effect(5, "snowfall"),
    Effect {
        color: false,
        ..effect(6, "floral")
    },
    effect(7, "breathing"),
    Effect {
        color: false,
        ..effect(8, "spectrum")
    },
    effect(9, "fountain"),
    Effect {
        directions: &[Direction::Down, Direction::Up],
        ..effect(INTERCHANGE, "interchange")
    },
    Effect {
        directions: SIDEWAYS,
        ..effect(11, "waves")
    },
    Effect {
        directions: SIDEWAYS,
        ..effect(12, "peaks")
    },
    effect(13, "fire"),
    effect(14, "two-birds"),
    effect(15, "ripples"),
    Effect {
        directions: SIDEWAYS,
        ..effect(16, "endless-flow")
    },
    effect(17, "mountains"),
    Effect {
        directions: SIDEWAYS,
        ..effect(18, "rain")
    },
    effect(19, "back-and-forth"),
    // Shows the color stored for each key.
    Effect {
        color: false,
        speed: false,
        ..effect(CUSTOM, "custom")
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Rgb([u8; 3]),
    Rainbow,
}

/// A requested change. Anything left as `None` keeps its current value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    /// An effect name, or `off`.
    pub effect: Option<String>,
    pub color: Option<Color>,
    /// An even number up to `MAX_BRIGHTNESS`.
    pub brightness: Option<u8>,
    pub speed: Option<u8>,
    pub direction: Option<Direction>,
}

impl Change {
    /// Parses `[effect] [--color C] [--brightness N] [--speed N] [--direction D]`.
    pub fn parse(args: &[&str]) -> Result<Self, String> {
        let mut change = Self::default();
        let mut args = args.iter();
        while let Some(&arg) = args.next() {
            if !arg.starts_with("--") {
                set(&mut change.effect, "the effect", arg.to_owned())?;
                continue;
            }
            let mut value = || args.next().copied().ok_or(format!("{arg} needs a value"));
            match arg {
                "--color" => set(&mut change.color, arg, parse_color(value()?)?)?,
                "--brightness" => set(&mut change.brightness, arg, parse_brightness(value()?)?)?,
                "--speed" => set(&mut change.speed, arg, parse_level(arg, value()?)?)?,
                "--direction" => set(&mut change.direction, arg, parse_direction(value()?)?)?,
                _ => return Err(format!("unknown option {arg}")),
            }
        }
        Ok(change)
    }
}

fn set<T>(slot: &mut Option<T>, name: &str, value: T) -> Result<(), String> {
    match slot.replace(value) {
        None => Ok(()),
        Some(_) => Err(format!("{name} was given twice")),
    }
}

fn parse_color(text: &str) -> Result<Color, String> {
    if text == "rainbow" {
        return Ok(Color::Rainbow);
    }
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        let value = u32::from_str_radix(digits, 16).map_err(|e| e.to_string())?;
        let [_, red, green, blue] = value.to_be_bytes();
        return Ok(Color::Rgb([red, green, blue]));
    }
    Err(format!("color must be like ff8800, or rainbow, not {text}"))
}

/// Parses the color of one key, where `off` is black.
pub fn parse_key_color(text: &str) -> Result<[u8; 3], String> {
    match text {
        "off" => Ok([0; 3]),
        _ => match parse_color(text)? {
            Color::Rgb(rgb) => Ok(rgb),
            Color::Rainbow => Err("a key cannot be rainbow; give a color like ff8800".into()),
        },
    }
}

fn parse_brightness(text: &str) -> Result<u8, String> {
    match text.parse() {
        Ok(level @ 0..=MAX_BRIGHTNESS) if level % 2 == 0 => Ok(level),
        _ => Err(format!(
            "--brightness must be 0, 2, 4, 6, 8 or 10, not {text}"
        )),
    }
}

fn parse_level(name: &str, text: &str) -> Result<u8, String> {
    match text.parse() {
        Ok(level @ 1..=6) => Ok(level),
        _ => Err(format!("{name} must be 1 to 6, not {text}")),
    }
}

fn parse_direction(text: &str) -> Result<Direction, String> {
    DIRECTIONS
        .iter()
        .find_map(|&(name, direction)| (name == text).then_some(direction))
        .ok_or(format!(
            "direction must be right, left, up or down, not {text}"
        ))
}

/// The keyboard's stored lighting. Fields we do not control are preserved.
///
/// Always holds the three constant bytes the official driver writes. They read as zero until
/// a driver first writes lighting, so values stay comparable whoever wrote them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lighting([u8; LEN]);

impl From<[u8; LEN]> for Lighting {
    fn from(mut bytes: [u8; LEN]) -> Self {
        if bytes[EFFECT] == STORED_CUSTOM {
            bytes[EFFECT] = CUSTOM;
        }
        // The keyboard takes 3 and 2 for down and up, but then stores 0 and 1.
        if bytes[EFFECT] == INTERCHANGE && bytes[DIRECTION] < 2 {
            bytes[DIRECTION] = 3 - bytes[DIRECTION];
        }
        bytes[4] = 0xFF;
        bytes[14] = 0xAA;
        bytes[15] = 0x55;
        Self(bytes)
    }
}

impl Lighting {
    pub fn as_bytes(&self) -> &[u8; LEN] {
        &self.0
    }

    /// Whether both look the same. The keyboard may change fields the effect does not use:
    /// it stores white as the single color when an effect is set to rainbow.
    pub fn looks_like(&self, other: &Self) -> bool {
        // The description contains exactly the fields the effect uses.
        self.to_string() == other.to_string()
    }

    pub fn shows_key_colors(&self) -> bool {
        self.effect().is_some_and(|effect| effect.name == "custom")
    }

    /// The current effect, or `None` if the lights are off.
    pub fn effect(&self) -> Option<&'static Effect> {
        EFFECTS.iter().find(|effect| effect.id == self.0[EFFECT])
    }

    /// The single color, also while rainbow is on.
    pub fn color(&self) -> [u8; 3] {
        [self.0[1], self.0[2], self.0[3]]
    }

    pub fn is_rainbow(&self) -> bool {
        self.0[RAINBOW] != 0
    }

    /// From 0, which is dark, to `MAX_BRIGHTNESS`.
    pub fn brightness(&self) -> u8 {
        self.0[BRIGHTNESS].saturating_sub(1).saturating_mul(2)
    }

    pub fn speed(&self) -> u8 {
        self.0[SPEED]
    }

    pub fn direction(&self) -> Option<Direction> {
        DIRECTIONS
            .iter()
            .find_map(|&(_, d)| (d as u8 == self.0[DIRECTION]).then_some(d))
    }

    /// Applies `change`, refusing options that the resulting effect does not have.
    pub fn with(&self, change: &Change) -> Result<Self, String> {
        let mut new = self.clone();
        let bytes = &mut new.0;
        match change.effect.as_deref() {
            None => {}
            Some("off") => {
                let only_off = Change {
                    effect: change.effect.clone(),
                    ..Change::default()
                };
                if *change != only_off {
                    return Err("off takes no options".into());
                }
                bytes[EFFECT] = OFF;
                return Ok(new);
            }
            Some(name) => {
                let effect = EFFECTS
                    .iter()
                    .find(|effect| effect.name == name)
                    .ok_or(format!("unknown effect {name}; see `ak820 effects`"))?;
                bytes[EFFECT] = effect.id;
                // The official driver also resets the direction when it selects an effect.
                bytes[DIRECTION] = effect.directions.first().map_or(0, |&d| d as u8);
            }
        }

        if let Some(level) = change.brightness {
            bytes[BRIGHTNESS] = level / 2 + 1;
        }
        if change.color.is_none() && change.speed.is_none() && change.direction.is_none() {
            return Ok(new);
        }
        let effect = EFFECTS
            .iter()
            .find(|effect| effect.id == bytes[EFFECT])
            .ok_or("choose an effect to use these options with")?;
        let unsupported = |option: &str| format!("{} has no {option} option", effect.name);
        match change.color {
            None => {}
            Some(_) if !effect.color => return Err(unsupported("color")),
            Some(Color::Rainbow) => bytes[RAINBOW] = 1,
            Some(Color::Rgb(rgb)) => {
                bytes[RAINBOW] = 0;
                bytes[COLOR].copy_from_slice(&rgb);
            }
        }
        if let Some(level) = change.speed {
            if !effect.speed {
                return Err(unsupported("speed"));
            }
            bytes[SPEED] = level;
        }
        if let Some(direction) = change.direction {
            if !effect.directions.contains(&direction) {
                return Err(unsupported(&direction.to_string()));
            }
            bytes[DIRECTION] = direction as u8;
        }
        Ok(new)
    }
}

impl fmt::Display for Lighting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let bytes = &self.0;
        let Some(effect) = self.effect() else {
            return match bytes[EFFECT] {
                OFF => write!(f, "off"),
                id => write!(f, "unknown effect {id}"),
            };
        };
        write!(f, "{}", effect.name)?;
        if effect.color {
            match bytes[RAINBOW] {
                0 => {
                    let [red, green, blue] = [bytes[1], bytes[2], bytes[3]];
                    write!(f, ", color {red:02x}{green:02x}{blue:02x}")?;
                }
                _ => write!(f, ", rainbow")?,
            }
        }
        write!(f, ", brightness {}", self.brightness())?;
        if effect.speed {
            write!(f, ", speed {}", bytes[SPEED])?;
        }
        if !effect.directions.is_empty() {
            match effect
                .directions
                .iter()
                .find(|&&d| d as u8 == bytes[DIRECTION])
            {
                Some(direction) => write!(f, ", direction {direction}")?,
                None => write!(f, ", unknown direction {}", bytes[DIRECTION])?,
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The attached keyboard's original lighting, as read from it.
    fn original() -> Lighting {
        Lighting::from([11, 255, 255, 255, 0, 0, 0, 0, 1, 6, 3, 0, 0, 0, 0, 0])
    }

    fn apply(from: &Lighting, args: &str) -> Result<Lighting, String> {
        from.with(&Change::parse(
            &args.split_whitespace().collect::<Vec<_>>(),
        )?)
    }

    #[test]
    fn describes_the_original_lighting() {
        assert_eq!(
            original().to_string(),
            "waves, rainbow, brightness 10, speed 3, direction right"
        );
    }

    #[test]
    fn sets_every_field() {
        let args = "waves --color ff8001 --brightness 2 --speed 5 --direction left";
        let new = apply(&original(), args).unwrap();
        assert_eq!(
            new.as_bytes(),
            &[
                11, 0xFF, 0x80, 0x01, 0xFF, 0, 0, 0, 0, 2, 5, 1, 0, 0, 0xAA, 0x55
            ]
        );
        assert_eq!(
            new.to_string(),
            "waves, color ff8001, brightness 2, speed 5, direction left"
        );
    }

    #[test]
    fn brightness_goes_from_dark_to_ten() {
        for (shown, stored) in [(0, 1), (2, 2), (4, 3), (6, 4), (8, 5), (10, 6)] {
            let new = apply(&original(), &format!("--brightness {shown}")).unwrap();
            assert_eq!(new.as_bytes()[BRIGHTNESS], stored);
            assert_eq!(new.brightness(), shown);
        }
    }

    #[test]
    fn options_alone_keep_the_effect_and_other_fields() {
        let new = apply(&original(), "--speed 1").unwrap();
        let mut expected = *original().as_bytes();
        expected[SPEED] = 1;
        assert_eq!(new.as_bytes(), &expected);
    }

    #[test]
    fn preserves_fields_it_does_not_control() {
        let before = Lighting::from([1, 2, 3, 4, 5, 6, 7, 8, 0, 1, 1, 0, 9, 10, 0, 0]);
        let after = apply(&before, "ripples --color rainbow").unwrap();
        assert_eq!(after.as_bytes()[5..8], [6, 7, 8]);
        assert_eq!(after.as_bytes()[12..14], [9, 10]);
    }

    #[test]
    fn stored_interchange_directions_are_understood() {
        for direction in ["down", "up"] {
            let sent = apply(&original(), &format!("interchange --direction {direction}")).unwrap();
            let mut stored = *sent.as_bytes();
            stored[DIRECTION] = if direction == "down" { 0 } else { 1 };
            assert_eq!(Lighting::from(stored), sent);
        }
    }

    #[test]
    fn selecting_an_effect_uses_its_default_direction() {
        let left = apply(&original(), "--direction left").unwrap();
        assert_eq!(
            apply(&left, "interchange").unwrap().as_bytes()[DIRECTION],
            3
        );
        assert_eq!(apply(&left, "peaks").unwrap().as_bytes()[DIRECTION], 0);
        assert_eq!(apply(&left, "static").unwrap().as_bytes()[DIRECTION], 0);
        assert_eq!(
            apply(&left, "interchange --direction up")
                .unwrap()
                .as_bytes()[DIRECTION],
            2
        );
    }

    #[test]
    fn off_changes_only_the_effect() {
        let off = apply(&original(), "off").unwrap();
        assert_eq!(off.to_string(), "off");
        assert_eq!(off.as_bytes()[1..], original().as_bytes()[1..]);
        assert!(apply(&off, "--speed 2").is_err());
        assert_eq!(apply(&off, "waves").unwrap(), original());
    }

    #[test]
    fn refuses_options_the_effect_does_not_have() {
        for args in [
            "static --speed 2",
            "spectrum --color ff0000",
            "floral --color rainbow",
            "ripples --direction left",
            "waves --direction up",
            "interchange --direction left",
            "off --brightness 4",
            "custom --color ff0000",
            "custom --speed 2",
        ] {
            assert!(apply(&original(), args).is_err(), "{args}");
        }
    }

    #[test]
    fn custom_keeps_brightness() {
        let custom = apply(&original(), "custom").unwrap();
        assert_eq!(custom.as_bytes()[EFFECT], 128);
        assert_eq!(custom.to_string(), "custom, brightness 10");

        let mut stored = *custom.as_bytes();
        stored[EFFECT] = STORED_CUSTOM;
        let stored = Lighting::from(stored);
        assert!(stored == custom && stored.shows_key_colors());
        // The keyboard is sent the number the driver uses, not the one it reports.
        let dimmed = apply(&stored, "--brightness 4").unwrap();
        assert_eq!(dimmed.as_bytes()[EFFECT], CUSTOM);
        let error = apply(&stored, "--speed 3").unwrap_err();
        assert_eq!(error, "custom has no speed option");
    }

    #[test]
    fn a_key_color_is_a_single_color_or_off() {
        assert_eq!(parse_key_color("#FF8001"), Ok([255, 128, 1]));
        assert_eq!(parse_key_color("off"), Ok([0; 3]));
        for bad in ["rainbow", "red", ""] {
            assert!(parse_key_color(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn refuses_invalid_arguments() {
        for args in [
            "disco",
            "waves static",
            "--speed",
            "--speed 0",
            "--speed 7",
            "--brightness -1",
            "--brightness 3",
            "--brightness 12",
            "--speed 2 --speed 3",
            "--color ff00",
            "--color +f0000",
            "--color \u{e9}\u{e9}\u{e9}",
            "--direction north",
            "--colour ff0000",
        ] {
            assert!(apply(&original(), args).is_err(), "{args}");
        }
        assert!(apply(&original(), "--color #FF0000").is_ok());
    }
}
