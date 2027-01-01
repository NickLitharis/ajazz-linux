//! Macros: key and mouse button presses and releases with delays. See PROTOCOL.md.

use crate::keys;

pub const SLOTS: usize = 100;
/// Bytes of a stored macro before its events.
pub const HEADER_LEN: usize = 4;

const KEYBOARD: u8 = 0x30;
const MOUSE: u8 = 0x10;
const PRESS: u8 = 0x80;

/// Milliseconds after an event when no wait is given, as in the official driver.
const DELAY: u16 = 10;
const MAX_DELAY: u16 = 60_000;

/// Number of events in a stored macro, from its header.
pub fn event_count(header: [u8; HEADER_LEN]) -> usize {
    // The header counts two per event.
    usize::from(u16::from_le_bytes([header[0], header[1]]) / 2)
}

/// Parses the number shown to users, which starts at 1.
pub fn parse_slot(text: &str) -> Result<usize, String> {
    match text.parse() {
        Ok(number @ 1..=SLOTS) => Ok(number - 1),
        _ => Err(format!("a macro number is 1 to {SLOTS}, not {text:?}")),
    }
}

/// A key or mouse button: its code and the flags that tell which of the two it is.
type Button = (u8, u8);

#[derive(Default)]
struct Events {
    bytes: Vec<u8>,
    held: Vec<Button>,
}

impl Events {
    fn press(&mut self, button: Button) -> Result<(), String> {
        if self.held.contains(&button) {
            return Err(format!("{} is pressed twice", button_name(button)));
        }
        self.held.push(button);
        self.push(button, PRESS);
        Ok(())
    }

    fn release(&mut self, button: Button) -> Result<(), String> {
        let index = self.held.iter().position(|held| *held == button);
        let index = index.ok_or_else(|| {
            let name = button_name(button);
            format!("{name} is released without being pressed")
        })?;
        self.held.remove(index);
        self.push(button, 0);
        Ok(())
    }

    fn push(&mut self, (code, kind): Button, press: u8) {
        let [low, high] = DELAY.to_le_bytes();
        self.bytes.extend([low, high, code, kind | press]);
    }

    fn tap(&mut self, buttons: &[Button]) -> Result<(), String> {
        for &button in buttons {
            self.press(button)?;
        }
        for &button in buttons.iter().rev() {
            self.release(button)?;
        }
        Ok(())
    }

    /// Lengthens the delay after the last event.
    fn wait(&mut self, ms: &str) -> Result<(), String> {
        let last = self.bytes.last_chunk_mut::<4>();
        let [low, high, ..] = last.ok_or("a macro cannot start with a wait")?;
        let delay = ms
            .parse::<u16>()
            .ok()
            .and_then(|ms| ms.checked_add(u16::from_le_bytes([*low, *high])))
            .filter(|delay| *delay <= MAX_DELAY)
            .ok_or(format!(
                "cannot wait {ms:?}; give milliseconds, less than {MAX_DELAY} in a row"
            ))?;
        [*low, *high] = delay.to_le_bytes();
        Ok(())
    }
}

/// Parses the steps of a macro into its stored form. Every press must have a release,
/// because the keyboard would otherwise keep the key pressed.
pub fn parse(steps: &[&str]) -> Result<Vec<u8>, String> {
    let mut events = Events::default();
    for step in steps {
        match step.split_once(':') {
            Some(("text", text)) => {
                for c in text.chars() {
                    let (shift, usage) = typed(c).ok_or(format!(
                        "cannot type {c:?}; only US keyboard characters work"
                    ))?;
                    let keys = [(keys::LEFT_SHIFT, KEYBOARD), (usage, KEYBOARD)];
                    events.tap(if shift { &keys } else { &keys[1..] })?;
                }
            }
            Some(("wait", ms)) => events.wait(ms)?,
            Some(("down", name)) => events.press(button(name)?)?,
            Some(("up", name)) => events.release(button(name)?)?,
            _ => {
                let buttons: Vec<_> = step.split('+').map(button).collect::<Result<_, _>>()?;
                events.tap(&buttons)?;
            }
        }
    }
    if let Some(&held) = events.held.first() {
        let name = button_name(held);
        return Err(format!("{name} is never released; add up:{name}"));
    }
    if events.bytes.is_empty() {
        return Err("the macro has no steps".into());
    }
    let count = u16::try_from(events.bytes.len() / 2).map_err(|_| "the macro is too long")?;
    let [low, high] = count.to_le_bytes();
    let mut stored = vec![low, high, 0, 0];
    stored.append(&mut events.bytes);
    Ok(stored)
}

/// Describes a stored macro in the form that `parse` accepts.
pub fn describe(stored: &[u8]) -> String {
    let events = stored.get(HEADER_LEN..).unwrap_or_default();
    let mut events = events.as_chunks::<4>().0;
    let mut steps = Vec::new();
    while let [[low, high, code, flags], rest @ ..] = events {
        let button = (*code, flags & !PRESS);
        let name = button_name(button);
        let mut delay = u16::from_le_bytes([*low, *high]);
        events = rest;
        match rest {
            [[low, high, next, kind], rest @ ..]
                if flags & PRESS != 0 && delay <= DELAY && (*next, *kind) == button =>
            {
                steps.push(name);
                delay = u16::from_le_bytes([*low, *high]);
                events = rest;
            }
            _ if flags & PRESS != 0 => steps.push(format!("down:{name}")),
            _ => steps.push(format!("up:{name}")),
        }
        if delay > DELAY {
            steps.push(format!("wait:{}", delay - DELAY));
        }
    }
    steps.join(" ")
}

fn button(name: &str) -> Result<Button, String> {
    let name = name.to_ascii_lowercase();
    if let Some(bit) = keys::mouse_button(&name) {
        return Ok((bit, MOUSE));
    }
    keys::usage(&name)
        .map(|usage| (usage, KEYBOARD))
        .ok_or(format!(
            "unknown step {name:?}; use a key, a mouse button, text:, wait:, down: or up:"
        ))
}

fn button_name((code, kind): Button) -> String {
    let name = match kind {
        KEYBOARD => keys::name(code),
        MOUSE => keys::mouse_button_name(code),
        _ => None,
    };
    name.map_or_else(|| format!("unknown-{kind:02x}-{code:02x}"), str::to_owned)
}

/// The visible character that a key types on a US layout, if it types one.
pub fn character(shift: bool, key: &str) -> Option<char> {
    let usage = keys::usage(key)?;
    (' '..='~').find(|c| typed(*c) == Some((shift, usage)))
}

/// Whether shift is needed, and the HID usage, to type `c` on a US layout.
fn typed(c: char) -> Option<(bool, u8)> {
    // Usages 30 to 56 in order. NUL marks the ones that type nothing.
    const PLAIN: &[u8] = b"1234567890\n\0\0\t -=[]\\\0;'`,./";
    const SHIFTED: &[u8] = b"!@#$%^&*()\0\0\0\0\0_+{}|\0:\"~<>?";
    let c = u8::try_from(c).ok().filter(|c| *c != 0)?;
    let find = |table: &[u8]| Some(30 + table.iter().position(|t| *t == c)? as u8);
    match c {
        b'a'..=b'z' => Some((false, 4 + c - b'a')),
        b'A'..=b'Z' => Some((true, 4 + c - b'A')),
        _ => find(PLAIN)
            .map(|usage| (false, usage))
            .or_else(|| find(SHIFTED).map(|usage| (true, usage))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_steps_as_the_driver_does() {
        assert_eq!(
            parse(&["ctrl+c", "wait:500", "mouse-right"]).unwrap(),
            [
                12, 0, 0, 0, // six events
                10, 0, 224, 0xB0, 10, 0, 6, 0xB0, // ctrl and c down
                10, 0, 6, 0x30, 0xFE, 1, 224, 0x30, // c and ctrl up, then 510 ms
                10, 0, 2, 0x90, 10, 0, 2, 0x10, // mouse button down and up
            ]
        );
    }

    #[test]
    fn types_text() {
        let codes = |text: &str| -> Vec<(u8, u8)> {
            let stored = parse(&[&format!("text:{text}")]).unwrap();
            let events = stored[HEADER_LEN..].as_chunks::<4>().0;
            events.iter().map(|e| (e[2], e[3])).collect()
        };
        assert_eq!(
            codes("aZ"),
            [
                (4, 0xB0),
                (4, 0x30),
                (225, 0xB0),
                (29, 0xB0),
                (29, 0x30),
                (225, 0x30)
            ]
        );
        // Every printable character, as the keys of a US keyboard.
        for (key, plain, shifted) in [
            ("1", '1', '!'),
            ("2", '2', '@'),
            ("3", '3', '#'),
            ("4", '4', '$'),
            ("5", '5', '%'),
            ("6", '6', '^'),
            ("7", '7', '&'),
            ("8", '8', '*'),
            ("9", '9', '('),
            ("0", '0', ')'),
            ("minus", '-', '_'),
            ("equal", '=', '+'),
            ("left-bracket", '[', '{'),
            ("right-bracket", ']', '}'),
            ("backslash", '\\', '|'),
            ("semicolon", ';', ':'),
            ("quote", '\'', '"'),
            ("grave", '`', '~'),
            ("comma", ',', '<'),
            ("period", '.', '>'),
            ("slash", '/', '?'),
        ] {
            let usage = keys::usage(key).unwrap();
            assert_eq!(typed(plain), Some((false, usage)), "{plain}");
            assert_eq!(typed(shifted), Some((true, usage)), "{shifted}");
        }
        assert_eq!(typed(' '), Some((false, 44)));
        assert!(parse(&["text:\u{e9}"]).is_err());
    }

    #[test]
    fn describes_what_it_parses() {
        for steps in [
            "a b wait:100 mouse-left",
            "down:left-ctrl c wait:5 v up:left-ctrl",
            "down:a wait:1000 up:a",
            "enter wait:59990",
        ] {
            let list: Vec<_> = steps.split(' ').collect();
            assert_eq!(describe(&parse(&list).unwrap()), steps);
        }
    }

    #[test]
    fn refuses_unsafe_or_invalid_steps() {
        for steps in [
            &["down:a"][..],
            &["up:a"],
            &["down:a", "a", "up:a"],
            &["ctrl+ctrl"],
            &["wait:5", "a"],
            &["a", "wait:60000"],
            &["a", "wait:30000", "wait:30000"],
            &["a", "wait:-1"],
            &["banana"],
            &["scroll-up"],
            &["volume-up"],
            &["text:"],
            &[],
        ] {
            assert!(parse(steps).is_err(), "{steps:?}");
        }
    }

    #[test]
    fn slots_are_numbered_from_one() {
        assert_eq!(parse_slot("1"), Ok(0));
        assert_eq!(parse_slot("100"), Ok(99));
        for bad in ["0", "101", "-1", "x"] {
            assert!(parse_slot(bad).is_err(), "{bad}");
        }
    }
}
