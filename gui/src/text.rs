//! Names as people read them.

use ak820::keys::{self, Entry};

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

/// Describes what a key does.
pub fn action(entry: Entry) -> String {
    let text = keys::describe(entry);
    if let Some(inner) = text.strip_prefix('(') {
        let inner = inner.trim_end_matches(')');
        return match inner.strip_prefix("pair ") {
            Some(pair) => {
                let names: Vec<_> = pair.split(' ').take(2).map(pretty).collect();
                format!("Pair {}", names.join(" and "))
            }
            None => pretty(inner),
        };
    }
    if let Some(number) = text.strip_prefix("macro:") {
        return match number.split_once(':') {
            None => format!("Macro {number}"),
            Some((number, "loop")) => format!("Macro {number}, repeating"),
            Some((number, times)) => format!("Macro {number}, {} times", &times[1..]),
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
    if text.starts_with("unknown") {
        return "Unknown action".into();
    }
    if text == "none" {
        return "Nothing".into();
    }
    text.split('+').map(pretty).collect::<Vec<_>>().join(" + ")
}
