#![forbid(unsafe_code)]

mod hidraw;
mod keyboard;
mod keys;
mod lighting;
mod macros;
mod music;
mod protocol;
mod screen;
mod settings;

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

use keyboard::{Backup, Keyboard};
use keys::{Entry, Key, Layer};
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
  screen <file>   Show a picture or GIF on the screen. This replaces the stored
                  one, which cannot be read back. Long GIFs take up to 3 minutes.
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
        ["screen", path] => set_screen(path),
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

fn find_interfaces() -> Result<Vec<hidraw::Interface>, String> {
    let found = hidraw::interfaces().map_err(|e| format!("cannot list HID devices: {e}"))?;
    if found.is_empty() {
        return Err("no AK820 Pro found; connect its USB cable or its wireless receiver".into());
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
    let control = hidraw::control(&found)?;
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
    println!("Macros: macro:1, macro:1:x5 or macro:1:loop");
    println!("Tap and hold: tap:esc,hold:ctrl or tap:esc,hold:ctrl:300");
    println!("Stay pressed until tapped again: toggle:c");
}

fn macro_space(keyboard: &Keyboard<File>) -> Result<u16, String> {
    let (info, _) = keyboard.device_info().map_err(|e| e.to_string())?;
    Ok(info.macro_space)
}

fn list_macros() -> Result<(), String> {
    let keyboard = open_keyboard()?;
    let space = macro_space(&keyboard)?;
    let (_, stored) = keyboard.macros(space).map_err(|e| e.to_string())?;
    if stored.is_empty() {
        println!("no macros stored");
    }
    for (slot, data) in stored {
        println!("{:<4} {}", slot + 1, macros::describe(&data));
    }
    Ok(())
}

fn set_macro(number: &str, steps: Option<&[&str]>) -> Result<(), String> {
    let slot = macros::parse_slot(number)?;
    let new = steps.map(macros::parse).transpose()?;
    let keyboard = open_keyboard()?;
    if new.is_none() {
        for (layer, prefix) in [(Layer::Base, ""), (Layer::Fn, "fn+")] {
            let table = keyboard.key_table(layer).map_err(|e| e.to_string())?;
            let runs = |range: std::ops::Range<usize>| {
                let entry = table[range].first_chunk().copied();
                entry.and_then(keys::macro_slot) == Some(slot as u8)
            };
            if let Some((name, _)) = keys::all().find(|(_, range)| runs(range.clone())) {
                return Err(format!(
                    "{prefix}{name} runs this macro; first use: key {prefix}{name} default"
                ));
            }
        }
    }
    let space = macro_space(&keyboard)?;
    let done = if new.is_some() { "stored" } else { "deleted" };
    keyboard
        .set_macro(slot, new, space)
        .map_err(|e| e.to_string())?;
    println!("macro {number} {done} and confirmed");
    Ok(())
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

/// Sets the keyboard's clock to this computer's local time.
fn set_clock() -> Result<(), String> {
    // The standard library has no time zones.
    let output = Command::new("date")
        .arg("+%y %m %d %H %M %S %w")
        .output()
        .map_err(|e| format!("cannot run date: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let parts: Vec<u8> = text.split_whitespace().flat_map(str::parse).collect();
    let time: [u8; 7] = parts
        .try_into()
        .map_err(|_| format!("unexpected answer from date: {text:?}"))?;
    open_keyboard()?
        .set_clock(time)
        .map_err(|e| e.to_string())?;
    println!("clock set");
    Ok(())
}

fn set_screen(path: &str) -> Result<(), String> {
    let found = find_interfaces()?;
    let Some(interface) = found.iter().find(|interface| interface.is_screen()) else {
        return Err("the screen can only be changed through the USB cable".into());
    };
    let (info, _) = open_keyboard()?.device_info().map_err(|e| e.to_string())?;
    let data = screen::load(Path::new(path), info.screen_max_frames.into())?;
    let device = hidraw::open(interface)
        .map_err(|e| format!("cannot open {}: {e}", interface.node.display()))?;
    keyboard::send_picture(&device, &data, |sent, count| {
        eprint!("\rsending {}%", u32::from(sent) * 100 / u32::from(count));
    })
    .map_err(|e| format!("{e}\nThe picture is incomplete. Run the command again."))?;
    eprintln!();
    println!("frames sent: {}", data[0]);
    println!("Fn+Delete switches between the picture and the clock page");
    Ok(())
}

/// Shows the computer's sound on the keys until the user presses Ctrl+C.
fn music(color: Option<&str>) -> Result<(), String> {
    let color = color.map(lighting::parse_key_color).transpose()?;
    let keyboard = open_keyboard()?;
    let mut recorder = Command::new("parec")
        .args(["--device=@DEFAULT_MONITOR@", "--format=float32le"])
        .args(["--channels=1", "--latency-msec=20"])
        .arg(format!("--rate={}", music::SAMPLE_RATE))
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run parec (package pulseaudio-utils): {e}"))?;
    let mut sound = recorder.stdout.take().expect("stdout is piped");
    println!("showing music; press Ctrl+C to stop");
    let mut visualizer = music::Visualizer::new(color);
    let mut bytes = vec![0; music::HOP * 4];
    loop {
        sound
            .read_exact(&mut bytes)
            .map_err(|e| format!("the sound recording stopped: {e}"))?;
        let (samples, _) = bytes.as_chunks::<4>();
        let samples: Vec<f32> = samples.iter().map(|b| f32::from_le_bytes(*b)).collect();
        keyboard
            .show_lights(&visualizer.update(&samples))
            .map_err(|e| e.to_string())?;
    }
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

fn stored_entry(keyboard: &Keyboard<File>, key: Key) -> Result<Entry, String> {
    let table = keyboard.key_table(key.layer).map_err(|e| e.to_string())?;
    Ok(keyboard::entry(&table, key))
}

/// Refuses to change a key that is in a pair, because its partner would stay behind.
fn check_unpaired(keyboard: &Keyboard<File>, name: &str, key: Key) -> Result<(), String> {
    match keys::paired(stored_entry(keyboard, key)?) {
        Some(_) => Err(format!("{name} is in a pair; first use: unpair {name}")),
        None => Ok(()),
    }
}

fn pair(first: &str, second: &str, mode: &str) -> Result<(), String> {
    let (key1, key2) = (Key::parse(first)?, Key::parse(second)?);
    let new = keys::pair(key1, key2, mode)?;
    let keyboard = open_keyboard()?;
    // The mode of an existing pair can change, but a key cannot be in two pairs.
    if keys::paired(stored_entry(&keyboard, key1)?) != keys::paired(new) {
        check_unpaired(&keyboard, first, key1)?;
        check_unpaired(&keyboard, second, key2)?;
    }
    keyboard
        .set_keys(Layer::Base, [(key1, new), (key2, new)])
        .map_err(|e| e.to_string())?;
    println!("{}, confirmed", keys::describe(new));
    Ok(())
}

fn unpair(name: &str) -> Result<(), String> {
    let key = Key::parse(name)?;
    let keyboard = open_keyboard()?;
    let usages =
        keys::paired(stored_entry(&keyboard, key)?).ok_or(format!("{name} is not in a pair"))?;
    let [first, second] = usages.map(|usage| keys::name(usage).ok_or("the pair is not valid"));
    let (first, second) = (first?, second?);
    let defaults = [Key::parse(first)?, Key::parse(second)?].map(|key| (key, key.base_default()));
    keyboard
        .set_keys(Layer::Base, defaults)
        .map_err(|e| e.to_string())?;
    println!("{first} and {second} are back to normal, confirmed");
    Ok(())
}

fn remap(name: &str, action: &str) -> Result<(), String> {
    let key = Key::parse(name)?;
    let chosen = match action {
        "default" => None,
        action => Some(keys::parse_action(action)?),
    };
    if key.layer == Layer::Fn && chosen.is_some_and(keys::is_base_only) {
        return Err("tap, hold and toggle do not work together with Fn".into());
    }
    let keyboard = open_keyboard()?;
    check_unpaired(&keyboard, name, key)?;
    let new = match chosen {
        Some(entry) => entry,
        None => keyboard.default_entry(key).map_err(|e| e.to_string())?,
    };
    if let Some(slot) = keys::macro_slot(new) {
        let space = macro_space(&keyboard)?;
        let (_, stored) = keyboard.macros(space).map_err(|e| e.to_string())?;
        if !stored.iter().any(|(s, _)| *s == usize::from(slot)) {
            return Err(format!("macro {} is empty", slot + 1));
        }
    }
    let previous = keyboard.set_key(key, new).map_err(|e| e.to_string())?;
    let (from, to) = (keys::describe(previous), keys::describe(new));
    println!("{name}: {from} -> {to}, confirmed");
    Ok(())
}
