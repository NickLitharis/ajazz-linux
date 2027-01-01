//! Named setups, kept on this computer because the keyboard only has room for one.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::keyboard::Backup;
use crate::session;

const MAX_NAME: usize = 40;

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: String,
    /// What it holds, or why it cannot be used.
    pub saved: Result<Backup, String>,
}

fn folder() -> Result<PathBuf, String> {
    session::user_folder("XDG_DATA_HOME", ".local/share").map(|folder| folder.join("profiles"))
}

/// Holds the name of the profile that was saved or used last.
fn current_file() -> Result<PathBuf, String> {
    session::user_folder("XDG_STATE_HOME", ".local/state").map(|folder| folder.join("profile"))
}

/// Refuses names that cannot be file names.
pub fn check(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("a profile needs a name".into());
    }
    if name.trim() != name || name.starts_with('.') {
        return Err("a name cannot start or end with a space, or start with a dot".into());
    }
    if name.contains(|c: char| c == '/' || c.is_control()) {
        return Err("a name cannot contain /".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("a name can have at most {MAX_NAME} characters"));
    }
    Ok(())
}

fn file(name: &str) -> Result<PathBuf, String> {
    check(name)?;
    Ok(folder()?.join(format!("{name}.txt")))
}

fn existing(name: &str) -> Result<PathBuf, String> {
    let path = file(name)?;
    match path.exists() {
        true => Ok(path),
        false => Err(format!("there is no profile called {name}")),
    }
}

/// Every profile, sorted by name.
pub fn list() -> Result<Vec<Profile>, String> {
    let folder = folder()?;
    list_in(&folder).map_err(|e| format!("cannot read {}: {e}", folder.display()))
}

fn list_in(folder: &Path) -> io::Result<Vec<Profile>> {
    let files = match fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        files => files?,
    };
    let mut profiles = Vec::new();
    for entry in files {
        let path = entry?.path();
        let name = path.file_stem().and_then(|name| name.to_str());
        if let Some(name) = name
            && path.extension().is_some_and(|ending| ending == "txt")
            && check(name).is_ok()
        {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string());
            profiles.push(Profile {
                name: name.into(),
                saved: text.and_then(|text| Ok(Backup::from_text(&text)?.1)),
            });
        }
    }
    profiles.sort_by_cached_key(|profile| (profile.name.to_lowercase(), profile.name.clone()));
    Ok(profiles)
}

/// The profile that was saved or used last. The keyboard may have changed since.
pub fn current() -> Option<String> {
    fs::read_to_string(current_file().ok()?).ok()
}

fn set_current(name: &str) -> Result<(), String> {
    let path = current_file()?;
    session::create_parent(&path)?;
    fs::write(&path, name).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Saves what the keyboard holds now. Only replaces the current profile.
pub fn save(name: &str) -> Result<(), String> {
    let path = file(name)?;
    let replace = current().as_deref() == Some(name);
    if !replace && path.exists() {
        return Err(format!("there is already a profile called {name}"));
    }
    session::create_parent(&path)?;
    session::backup(&path, replace)?;
    set_current(name)
}

/// Puts a profile on the keyboard. Anything not saved in a profile is lost.
pub fn switch(name: &str) -> Result<(), String> {
    session::restore(&existing(name)?, false)?;
    set_current(name)
}

pub fn delete(name: &str) -> Result<(), String> {
    let path = existing(name)?;
    fs::remove_file(&path).map_err(|e| format!("cannot remove {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_names_that_leave_the_folder() {
        for bad in ["", " ", "..", ".hidden", "a/b", "../a", "a\nb", " a", "a "] {
            assert!(check(bad).is_err(), "{bad:?}");
        }
        assert!(check(&"é".repeat(MAX_NAME)).is_ok());
        assert!(check(&"é".repeat(MAX_NAME + 1)).is_err());
        assert!(check("Games, 2.0").is_ok());
    }

    #[test]
    fn lists_damaged_profiles_but_not_other_files() {
        let folder = std::env::temp_dir().join(format!("ak820-profiles-{}", std::process::id()));
        assert!(list_in(&folder).unwrap().is_empty());
        fs::create_dir(&folder).unwrap();
        for name in ["work.txt", "Games 2.0.txt", "Games.txt.part", "notes.md"] {
            fs::write(folder.join(name), "damaged").unwrap();
        }
        let profiles = list_in(&folder).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        let names: Vec<_> = profiles.iter().map(|profile| &profile.name).collect();
        assert_eq!(names, ["Games 2.0", "work"]);
        assert!(profiles.iter().all(|profile| profile.saved.is_err()));
    }
}
