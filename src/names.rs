//! Names for macros. The keyboard has no room for them, so they are kept on this computer,
//! with what the macro does. That way a name follows its macro through profiles and backups.

use std::fs;
use std::path::PathBuf;

use crate::{macros, session};

pub const MAX_NAME: usize = 40;

#[derive(Default)]
pub struct Names {
    file: Option<PathBuf>,
    /// The steps and the name of each macro.
    names: Vec<(String, String)>,
}

pub fn file() -> Option<PathBuf> {
    let folder = session::user_folder("XDG_DATA_HOME", ".local/share").ok()?;
    Some(folder.join("macro-names.txt"))
}

impl Names {
    /// Names are only remembered until the program ends if there is no `file`.
    pub fn open(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|file| fs::read_to_string(file).ok());
        let text = text.unwrap_or_default();
        let lines = text.lines().filter_map(|line| line.split_once('\t'));
        let names = lines.map(|(steps, name)| (steps.into(), name.into()));
        Self {
            names: names.collect(),
            file,
        }
    }

    /// The name of the macro that is stored as `data`.
    pub fn get(&self, data: &[u8]) -> Option<&str> {
        if self.names.is_empty() {
            return None;
        }
        let steps = macros::describe(data);
        self.names
            .iter()
            .find_map(|(known, name)| (*known == steps).then_some(name.as_str()))
    }

    /// Takes the name away if it is empty.
    pub fn set(&mut self, data: &[u8], name: &str) -> Result<(), String> {
        let name: String = name.trim().chars().filter(|c| !c.is_control()).collect();
        if self.get(data).unwrap_or_default() == name {
            return Ok(());
        }
        let steps = macros::describe(data);
        self.names.retain(|(known, _)| *known != steps);
        if !name.is_empty() {
            self.names.push((steps, name));
        }
        let Some(file) = &self.file else {
            return Ok(());
        };
        let lines = self.names.iter();
        let text: String = lines
            .map(|(steps, name)| format!("{steps}\t{name}\n"))
            .collect();
        session::create_parent(file)?;
        // The old names stay whole until the new ones are.
        let part = file.with_added_extension("part");
        fs::write(&part, text)
            .and_then(|()| fs::rename(&part, file))
            .map_err(|e| format!("cannot write {}: {e}", file.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_names_by_what_a_macro_does() {
        let folder = std::env::temp_dir().join(format!("ak820-names-{}", std::process::id()));
        let file = folder.join("names.txt");
        let hello = macros::parse(&["text:Hello you", "enter"]).unwrap();
        let other = macros::parse(&["f14"]).unwrap();
        let mut names = Names::open(Some(file.clone()));
        names.set(&hello, " Greet\tthem ").unwrap();
        names.set(&other, "Kitty").unwrap();
        names.set(&other, "").unwrap();
        let names = Names::open(Some(file));
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(names.get(&hello), Some("Greetthem"));
        assert_eq!(names.get(&other), None);
    }
}
