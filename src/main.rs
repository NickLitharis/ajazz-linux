#![forbid(unsafe_code)]

mod hidraw;
mod keyboard;
mod keys;
mod lighting;
mod protocol;
mod settings;

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::process::ExitCode;

use keyboard::{Backup, Keyboard};
use keys::{Key, Layer};
use lighting::{Change, EFFECTS};
use settings::Setting;

const USAGE: &str = "\
Usage: ak820 <command>

  list            Show the keyboard's interfaces. Does not open the keyboard.
  info            Show the keyboard's firmware, battery and limits.
  backup <file>   Save settings, keys, lighting and macros to a new file.
                  Screen images are not included.
  restore [--dry-run] <file>
                  Put back whatever differs from a backup.
  effects         List the lighting effects and the options each one has.
  light           Show the current lighting.
  light [effect | off] [--color <rrggbb | rainbow>] [--brightness <1-6>]
        [--speed <1-6>] [--direction <right | left | up | down>]
                  Change the lighting. Anything you leave out stays as it is.
  brightness <1-6>
                  Short for: light --brightness <1-6>
  colors          Show the color stored for each key.
  color <key>... <rrggbb | off>
                  Set the color of one or more keys, or of all. The colors
                  show while the effect is custom: light custom.
                  Example: color w a s d ff0000.

  keys            Show what every key does, alone and with Fn.
  actions         List the actions you can give a key.
  key <key> <action>
                  Remap a key. Examples: key home end, key fn+home ctrl+c.
  key <key> default
                  Put back a key's factory action.

  settings        Show the sleep timer and key response time.
  sleep <1-30 | off>
                  Minutes without typing before the lights turn off.
                  Has no effect while connected by cable.
  response <1-5>  Key response time; 1 is fastest. If keys repeat by
                  themselves, use a higher level.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["list"] => list(),
        ["info"] => info(),
        ["backup", path] => backup(path),
        ["restore", "--dry-run", path] => restore(path, true),
        ["restore", path] => restore(path, false),
        ["effects"] => {
            effects();
            Ok(())
        }
        ["keys"] => keys(),
        ["actions"] => {
            actions();
            Ok(())
        }
        ["key", name, action] => remap(name, action),
        ["colors"] => colors(),
        ["color", ref names @ .., color] if !names.is_empty() => color_keys(names, color),
        ["settings"] => settings(),
        ["sleep", value] => set(Setting::Sleep, value),
        ["response", value] => set(Setting::Response, value),
        ["light", ref options @ ..] => light(options),
        ["brightness", level] => light(&["--brightness", level]),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn find_interfaces() -> Result<Vec<hidraw::Interface>, String> {
    let found = hidraw::interfaces().map_err(|e| format!("cannot list HID devices: {e}"))?;
    if found.is_empty() {
        return Err("no AK820 Pro (0c45:880d) found; connect it by USB cable".into());
    }
    Ok(found)
}

fn list() -> Result<(), String> {
    for interface in find_interfaces()? {
        println!(
            "{}  {}  usage page {}  output {} bytes{}",
            interface.node.display(),
            interface.name,
            interface
                .usage_page
                .map_or("none".into(), |page| format!("{page:04x}")),
            interface.output_bytes,
            if interface.is_control() {
                "  [control]"
            } else {
                ""
            },
        );
    }
    Ok(())
}

fn open_keyboard() -> Result<Keyboard<File>, String> {
    let found = find_interfaces()?;
    let mut controls = found.iter().filter(|interface| interface.is_control());
    let control = match (controls.next(), controls.next()) {
        (Some(control), None) => control,
        (None, _) => return Err("the keyboard has no supported control interface".into()),
        (Some(_), Some(_)) => return Err("more than one keyboard found; connect only one".into()),
    };
    hidraw::open(control)
        .map(Keyboard)
        .map_err(|e| format!("cannot open {}: {e}", control.node.display()))
}

fn info() -> Result<(), String> {
    let (info, _) = open_keyboard()?.device_info().map_err(|e| e.to_string())?;
    println!("firmware:          {}", info.firmware);
    println!("firmware status:   {}", info.firmware_status);
    println!(
        "internal ID:       {:04x}:{:04x}",
        info.vendor_id, info.product_id
    );
    println!("work mode:         {}", info.work_mode);
    match info.battery_level {
        0 => println!("battery level:     not reported"),
        level => println!("battery level:     {level}"),
    }
    println!("charge status:     {}", info.charge_status);
    println!(
        "profile:           {} (max field {})",
        info.current_profile, info.max_profile
    );
    println!("macro space:       {}", info.macro_space);
    println!("max screen frames: {}", info.screen_max_frames);
    println!("screen direction:  {}", info.screen_direction);
    println!("frame version:     {}", info.frame_version);
    println!("lighting version:  {}", info.lighting_version);
    Ok(())
}

fn backup(path: &str) -> Result<(), String> {
    let cannot_write = |e: std::io::Error| format!("cannot write {path}: {e}");
    if std::fs::exists(path).map_err(cannot_write)? {
        return Err(format!("{path} already exists"));
    }
    let keyboard = open_keyboard()?;
    let (info, raw_info) = keyboard.device_info().map_err(|e| e.to_string())?;
    let read = || keyboard.backup(info.macro_space).map_err(|e| e.to_string());
    let backup = read()?;
    if read()? != backup {
        return Err("two reads gave different results; nothing was saved".into());
    }

    // Macros can contain typed passwords, so only the owner may read the file.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(cannot_write)?;
    file.write_all(backup.to_text(&info, &raw_info).as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(cannot_write)?;
    println!("saved {path} ({} macros)", backup.macros.len());
    Ok(())
}

fn restore(path: &str, dry_run: bool) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let (firmware, saved) = Backup::from_text(&text).map_err(|e| format!("{path}: {e}"))?;
    let keyboard = open_keyboard()?;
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
    let current = || keyboard.backup(info.macro_space).map_err(|e| e.to_string());
    let regions = saved.differences(&current()?);
    if regions.is_empty() {
        println!("the keyboard already matches {path}; nothing written");
        return Ok(());
    }
    println!("different: {regions:?}");
    if dry_run {
        println!("dry run; nothing written");
        return Ok(());
    }
    for region in regions {
        keyboard
            .restore(region, &saved)
            .map_err(|e| format!("{e}\nThe restore is incomplete. Run it again to finish."))?;
    }
    let left = saved.differences(&current()?);
    if !left.is_empty() {
        return Err(format!("written, but these still differ: {left:?}"));
    }
    println!("restored and confirmed");
    Ok(())
}

fn effects() {
    for effect in &EFFECTS {
        let mut options = vec!["brightness".to_owned()];
        if effect.color {
            options.push("color".into());
        }
        if effect.speed {
            options.push("speed".into());
        }
        if !effect.directions.is_empty() {
            let names: Vec<_> = effect.directions.iter().map(|d| d.to_string()).collect();
            options.push(format!("direction ({})", names.join("/")));
        }
        println!("{:<15} {}", effect.name, options.join(", "));
    }
}

fn light(options: &[&str]) -> Result<(), String> {
    let change = Change::parse(options)?;
    let keyboard = open_keyboard()?;
    let current = keyboard.lighting().map_err(|e| e.to_string())?;
    let wanted = current.with(&change)?;
    if wanted != current {
        keyboard.set_lighting(&wanted).map_err(|e| e.to_string())?;
    }
    println!("{wanted}");
    Ok(())
}

fn keys() -> Result<(), String> {
    let keyboard = open_keyboard()?;
    let table = |layer| keyboard.key_table(layer).map_err(|e| e.to_string());
    let (base, function) = (table(Layer::Base)?, table(Layer::Fn)?);
    let describe = |table: &[u8], range: std::ops::Range<usize>| {
        table[range]
            .first_chunk()
            .map_or("?".into(), |&entry| keys::describe(entry))
    };
    println!("{:<15} {:<25} with Fn", "key", "alone");
    for (name, range) in keys::all() {
        let alone = describe(&base, range.clone());
        println!("{name:<15} {alone:<25} {}", describe(&function, range));
    }
    Ok(())
}

fn actions() {
    println!("Keys, mouse and media:\n");
    for name in keys::actions() {
        println!("  {name}");
    }
    println!("\nCombinations: one or two of ctrl, shift, alt, win, then a key, like ctrl+shift+t");
}

fn colors() -> Result<(), String> {
    let stored = open_keyboard()?.key_colors().map_err(|e| e.to_string())?;
    for (name, position) in keys::lights() {
        match stored.as_chunks::<4>().0[position] {
            [_, 0, 0, 0] => println!("{name:<15} off"),
            [_, red, green, blue] => println!("{name:<15} {red:02x}{green:02x}{blue:02x}"),
        }
    }
    Ok(())
}

fn color_keys(names: &[&str], color: &str) -> Result<(), String> {
    let color = lighting::parse_key_color(color)?;
    let positions = keys::parse_lights(names)?;
    let keyboard = open_keyboard()?;
    keyboard
        .set_key_colors(&positions, color)
        .map_err(|e| e.to_string())?;
    println!("colors stored and confirmed");
    let lighting = keyboard.lighting().map_err(|e| e.to_string())?;
    if !lighting.shows_key_colors() {
        println!("to see them, run: ak820 light custom");
    }
    Ok(())
}

fn settings() -> Result<(), String> {
    let stored = open_keyboard()?.settings().map_err(|e| e.to_string())?;
    let describe = |setting: Setting| setting.describe(stored[setting.offset()]);
    println!("sleep:    {}", describe(Setting::Sleep));
    println!("response: {}", describe(Setting::Response));
    Ok(())
}

fn set(setting: Setting, text: &str) -> Result<(), String> {
    let value = setting.parse_value(text)?;
    let previous = open_keyboard()?
        .set_setting(setting, value)
        .map_err(|e| e.to_string())?;
    let (from, to) = (setting.describe(previous), setting.describe(value));
    println!("{from} -> {to}, confirmed");
    Ok(())
}

fn remap(name: &str, action: &str) -> Result<(), String> {
    let key = Key::parse(name)?;
    let chosen = match action {
        "default" => None,
        action => Some(keys::parse_action(action)?),
    };
    let keyboard = open_keyboard()?;
    let new = match chosen {
        Some(entry) => entry,
        None => keyboard.default_entry(key).map_err(|e| e.to_string())?,
    };
    let previous = keyboard.set_key(key, new).map_err(|e| e.to_string())?;
    let (from, to) = (keys::describe(previous), keys::describe(new));
    println!("{name}: {from} -> {to}, confirmed");
    Ok(())
}
