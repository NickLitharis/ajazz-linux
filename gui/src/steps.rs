//! Macro steps as the editor shows them.

use ak820::{keys, macros};

/// Modifiers that the editor offers, in the order of `Step::Press::modifiers`.
pub const MODIFIERS: [(&str, &str); 4] = [
    ("left-ctrl", "Ctrl"),
    ("left-shift", "Shift"),
    ("left-alt", "Alt"),
    ("left-win", "Win"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Text(String),
    Press { modifiers: [bool; 4], key: String },
    Wait(u16),
    Down(String),
    Up(String),
}

impl Step {
    pub fn press(key: &str) -> Self {
        Step::Press {
            modifiers: [false; 4],
            key: key.into(),
        }
    }

    /// The form that `macros::parse` accepts.
    fn to_text(&self) -> String {
        match self {
            Step::Text(text) => format!("text:{text}"),
            Step::Press { modifiers, key } => MODIFIERS
                .iter()
                .zip(modifiers)
                .filter(|(_, on)| **on)
                .map(|((name, _), _)| *name)
                .chain([key.as_str()])
                .collect::<Vec<_>>()
                .join("+"),
            Step::Wait(ms) => format!("wait:{ms}"),
            Step::Down(key) => format!("down:{key}"),
            Step::Up(key) => format!("up:{key}"),
        }
    }
}

pub fn store(steps: &[Step]) -> Result<Vec<u8>, String> {
    let texts: Vec<_> = steps.iter().map(Step::to_text).collect();
    let texts: Vec<_> = texts.iter().map(String::as_str).collect();
    macros::parse(&texts)
}

/// Joins single presses into combinations and typed text where that means the same.
pub fn read(stored: &[u8]) -> Vec<Step> {
    let text = macros::describe(stored);
    let mut rest: Vec<&str> = text.split_whitespace().collect();
    let mut steps = Vec::new();
    while !rest.is_empty() {
        let (step, used) = first_step(&rest);
        rest.drain(..used);
        match (character(&step), steps.last_mut()) {
            (Some(c), Some(Step::Text(text))) => text.push(c),
            (Some(c), Some(last)) if character(last).is_some() => {
                let first = character(last).into_iter();
                *last = Step::Text(first.chain([c]).collect());
            }
            _ => steps.push(step),
        }
    }
    // One shifted character reads better as text than as Shift and a key.
    for step in &mut steps {
        if let (Step::Press { modifiers, .. }, Some(c)) = (&*step, character(step))
            && modifiers[1]
        {
            *step = Step::Text(c.into());
        }
    }
    steps
}

fn first_step(rest: &[&str]) -> (Step, usize) {
    let step = rest[0];
    if let Some(ms) = step.strip_prefix("wait:") {
        // `describe` only writes numbers that fit.
        return (Step::Wait(ms.parse().unwrap_or(0)), 1);
    }
    if let Some(name) = step.strip_prefix("up:") {
        return (Step::Up(name.into()), 1);
    }
    let Some(name) = step.strip_prefix("down:") else {
        return (Step::press(step), 1);
    };
    combination(rest).unwrap_or_else(|| (Step::Down(name.into()), 1))
}

/// Finds modifiers pressed one after another, a key, and the releases in reverse order.
fn combination(rest: &[&str]) -> Option<(Step, usize)> {
    let held: Vec<_> = rest
        .iter()
        .map_while(|step| step.strip_prefix("down:"))
        .map(|name| MODIFIERS.iter().position(|(m, _)| *m == name))
        .collect::<Option<_>>()?;
    // The editor stores modifiers in its own order, so only that order is a combination.
    if !held.is_sorted() {
        return None;
    }
    let key = *rest.get(held.len())?;
    if key.contains(':') {
        return None;
    }
    let releases = rest.get(held.len() + 1..held.len() * 2 + 1)?;
    let wanted = held.iter().rev().map(|&index| MODIFIERS[index].0);
    if !releases
        .iter()
        .zip(wanted)
        .all(|(step, name)| step.strip_prefix("up:") == Some(name))
    {
        return None;
    }
    let mut modifiers = [false; 4];
    for index in &held {
        modifiers[*index] = true;
    }
    let key = key.to_owned();
    Some((Step::Press { modifiers, key }, held.len() * 2 + 1))
}

/// The character that a press types, if it is nothing more than that.
fn character(step: &Step) -> Option<char> {
    match step {
        Step::Press {
            modifiers: [false, shift, false, false],
            key,
        } => macros::character(*shift, key),
        _ => None,
    }
}

/// Names that a macro can press.
pub fn buttons() -> impl Iterator<Item = &'static str> {
    keys::actions().filter(|name| keys::usage(name).is_some() || keys::mouse_button(name).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(steps: &[&str]) -> Vec<u8> {
        macros::parse(steps).unwrap()
    }

    #[test]
    fn reads_back_what_people_wrote() {
        let text = |text: &str| Step::Text(text.into());
        let copy = Step::Press {
            modifiers: [true, false, false, false],
            key: "c".into(),
        };
        let steps = [
            text("Hello, World!"),
            Step::press("enter"),
            copy,
            Step::Wait(500),
            Step::press("mouse-left"),
            Step::Down("left-shift".into()),
            Step::press("left"),
            Step::press("right"),
            Step::Up("left-shift".into()),
            text("A"),
        ];
        assert_eq!(read(&store(&steps).unwrap()), steps);
        assert_eq!(read(&stored(&["a"])), [Step::press("a")]);
    }

    #[test]
    fn keeps_every_event() {
        for steps in [
            &["ctrl+shift+t", "shift+ctrl+t", "text:aB c"][..],
            &["down:ctrl", "a", "b", "up:ctrl"],
            &["down:ctrl", "down:shift", "a", "up:ctrl", "up:shift"],
            &["down:ctrl", "wait:5", "a", "up:ctrl", "a", "wait:9", "b"],
            &[
                "down:a",
                "b",
                "up:a",
                "ctrl",
                "ctrl+mouse-left",
                "right-ctrl+x",
            ],
        ] {
            let stored = stored(steps);
            assert_eq!(store(&read(&stored)).unwrap(), stored, "{steps:?}");
        }
    }
}
