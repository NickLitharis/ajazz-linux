//! Names as people read them.

use ak820::keys::{self, Entry, Key};

/// Turns `left-ctrl` into `Left Ctrl`.
pub fn pretty(name: &str) -> String {
    let words: Vec<_> = name.split('-').map(sentence).collect();
    words.join(" ")
}

/// Starts an error message with a capital letter.
pub fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(chars).collect()
}

/// Turns the name of one action into words.
pub fn named(name: &str) -> String {
    match name {
        "none" => "Nothing".into(),
        "default" => "Factory action".into(),
        // The keyboard came with it, but does not tell what it is.
        name if name.starts_with("unknown") => "Built-in action".into(),
        name => pretty(name),
    }
}

/// Describes what a key does. `macro_name` gets the macro's place on the keyboard.
pub fn action(entry: Entry, macro_name: impl Fn(usize) -> String) -> String {
    let text = keys::describe(entry);
    if let Some(pair) = text.strip_prefix("(pair ") {
        let names: Vec<_> = pair.split(' ').take(2).map(pretty).collect();
        return format!("Pair {}", names.join(" and "));
    }
    if let Some(slot) = keys::macro_slot(entry) {
        let name = macro_name(slot.into());
        return match entry {
            [_, _, 1, times] => format!("{name}, {times} times"),
            [_, _, 2, _] => format!("{name}, repeating"),
            _ => name,
        };
    }
    if let Some((tap, hold)) = text
        .strip_prefix("tap:")
        .and_then(|text| text.split_once(",hold:"))
    {
        let hold = hold.split(':').next().unwrap_or(hold);
        return format!("Tap {}, hold {}", pretty(tap), pretty(hold));
    }
    if let Some(key) = text.strip_prefix("toggle:") {
        return format!("Keep {} pressed", pretty(key));
    }
    text.split('+').map(named).collect::<Vec<_>>().join(" + ")
}

/// Says what a key does in the little room there is on a keycap.
pub fn note(entry: Entry, macro_name: impl Fn(usize) -> String) -> String {
    let short = match keys::describe(entry).as_str() {
        "bluetooth-1" => "BT 1",
        "bluetooth-2" => "BT 2",
        "bluetooth-3" => "BT 3",
        "reconnect-wireless" => "2.4G",
        "next-light-effect" => "Next effect",
        "next-light-color" => "Next color",
        "light-brightness-up" => "Light +",
        "light-brightness-down" => "Light -",
        "light-speed-up" => "Speed +",
        "light-speed-down" => "Speed -",
        "light-direction" => "Light way",
        "lock-win-key" => "Lock Win",
        "screen-in-chinese" => "Chinese",
        "screen-in-english" => "English",
        "screen-animation" => "Picture",
        "custom-lights-1" => "Lights 1",
        "custom-lights-2" => "Lights 2",
        "custom-lights-3" => "Lights 3",
        "record-custom-lights" => "Record lights",
        "factory-reset" => "Reset",
        "print-screen" => "Print",
        "volume-up" => "Vol +",
        "volume-down" => "Vol -",
        text if text.starts_with("unknown") => "Built in",
        _ => return action(entry, macro_name),
    };
    short.into()
}

/// Names a key, such as `Fn + T`.
pub fn key(key: Key) -> String {
    let name = key.to_string();
    name.split('+').map(pretty).collect::<Vec<_>>().join(" + ")
}
