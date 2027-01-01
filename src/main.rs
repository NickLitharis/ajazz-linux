#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use ak820::keys::{self, Key, Layer};
use ak820::lighting::{self, Change, EFFECTS};
use ak820::names::{self, Names};
use ak820::screen::{self, Fit};
use ak820::settings::Setting;
use ak820::{macros, profiles, session};

const USAGE: &str = "\
Usage: ak820 <command>

  list            Show the keyboard's interfaces. Does not open the keyboard.
  info            Show the keyboard's firmware, battery and limits.
  backup <file>   Save settings, keys, lighting and macros to a new file.
                  Screen images are not included.
  restore [--dry-run] <file>
                  Put back whatever differs from a backup.

  profiles        Show your profiles. Each one holds settings, keys, lighting
                  and macros, and is kept on this computer.
  profile save <name>
                  Save how the keyboard is now. Saving the profile in use
                  again replaces it.
  profile use [--lose-changes] <name>
                  Switch to a profile.
  profile delete <name>

  effects         List the lighting effects and the options each one has.
  light           Show the current lighting.
  light [effect | off] [--color <rrggbb | rainbow>] [--brightness <0-5>]
        [--speed <0-5>] [--direction <right | left | up | down>]
                  Change the lighting. Anything you leave out stays as it is.
  brightness <0-5>
                  Short for: light --brightness <0-5>. 0 is dark.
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

  key <key> tap:<key>,hold:<key>
                  Do one thing when tapped and another when held. Add :300 to
                  count as held after 300 ms; the normal time is 400.
                  Example: key caps-lock tap:esc,hold:ctrl
  key <key> toggle:<key>
                  A tap keeps the key pressed until you tap again. Holding it
                  works as usual.
  pair <key> <key> <last | first | second | neither>
                  Choose which key counts while both are held, for example
                  for moving in games: pair a d last
  unpair <key>    Put back a key and its partner.

  music [color]   Show playing sound as bars on the keys, until you press Ctrl+C.
                  Needs the USB cable.
  screen [--fill] <file>
                  Show a picture or GIF on the screen. This replaces the stored
                  one, which cannot be read back. Long GIFs take up to 3 minutes.
                  --fill cuts off the sides instead of leaving black around it.
                  Fn+Delete switches between the picture and the clock page.
  clock           Set the screen's clock to this computer's time.

  macros          Show the stored macros.
  macro <1-100> <step>...
                  Store a macro. Anyone who uses the keyboard can read its
                  macros, so do not put passwords in them. Steps:
                    ctrl+c, enter, mouse-left   press and release
                    \"text:Hello you\"            type, as on a US keyboard
                    wait:500                    wait, in milliseconds
                    down:shift, up:shift        hold a key, then release it
  macro <1-100> clear
                  Delete a macro.
  key <key> macro:<1-100>
                  Make a key run a macro once. Add :x5 to run it 5 times, or
                  :loop to repeat it until the key is pressed again.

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
        ["profiles"] => list_profiles(),
        ["profile", "save", name] => save_profile(name),
        ["profile", "use", name] => use_profile(name, false),
        ["profile", "use", "--lose-changes", name] => use_profile(name, true),
        ["profile", "delete", name] => delete_profile(name),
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
        ["pair", first, second, mode] => pair(first, second, mode),
        ["unpair", name] => unpair(name),
        ["clock"] => set_clock(),
        ["screen", "--fill", path] => set_screen(path, Fit::Fill(0.5)),
        ["screen", path] => set_screen(path, Fit::Whole),
        ["music"] => music(None),
        ["music", color] => music(Some(color)),
        ["macros"] => list_macros(),
        ["macro", number, "clear"] => set_macro(number, None),
        ["macro", number, ref steps @ ..] if !steps.is_empty() => set_macro(number, Some(steps)),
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

fn list() -> Result<(), String> {
    for interface in session::interfaces()? {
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

fn info() -> Result<(), String> {
    let (info, _) = session::open()?.device_info().map_err(|e| e.to_string())?;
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
    let saved = session::backup(Path::new(path), false)?;
    println!("saved {path} ({} macros)", saved.macros.len());
    Ok(())
}

fn restore(path: &str, dry_run: bool) -> Result<(), String> {
    let regions = session::restore(Path::new(path), dry_run)?;
    if regions.is_empty() {
        println!("the keyboard already matches {path}; nothing written");
    } else if dry_run {
        println!("different: {regions:?}\ndry run; nothing written");
    } else {
        println!("restored and confirmed: {regions:?}");
    }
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
    let keyboard = session::open()?;
    let current = keyboard.lighting().map_err(|e| e.to_string())?;
    let wanted = current.with(&change)?;
    if wanted != current {
        keyboard.set_lighting(&wanted).map_err(|e| e.to_string())?;
    }
    println!("{wanted}");
    Ok(())
}

fn keys() -> Result<(), String> {
    let keyboard = session::open()?;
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
    println!("\nThe keyboard's own functions, which it has together with Fn:\n");
    for name in keys::functions() {
        println!("  {name}");
    }
    println!("\nCombinations: one or two of ctrl, shift, alt, win, then a key, like ctrl+shift+t");
    println!("Macros: macro:1, macro:1:x5 or macro:1:loop");
    println!("Tap and hold: tap:esc,hold:ctrl or tap:esc,hold:ctrl:300");
    println!("Stay pressed until tapped again: toggle:c");
}

fn list_macros() -> Result<(), String> {
    let keyboard = session::open()?;
    let (info, _) = keyboard.device_info().map_err(|e| e.to_string())?;
    let (_, stored) = keyboard
        .macros(info.macro_space)
        .map_err(|e| e.to_string())?;
    if stored.is_empty() {
        println!("no macros stored");
    }
    let names = Names::open(names::file());
    for (slot, data) in stored {
        let name = names.get(&data).map(|name| format!("{name}: "));
        let name = name.unwrap_or_default();
        println!("{:<4} {name}{}", slot + 1, macros::describe(&data));
    }
    Ok(())
}

fn set_macro(number: &str, steps: Option<&[&str]>) -> Result<(), String> {
    let slot = macros::parse_slot(number)?;
    let new = steps.map(macros::parse).transpose()?;
    let done = if new.is_some() { "stored" } else { "deleted" };
    session::set_macro(slot, new)?;
    println!("macro {number} {done} and confirmed");
    Ok(())
}

fn colors() -> Result<(), String> {
    let stored = session::open()?.key_colors().map_err(|e| e.to_string())?;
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
    let keyboard = session::open()?;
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

fn set_clock() -> Result<(), String> {
    session::set_clock()?;
    println!("clock set");
    Ok(())
}

fn set_screen(path: &str, fit: Fit) -> Result<(), String> {
    let (info, _) = session::open()?.device_info().map_err(|e| e.to_string())?;
    let data = screen::load(Path::new(path), info.screen_max_frames.into(), fit)?.data;
    session::send_picture(&data, |sent, count| {
        eprint!("\rsending {}%", u32::from(sent) * 100 / u32::from(count));
    })?;
    eprintln!();
    println!("frames sent: {}", data[0]);
    println!("Fn+Delete switches between the picture and the clock page");
    Ok(())
}

/// Shows the computer's sound on the keys until the user presses Ctrl+C.
fn music(color: Option<&str>) -> Result<(), String> {
    let color = color.map(lighting::parse_key_color).transpose()?;
    println!("showing music; press Ctrl+C to stop");
    session::play_music(color, &AtomicBool::new(false), |_| {})
}

fn list_profiles() -> Result<(), String> {
    let profiles = profiles::list()?;
    if profiles.is_empty() {
        println!("no profiles; save one with: ak820 profile save <name>");
        return Ok(());
    }
    let snapshot = session::load()?;
    for profile in &profiles {
        let in_use = snapshot.profile.as_ref() == Some(&profile.name);
        let note = match (&profile.saved, in_use) {
            (Err(problem), _) => format!("  damaged: {problem}"),
            (Ok(_), false) => String::new(),
            (Ok(_), true) if snapshot.holds(profile) => "  in use".into(),
            (Ok(_), true) => "  in use, with changes".into(),
        };
        println!("{}{note}", profile.name);
    }
    Ok(())
}

fn save_profile(name: &str) -> Result<(), String> {
    profiles::save(name)?;
    println!("saved {name}");
    Ok(())
}

fn use_profile(name: &str, lose_changes: bool) -> Result<(), String> {
    if !lose_changes {
        let snapshot = session::load()?;
        let exists = snapshot.profiles.iter().any(|p| p.name == name);
        if exists && !snapshot.profiles.iter().any(|p| snapshot.holds(p)) {
            return Err(
                "what the keyboard holds now is not saved in a profile\nSave it first with: \
                 ak820 profile save <name>\nOr lose it: ak820 profile use --lose-changes <name>"
                    .into(),
            );
        }
    }
    profiles::switch(name)?;
    println!("now using {name}");
    Ok(())
}

fn delete_profile(name: &str) -> Result<(), String> {
    profiles::delete(name)?;
    println!("deleted {name}");
    Ok(())
}

fn settings() -> Result<(), String> {
    let stored = session::open()?.settings().map_err(|e| e.to_string())?;
    let describe = |setting: Setting| setting.describe(stored[setting.offset()]);
    println!("sleep:    {}", describe(Setting::Sleep));
    println!("response: {}", describe(Setting::Response));
    Ok(())
}

fn set(setting: Setting, text: &str) -> Result<(), String> {
    let value = setting.parse_value(text)?;
    let previous = session::open()?
        .set_setting(setting, value)
        .map_err(|e| e.to_string())?;
    let (from, to) = (setting.describe(previous), setting.describe(value));
    println!("{from} -> {to}, confirmed");
    Ok(())
}

fn pair(first: &str, second: &str, mode: &str) -> Result<(), String> {
    let (key1, key2) = (Key::parse(first)?, Key::parse(second)?);
    let new = keys::pair(key1, key2, mode)?;
    session::open()?
        .pair(key1, key2, new)
        .map_err(|e| e.to_string())?;
    println!("{}, confirmed", keys::describe(new));
    Ok(())
}

fn unpair(name: &str) -> Result<(), String> {
    let key = Key::parse(name)?;
    let [first, second] = session::open()?.unpair(key).map_err(|e| e.to_string())?;
    println!("{first} and {second} are back to normal, confirmed");
    Ok(())
}

fn remap(name: &str, action: &str) -> Result<(), String> {
    let key = Key::parse(name)?;
    let chosen = match action {
        "default" => None,
        action => Some(keys::parse_action(action)?),
    };
    let (previous, new) = session::open()?
        .remap(key, chosen)
        .map_err(|e| e.to_string())?;
    let (from, to) = (keys::describe(previous), keys::describe(new));
    println!("{key}: {from} -> {to}, confirmed");
    Ok(())
}
