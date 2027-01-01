//! Typed reads from an open control interface.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::time::Duration;

use crate::hidraw::{Link, transact};
use crate::keys::{self, Entry, Key, Layer};
use crate::lighting::Lighting;
use crate::macros;
use crate::protocol::{
    CHUNK_LEN, DeviceInfo, FRAME_LEN, Live, Read, SCREEN_CHUNK_LEN, SCREEN_RESPONSE, Write,
    live_request, payload, request, screen_packet, write_request,
};
use crate::settings::Setting;

const READ_TIMEOUT: Duration = Duration::from_millis(500);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
/// Storing a picture can be slow, so this is longer than the official driver's 2 seconds.
const SCREEN_TIMEOUT: Duration = Duration::from_secs(5);
const MACRO_INDEX_LEN: usize = 400;
const KEY_TABLE_LEN: usize = 512;
const SETTINGS_LEN: usize = 56;
const COLORS_LEN: usize = 512;
/// Positions a light can have.
pub const LIGHTS: usize = 128;

/// The slot and stored form of each macro, in slot order.
pub type Macros = Vec<(usize, Vec<u8>)>;

pub struct Keyboard<D>(pub D);

/// Everything the keyboard stores that the user can change, except screen images.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub settings: Vec<u8>,
    pub keys: Vec<u8>,
    pub fn_keys: Vec<u8>,
    pub lighting: Lighting,
    pub key_colors: Vec<u8>,
    pub macro_index: Vec<u8>,
    /// Slot number and stored block, header included.
    pub macros: Macros,
}

impl<D: AsFd> Keyboard<D> {
    pub fn device_info(&self) -> io::Result<(DeviceInfo, Vec<u8>)> {
        let raw = self.read(Read::DeviceInfo, 0, DeviceInfo::LEN)?;
        let info = DeviceInfo::parse(raw.as_slice().try_into().map_err(io::Error::other)?);
        if info.vendor_id != 0x0C45 {
            return Err(invalid(format!(
                "reply names vendor {:04x}, not 0c45",
                info.vendor_id
            )));
        }
        Ok((info, raw))
    }

    /// Reads the whole configuration. `macro_space` comes from the device info.
    pub fn backup(&self, macro_space: u16) -> io::Result<Backup> {
        let mut backup = self.backup_without_macros()?;
        (backup.macro_index, backup.macros) = self.macros(macro_space)?;
        Ok(backup)
    }

    fn backup_without_macros(&self) -> io::Result<Backup> {
        Ok(Backup {
            settings: self.settings()?,
            keys: self.key_table(Layer::Base)?,
            fn_keys: self.key_table(Layer::Fn)?,
            lighting: self.lighting()?,
            key_colors: self.key_colors()?,
            macro_index: Vec::new(),
            macros: Vec::new(),
        })
    }

    /// Like `backup`, but leaves out the macros if they are damaged, and returns whether
    /// they are.
    pub fn read_all(&self, macro_space: u16) -> io::Result<(Backup, bool)> {
        let mut current = self.backup_without_macros()?;
        match self.macros(macro_space) {
            Ok(macros) => (current.macro_index, current.macros) = macros,
            Err(e) if e.kind() == io::ErrorKind::InvalidData => return Ok((current, true)),
            Err(e) => return Err(e),
        }
        Ok((current, false))
    }

    /// Regions where the keyboard differs from `saved`. Damaged macros count as different,
    /// so that restoring a backup can repair them.
    pub fn differences(&self, saved: &Backup, macro_space: u16) -> io::Result<Vec<Write>> {
        Ok(saved.differences(&self.read_all(macro_space)?.0))
    }

    /// Reads the macro index, and the stored form of each macro with its slot.
    /// `space` comes from the device info.
    pub fn macros(&self, space: u16) -> io::Result<(Vec<u8>, Macros)> {
        let index = self.read(Read::Macros, 0, MACRO_INDEX_LEN)?;
        let mut macros = Vec::new();
        for (slot, entry) in index.as_chunks::<4>().0.iter().enumerate() {
            let address = u32::from_le_bytes(*entry);
            if address != 0 {
                macros.push((slot, self.read_macro(slot, address, space)?));
            }
        }
        Ok((index, macros))
    }

    /// Stores a macro, or deletes it if `new` is `None`, and confirms what is stored.
    ///
    /// This rewrites all macros, so an interruption can damage the others. A backup is at
    /// `rescue` until the change is confirmed.
    pub fn set_macro(&self, slot: usize, new: Option<Vec<u8>>, rescue: &Path) -> io::Result<()> {
        let repair = format!("run: ak820 restore '{}'", rescue.display());
        if fs::exists(rescue)? {
            return Err(invalid(format!(
                "an earlier macro change did not finish; first {repair}"
            )));
        }
        let (info, raw_info) = self.device_info()?;
        let space = info.macro_space;
        let current = self.backup(space)?;
        if new.is_none()
            && let Some(key) = current.keys_running(slot).next()
        {
            return Err(invalid(format!(
                "{key} runs this macro; first use: key {key} default"
            )));
        }
        let mut wanted = current.macros.clone();
        wanted.retain(|(s, _)| *s != slot);
        wanted.extend(new.map(|stored| (slot, stored)));
        wanted.sort_unstable();
        if wanted == current.macros {
            return Ok(());
        }
        let mut index = vec![0; MACRO_INDEX_LEN];
        let mut blocks = Vec::new();
        for (slot, stored) in &wanted {
            let address = (MACRO_INDEX_LEN + blocks.len()) as u32;
            index[slot * 4..][..4].copy_from_slice(&address.to_le_bytes());
            blocks.extend_from_slice(stored);
        }
        let needed = MACRO_INDEX_LEN + blocks.len();
        if needed > space.into() {
            return Err(invalid(format!(
                "the macros need {needed} bytes, but the keyboard has {space}; nothing written"
            )));
        }
        current.save(&info, &raw_info, rescue).map_err(|e| {
            let _ = fs::remove_file(rescue); // may be half written
            let path = rescue.display();
            io::Error::new(
                e.kind(),
                format!("cannot write {path}: {e}; nothing changed"),
            )
        })?;
        self.write_macros(&index, &blocks)
            .and_then(|()| match self.macros(space)?.1 == wanted {
                true => Ok(()),
                false => Err(invalid("the macros are not stored as intended".into())),
            })
            .map_err(|e| {
                let message = format!("{e}\nYour macros may be damaged. To repair them, {repair}");
                io::Error::new(e.kind(), message)
            })?;
        fs::remove_file(rescue)
    }

    fn write_macros(&self, index: &[u8], blocks: &[u8]) -> io::Result<()> {
        // As in the official driver, only the data after the index is marked as last.
        self.write(Write::Macros, 0, index, false)?;
        self.write(Write::Macros, MACRO_INDEX_LEN as u16, blocks, true)
    }

    fn read_macro(&self, slot: usize, address: u32, space: u16) -> io::Result<Vec<u8>> {
        let outside = || {
            invalid(format!(
                "macro {} is damaged (address {address:#x}); restore a backup",
                slot + 1
            ))
        };
        let start = u16::try_from(address).map_err(|_| outside())?;
        let available = usize::from(space).saturating_sub(start.into());
        if usize::from(start) < MACRO_INDEX_LEN || available < 4 {
            return Err(outside());
        }
        let mut block = self.read(Read::Macros, start, macros::HEADER_LEN)?;
        let events = macros::event_count([block[0], block[1], block[2], block[3]]);
        if 4 + events * 4 > available {
            return Err(outside());
        }
        block.extend(self.read(Read::Macros, start + 4, events * 4)?);
        Ok(block)
    }

    fn read(&self, command: Read, address: u16, len: usize) -> io::Result<Vec<u8>> {
        let mut data = Vec::with_capacity(len);
        while data.len() < len {
            let chunk = (len - data.len()).min(CHUNK_LEN);
            let at = address + data.len() as u16;
            let last = data.len() + chunk == len;
            let frame = request(command, at, chunk as u8, last);
            let context = |e: io::Error| {
                io::Error::new(e.kind(), format!("reading {command:?} at {at:#x}: {e}"))
            };
            let response =
                transact(&self.0, &frame, command as u8, READ_TIMEOUT).map_err(context)?;
            let part = payload(&frame, &response).ok_or_else(|| {
                let header = &response[..response.len().min(8)];
                context(invalid(format!("unexpected reply header {header:02x?}")))
            })?;
            data.extend_from_slice(part);
        }
        Ok(data)
    }

    pub fn lighting(&self) -> io::Result<Lighting> {
        let raw = self.read(Read::Lighting, 0, 16)?;
        let bytes: [u8; 16] = raw.try_into().map_err(|_| invalid("bad length".into()))?;
        Ok(bytes.into())
    }

    /// Writes the lighting and confirms it by reading it back.
    pub fn set_lighting(&self, lighting: &Lighting) -> io::Result<()> {
        self.write(Write::Lighting, 0, lighting.as_bytes(), true)?;
        let stored = self.lighting()?;
        if !stored.looks_like(lighting) {
            return Err(invalid(format!(
                "the keyboard accepted the change but now reports: {stored}"
            )));
        }
        Ok(())
    }

    /// Four bytes per light, indexed by key position: the position again, then R, G, B.
    pub fn key_colors(&self) -> io::Result<Vec<u8>> {
        self.read(Read::KeyColors, 0, COLORS_LEN)
    }

    /// Gives every light in `positions` the same color, and confirms what is stored.
    /// The colors only show while the custom effect is selected.
    pub fn set_key_colors(&self, positions: &[usize], color: [u8; 3]) -> io::Result<()> {
        self.change_key_colors(|colors| {
            for &position in positions {
                colors[position * 4 + 1..][..3].copy_from_slice(&color);
            }
        })
    }

    /// Puts back what `key_colors` returned before.
    pub fn put_back_key_colors(&self, before: &[u8]) -> io::Result<()> {
        self.change_key_colors(|colors| {
            let lights = before.as_chunks::<4>().0;
            for (light, before) in colors.as_chunks_mut::<4>().0.iter_mut().zip(lights) {
                light[1..].copy_from_slice(&before[1..]);
            }
        })
    }

    fn change_key_colors(&self, change: impl FnOnce(&mut [u8])) -> io::Result<()> {
        let current = self.key_colors()?;
        let mut wanted = current.clone();
        change(&mut wanted);
        if wanted == current {
            return Ok(());
        }
        // A keyboard that never had colors stores no positions. The last entry holds a
        // marker instead of a light, so it is written back as it was read.
        let lights = wanted.as_chunks_mut::<4>().0;
        let count = lights.len() - 1;
        for (position, light) in lights[..count].iter_mut().enumerate() {
            light[0] = position as u8;
        }
        self.write(Write::KeyColors, 0, &wanted, true)?;
        let stored = self.key_colors()?;
        let colors = |table: &[u8]| -> Vec<[u8; 3]> {
            let lights = &table.as_chunks::<4>().0[..count];
            lights.iter().map(|&[_, r, g, b]| [r, g, b]).collect()
        };
        if colors(&stored) != colors(&wanted) {
            return Err(invalid(
                "the key colors are not stored as intended; restore a backup".into(),
            ));
        }
        Ok(())
    }

    pub fn settings(&self) -> io::Result<Vec<u8>> {
        self.read(Read::Settings, 0, SETTINGS_LEN)
    }

    /// Changes one setting and confirms that all settings are stored as intended.
    /// Returns the previous value.
    pub fn set_setting(&self, setting: Setting, value: u8) -> io::Result<u8> {
        let mut settings = self.settings()?;
        let previous = std::mem::replace(&mut settings[setting.offset()], value);
        if previous == value {
            return Ok(previous);
        }
        self.write(Write::Settings, 0, &settings, true)?;
        if self.settings()? != settings {
            return Err(invalid(
                "the settings are not stored as intended; restore a backup".into(),
            ));
        }
        Ok(previous)
    }

    pub fn key_table(&self, layer: Layer) -> io::Result<Vec<u8>> {
        let command = match layer {
            Layer::Base => Read::Keys,
            Layer::Fn => Read::FnKeys,
        };
        self.read(command, 0, KEY_TABLE_LEN)
    }

    /// The factory actions on the Fn layer.
    pub fn default_fn_keys(&self) -> io::Result<Vec<u8>> {
        self.read(Read::DefaultFnKeys, 0, KEY_TABLE_LEN)
    }

    /// The factory entry for `key`.
    fn default_entry(&self, key: Key) -> io::Result<Entry> {
        if key.layer == Layer::Base {
            return Ok(key.base_default());
        }
        match entry(&self.default_fn_keys()?, key) {
            [0, 0, 0, 0] => Err(invalid("the keyboard gives no default for this key".into())),
            entry => Ok(entry),
        }
    }

    /// Gives `key` a new action, or its factory action if `new` is `None`.
    /// Returns the previous entry and the new one.
    pub fn remap(&self, key: Key, new: Option<Entry>) -> io::Result<(Entry, Entry)> {
        if key.layer == Layer::Fn && new.is_some_and(keys::is_base_only) {
            return Err(invalid(
                "tap, hold, toggle and pairs do not work together with Fn".into(),
            ));
        }
        check_unpaired(&self.key_table(key.layer)?, key)?;
        let new = match new {
            Some(entry) => entry,
            None => self.default_entry(key)?,
        };
        if let Some(slot) = keys::macro_slot(new) {
            let (_, stored) = self.macros(self.device_info()?.0.macro_space)?;
            if !stored.iter().any(|(s, _)| *s == usize::from(slot)) {
                let number = u16::from(slot) + 1;
                return Err(invalid(format!("macro {number} is empty")));
            }
        }
        Ok((self.set_key(key, new)?, new))
    }

    /// Gives both keys `new`, an entry from `keys::pair`.
    pub fn pair(&self, first: Key, second: Key, new: Entry) -> io::Result<()> {
        let table = self.key_table(Layer::Base)?;
        // The mode of an existing pair can change, but a key cannot be in two pairs.
        if keys::paired(entry(&table, first)) != keys::paired(new) {
            check_unpaired(&table, first)?;
            check_unpaired(&table, second)?;
        }
        self.set_keys(Layer::Base, [(first, new), (second, new)])
            .map(drop)
    }

    /// Puts back `key` and its partner, and returns both.
    pub fn unpair(&self, key: Key) -> io::Result<[Key; 2]> {
        let usages = keys::paired(entry(&self.key_table(key.layer)?, key))
            .ok_or_else(|| invalid(format!("{key} is not in a pair")))?;
        let [first, second] = usages.map(|usage| {
            let name = keys::name(usage).ok_or_else(|| invalid("the pair is not valid".into()))?;
            Key::parse(name).map_err(invalid)
        });
        let pair = [first?, second?];
        self.set_keys(Layer::Base, pair.map(|key| (key, key.base_default())))?;
        Ok(pair)
    }

    /// Changes one key and confirms that the whole layer is stored as intended.
    /// Returns the previous entry.
    fn set_key(&self, key: Key, new: Entry) -> io::Result<Entry> {
        let [previous] = self.set_keys(key.layer, [(key, new)])?;
        Ok(previous)
    }

    /// Changes several keys of `layer` in one write, and confirms the whole layer.
    /// Returns the previous entries.
    fn set_keys<const N: usize>(
        &self,
        layer: Layer,
        changes: [(Key, Entry); N],
    ) -> io::Result<[Entry; N]> {
        let mut table = self.key_table(layer)?;
        let previous = changes.map(|(key, _)| entry(&table, key));
        if previous == changes.map(|(_, new)| new) {
            return Ok(previous);
        }
        for (key, new) in changes {
            table[key.range()].copy_from_slice(&new);
        }
        let command = match layer {
            Layer::Base => Write::Keys,
            Layer::Fn => Write::FnKeys,
        };
        // The keyboard only accepts a whole layer at a time.
        self.write(command, 0, &table, true)?;
        let stored = self.key_table(layer)?;
        let changed = table
            .chunks(4)
            .zip(stored.chunks(4))
            .filter(|(a, b)| a != b);
        match changed.count() {
            0 => Ok(previous),
            count => Err(invalid(format!(
                "{count} keys are not stored as intended; restore a backup"
            ))),
        }
    }

    /// Writes one region of `backup` to the keyboard.
    pub fn restore(&self, region: Write, backup: &Backup) -> io::Result<()> {
        let data = match region {
            Write::Settings => &backup.settings,
            Write::Keys => &backup.keys,
            Write::FnKeys => &backup.fn_keys,
            Write::KeyColors => &backup.key_colors,
            Write::Lighting => {
                return self.write(region, 0, backup.lighting.as_bytes(), true);
            }
            Write::Macros => {
                let blocks = backup.macro_blocks().map_err(invalid)?;
                return self.write_macros(&backup.macro_index, &blocks);
            }
        };
        self.write(region, 0, data, true)
    }

    fn write(&self, command: Write, address: u16, data: &[u8], commit: bool) -> io::Result<()> {
        let count = data.len().div_ceil(CHUNK_LEN);
        for (i, chunk) in data.chunks(CHUNK_LEN).enumerate() {
            let at = address + (i * CHUNK_LEN) as u16;
            let frame = write_request(command, at, chunk, commit && i + 1 == count);
            self.send(&frame).map_err(|e| {
                io::Error::new(e.kind(), format!("writing {command:?} at {at:#x}: {e}"))
            })?;
        }
        Ok(())
    }

    fn send(&self, frame: &[u8; FRAME_LEN]) -> io::Result<()> {
        transact(&self.0, frame, frame[1], WRITE_TIMEOUT).map(drop)
    }

    /// Shows colors for a moment without storing them. `lights` holds the position, red,
    /// green and blue of each light.
    pub fn show_lights(&self, lights: &[u8]) -> io::Result<()> {
        let count = lights.len().div_ceil(CHUNK_LEN);
        for (i, chunk) in lights.chunks(CHUNK_LEN).enumerate() {
            let at = (i * CHUNK_LEN) as u16;
            self.send(&live_request(Live::Lights, at, chunk, i + 1 == count))?;
        }
        Ok(())
    }

    /// The color each light has right now, by position. Changes nothing.
    pub fn lights(&self, link: Link) -> io::Result<Vec<[u8; 3]>> {
        let mut lights = vec![[0; 3]; LIGHTS];
        match link {
            Link::Cable => {
                let asked: Vec<u8> = (0..LIGHTS as u8).flat_map(|at| [at, 0, 0, 0]).collect();
                let answer = self.ask(Live::ReadLights, &asked)?;
                for (light, [_, rgb @ ..]) in lights.iter_mut().zip(answer.as_chunks::<4>().0) {
                    *light = *rgb;
                }
            }
            Link::Receiver => {
                let positions: Vec<u8> = keys::lights().map(|(_, at)| at as u8).collect();
                let asked: Vec<u8> = positions.iter().flat_map(|&at| [at, 0]).collect();
                let answer = self.ask(Live::ReadLightsWireless, &asked)?;
                for (at, color) in positions.into_iter().zip(answer.as_chunks::<2>().0) {
                    // Five bits of red, six of green, five of blue.
                    let color = u16::from_be_bytes(*color);
                    lights[usize::from(at)] =
                        [color >> 8 & 0xF8, color >> 3 & 0xFC, color << 3 & 0xF8].map(|c| c as u8);
                }
            }
        }
        Ok(lights)
    }

    /// Sends `data` and returns the answer, which has the same length.
    fn ask(&self, command: Live, data: &[u8]) -> io::Result<Vec<u8>> {
        let mut answer = Vec::with_capacity(data.len());
        let count = data.len().div_ceil(CHUNK_LEN);
        for (i, chunk) in data.chunks(CHUNK_LEN).enumerate() {
            let frame = live_request(command, (i * CHUNK_LEN) as u16, chunk, i + 1 == count);
            let response = transact(&self.0, &frame, command as u8, READ_TIMEOUT)?;
            let part = payload(&frame, &response)
                .ok_or_else(|| invalid("unexpected answer about the lights".into()))?;
            answer.extend_from_slice(part);
        }
        Ok(answer)
    }

    /// Sets the clock on the screen. `time` is the year without the century, month, day,
    /// hour, minute, second, and weekday counted from Sunday as 0.
    pub fn set_clock(&self, time: [u8; 7]) -> io::Result<()> {
        let mut data = [0; 24];
        data[..3].copy_from_slice(&[0x5A, 1, 0x5A]);
        data[3..10].copy_from_slice(&time);
        self.send(&live_request(Live::Clock, 0, &data, true))
    }
}

/// Replaces the picture on the screen. `device` is the screen's own interface.
/// Calls `progress` with the packets sent and the total.
pub fn send_picture(
    device: impl AsFd,
    data: &[u8],
    mut progress: impl FnMut(u16, u16),
) -> io::Result<()> {
    let count = u16::try_from(data.len().div_ceil(SCREEN_CHUNK_LEN)).map_err(io::Error::other)?;
    for (index, chunk) in (0..count).zip(data.chunks(SCREEN_CHUNK_LEN)) {
        let packet = screen_packet(index, count, chunk);
        transact(&device, &packet, SCREEN_RESPONSE, SCREEN_TIMEOUT)?;
        progress(index + 1, count);
    }
    Ok(())
}

/// Refuses a key that is in a pair, because its partner would stay behind.
fn check_unpaired(table: &[u8], key: Key) -> io::Result<()> {
    match keys::paired(entry(table, key)) {
        Some(_) => Err(invalid(format!(
            "{key} is in a pair; first use: unpair {key}"
        ))),
        None => Ok(()),
    }
}

impl Backup {
    /// Saves to a new file.
    pub fn save(&self, info: &DeviceInfo, raw_info: &[u8], path: &Path) -> io::Result<()> {
        // Macros can contain typed passwords, so only the owner may read the file.
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(self.to_text(info, raw_info).as_bytes())?;
        file.sync_all()
    }

    /// The action stored for `key`.
    pub fn entry(&self, key: Key) -> Entry {
        match key.layer {
            Layer::Base => entry(&self.keys, key),
            Layer::Fn => entry(&self.fn_keys, key),
        }
    }

    /// The keys that run the macro in `slot`.
    pub fn keys_running(&self, slot: usize) -> impl Iterator<Item = Key> {
        [Layer::Base, Layer::Fn]
            .into_iter()
            .flat_map(keys::on_layer)
            .filter(move |key| {
                keys::macro_slot(self.entry(*key)).is_some_and(|s| usize::from(s) == slot)
            })
    }

    /// One `name hex` line per region.
    fn to_text(&self, info: &DeviceInfo, raw_info: &[u8]) -> String {
        let mut text = format!("ak820-backup 1\nfirmware {}\n", info.firmware);
        let mut line = |name: &str, data: &[u8]| {
            text.push_str(name);
            text.push(' ');
            for byte in data {
                write!(text, "{byte:02x}").expect("writing to a String cannot fail");
            }
            text.push('\n');
        };
        line("device-info", raw_info);
        line("settings", &self.settings);
        line("keys", &self.keys);
        line("fn-keys", &self.fn_keys);
        line("lighting", self.lighting.as_bytes());
        line("key-colors", &self.key_colors);
        line("macro-index", &self.macro_index);
        for (slot, data) in &self.macros {
            line(&format!("macro-{slot}"), data);
        }
        text
    }

    /// Parses and fully checks a saved backup. Also returns its firmware version.
    pub fn from_text(text: &str) -> Result<(String, Self), String> {
        let mut lines = text.lines();
        if lines.next() != Some("ak820-backup 1") {
            return Err("not an ak820 backup, or made by a newer version".into());
        }
        let mut fields = HashMap::new();
        for line in lines {
            let (name, value) = line.split_once(' ').ok_or("malformed line")?;
            if fields.insert(name, value).is_some() {
                return Err(format!("{name} appears twice"));
            }
        }
        let mut take = |name: &str| fields.remove(name).ok_or(format!("{name} is missing"));
        let firmware = take("firmware")?.to_owned();
        let mut region = |name: &str, len: usize| {
            let data = parse_hex(take(name)?).ok_or(format!("{name} is not valid hex"))?;
            if data.len() != len {
                return Err(format!("{name} has {} bytes, not {len}", data.len()));
            }
            Ok(data)
        };
        region("device-info", DeviceInfo::LEN)?;
        let lighting: [u8; 16] = region("lighting", 16)?
            .try_into()
            .map_err(|_| "lighting has the wrong length")?;
        let mut backup = Self {
            settings: region("settings", SETTINGS_LEN)?,
            keys: region("keys", 512)?,
            fn_keys: region("fn-keys", 512)?,
            lighting: lighting.into(),
            key_colors: region("key-colors", COLORS_LEN)?,
            macro_index: region("macro-index", MACRO_INDEX_LEN)?,
            macros: Vec::new(),
        };
        for slot in 0..MACRO_INDEX_LEN / 4 {
            if let Some(value) = fields.remove(format!("macro-{slot}").as_str()) {
                let data = parse_hex(value).ok_or(format!("macro-{slot} is not valid hex"))?;
                backup.macros.push((slot, data));
            }
        }
        if let Some(name) = fields.keys().next() {
            return Err(format!("unknown entry {name}"));
        }
        backup.macro_blocks()?;
        Ok((firmware, backup))
    }

    /// Regions whose contents differ from `other`.
    fn differences(&self, other: &Self) -> Vec<Write> {
        [
            (Write::Settings, self.settings != other.settings),
            (Write::Keys, self.keys != other.keys),
            (Write::FnKeys, self.fn_keys != other.fn_keys),
            (Write::Lighting, self.lighting != other.lighting),
            (Write::KeyColors, self.key_colors != other.key_colors),
            (
                Write::Macros,
                (&self.macro_index, &self.macros) != (&other.macro_index, &other.macros),
            ),
        ]
        .into_iter()
        .filter_map(|(region, differs)| differs.then_some(region))
        .collect()
    }

    /// Macro memory after the index, with each block at the address the index gives it.
    fn macro_blocks(&self) -> Result<Vec<u8>, String> {
        let mut macros = self.macros.iter();
        let mut memory = Vec::new();
        for (slot, entry) in self.macro_index.as_chunks::<4>().0.iter().enumerate() {
            let address = u32::from_le_bytes(*entry) as usize;
            if address == 0 {
                continue;
            }
            let bad = || format!("macro {slot} does not match the macro index");
            let (_, block) = macros.next().filter(|(s, _)| *s == slot).ok_or_else(bad)?;
            let events = macros::event_count(*block.first_chunk().ok_or_else(bad)?);
            let start = address.checked_sub(MACRO_INDEX_LEN).ok_or_else(bad)?;
            if block.len() != 4 + events * 4 || address + block.len() > usize::from(u16::MAX) {
                return Err(bad());
            }
            let end = start + block.len();
            memory.resize(memory.len().max(end), 0);
            memory[start..end].copy_from_slice(block);
        }
        if macros.next().is_some() {
            return Err("the backup has a macro that its index does not list".into());
        }
        Ok(memory)
    }

    /// Bytes of macro memory this backup needs.
    pub fn macro_space_needed(&self) -> Result<usize, String> {
        Ok(MACRO_INDEX_LEN + self.macro_blocks()?.len())
    }
}

pub fn entry(table: &[u8], key: Key) -> Entry {
    let mut entry = [0; 4];
    entry.copy_from_slice(&table[key.range()]);
    entry
}

fn parse_hex(text: &str) -> Option<Vec<u8>> {
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    let digit = |b: u8| char::from(b).to_digit(16).map(|d| d as u8);
    pairs
        .iter()
        .map(|[high, low]| Some(digit(*high)? << 4 | digit(*low)?))
        .collect()
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lighting::Change;
    use crate::protocol::tests::captured_device_info;
    use std::os::unix::net::UnixDatagram;
    use std::thread;

    /// A fake keyboard's stored regions, indexed by the low digit of the command.
    type Memory = [Vec<u8>; 7];

    fn memory() -> Memory {
        let region = |len: usize, seed: u8| (0..len).map(|i| i as u8 ^ seed).collect();
        let mut macros = vec![0; 3072];
        macros[8..12].copy_from_slice(&400u32.to_le_bytes()); // slot 2
        macros[400..402].copy_from_slice(&40u16.to_le_bytes()); // 20 events need two frames
        for (i, byte) in macros[404..484].iter_mut().enumerate() {
            *byte = i as u8 + 1;
        }
        let mut lighting = vec![0; 16];
        lighting[..12].copy_from_slice(&[11, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 1, 6, 3, 0]);
        [
            captured_device_info()[8..56].to_vec(),
            region(56, 1),
            region(512, 2),
            lighting,
            region(512, 4),
            macros,
            region(512, 6),
        ]
    }

    /// Runs `test` against a fake keyboard. `tamper` can change each reply.
    /// Returns the result, every request sent, and the final memory.
    fn with_fake<T>(
        mut memory: Memory,
        tamper: fn(&mut [u8]),
        test: impl FnOnce(&Keyboard<UnixDatagram>) -> T,
    ) -> (T, Vec<Vec<u8>>, Memory) {
        let (host, device) = UnixDatagram::pair().unwrap();
        let fake = thread::spawn(move || {
            let mut requests = Vec::new();
            let mut buffer = [0; 128];
            while let Ok(len @ 1..) = device.recv(&mut buffer) {
                let request = buffer[1..len].to_vec();
                let mut reply = vec![0; 64];
                reply[0] = 0x55;
                reply[1..5].copy_from_slice(&request[1..5]);
                let count = usize::from(request[2]);
                let at = usize::from(u16::from_le_bytes([request[3], request[4]]));
                let mut defaults = vec![0xD0; 512];
                let region = match request[1] {
                    0x1C | 0x33 | 0x3B => &mut defaults,
                    command => &mut memory[usize::from(command & 0xF)],
                };
                let stored = &mut region[at..at + count];
                match request[1] >> 4 {
                    1 => reply[8..8 + count].copy_from_slice(stored),
                    2 => stored.copy_from_slice(&request[8..8 + count]),
                    3 => {
                        // Not stored. Every byte of the answer is different.
                        for (i, byte) in reply[8..8 + count].iter_mut().enumerate() {
                            *byte = request[8 + i] + i as u8;
                        }
                    }
                    _ => panic!("unexpected command {:#x}", request[1]),
                }
                tamper(&mut reply);
                requests.push(request);
                if device.send(&reply).is_err() {
                    break;
                }
            }
            (requests, memory)
        });
        let keyboard = Keyboard(host);
        let result = test(&keyboard);
        keyboard.0.send(&[]).unwrap(); // ends the fake's loop
        let (requests, memory) = fake.join().unwrap();
        (result, requests, memory)
    }

    fn backup_of(memory: Memory) -> Backup {
        with_fake(memory, |_| {}, |keyboard| keyboard.backup(3072).unwrap()).0
    }

    fn text_of(memory: Memory) -> String {
        let info = DeviceInfo::parse(memory[0].as_slice().try_into().unwrap());
        let raw = memory[0].clone();
        backup_of(memory).to_text(&info, &raw)
    }

    #[test]
    fn backs_up_every_region_using_only_read_commands() {
        let (backup, requests, _) =
            with_fake(memory(), |_| {}, |keyboard| keyboard.backup(3072).unwrap());
        let [_, settings, keys, lighting, key_colors, macros, fn_keys] = memory();
        assert_eq!(backup.settings, settings);
        assert_eq!(backup.keys, keys);
        assert_eq!(backup.fn_keys, fn_keys);
        let lighting: [u8; 16] = lighting.try_into().unwrap();
        assert_eq!(backup.lighting, lighting.into());
        assert_eq!(backup.key_colors, key_colors);
        assert_eq!(backup.macros, [(2, macros[400..484].to_vec())]);
        assert!(requests.iter().all(|r| (0x10..=0x16).contains(&r[1])));

        let keys: Vec<_> = requests.iter().filter(|r| r[1] == 0x12).collect();
        assert_eq!(keys.len(), 10);
        assert_eq!(keys[9][2..7], [8, 0xF8, 0x01, 0, 1]);
        assert!(keys[..9].iter().all(|r| r[2] == 56 && r[6] == 0));
    }

    #[test]
    fn reads_the_lights_through_the_cable() {
        let (lights, requests, after) =
            with_fake(memory(), |_| {}, |keyboard| keyboard.lights(Link::Cable));
        let lights = lights.unwrap();
        assert_eq!(after, memory());
        assert_eq!(lights.len(), LIGHTS);
        assert_eq!(lights[..2], [[1, 2, 3], [5, 6, 7]]);
        assert_eq!(
            lights[15],
            [5, 6, 7],
            "the second light of the second frame"
        );
        assert_eq!(requests.len(), 10);
        assert_eq!(requests[9][..8], [0xAA, 0x33, 8, 0xF8, 0x01, 0, 1, 0]);
        assert_eq!(requests[9][8..16], [126, 0, 0, 0, 127, 0, 0, 0]);
    }

    #[test]
    fn reads_the_lights_through_the_receiver() {
        // The receiver reports the battery level in every answer.
        let (lights, requests, _) = with_fake(
            memory(),
            |reply| reply[5] = 80,
            |keyboard| keyboard.lights(Link::Receiver),
        );
        let (_, second) = keys::lights().nth(1).unwrap();
        assert_eq!(requests[0][..2], [0xAA, 0x3B]);
        assert_eq!(requests[0][10..12], [second as u8, 0]);
        // The answer to the second light is its position plus 2, and then 3.
        let high = second as u8 + 2;
        assert_eq!(
            lights.unwrap()[second],
            [high & 0xF8, high << 5, 0x18],
            "red, green and blue"
        );
    }

    #[test]
    fn shows_lights_and_sets_the_clock_without_storing() {
        let lights: Vec<u8> = (0..60).collect();
        let (_, requests, after) = with_fake(
            memory(),
            |_| {},
            |keyboard| {
                keyboard.show_lights(&lights).unwrap();
                keyboard.set_clock([27, 1, 2, 23, 59, 58, 6]).unwrap();
            },
        );
        assert_eq!(after, memory());
        let headers: Vec<_> = requests.iter().map(|r| &r[..8]).collect();
        assert_eq!(
            headers,
            [
                [0xAA, 0x32, 56, 0, 0, 0, 0, 0],
                [0xAA, 0x32, 4, 56, 0, 0, 1, 0],
                [0xAA, 0x34, 24, 0, 0, 0, 1, 0],
            ]
        );
        assert_eq!([&requests[0][8..], &requests[1][8..12]].concat(), lights);
        let clock = [0x5A, 1, 0x5A, 27, 1, 2, 23, 59, 58, 6, 0];
        assert_eq!(requests[2][8..19], clock);
    }

    #[test]
    fn sends_a_picture_in_numbered_packets() {
        let (host, device) = UnixDatagram::pair().unwrap();
        for _ in 0..2 {
            device.send(&[0x55, 0x41]).unwrap();
        }
        let mut seen = Vec::new();
        send_picture(&host, &[7; 4097], |sent, count| seen.push((sent, count))).unwrap();
        assert_eq!(seen, [(1, 2), (2, 2)]);
        let mut packet = [0; 8192];
        assert_eq!(device.recv(&mut packet).unwrap(), 4105);
        assert_eq!(packet[1..9], [0xAA, 0x50, 0, 0, 2, 0, 0x50, 6]);
        assert_eq!(packet[9..4105], [7; 4096]);
        assert_eq!(device.recv(&mut packet).unwrap(), 4105);
        assert_eq!(packet[1..9], [0xAA, 0x50, 1, 0, 2, 0, 0x50, 6]);
        assert_eq!(packet[9..12], [7, 0, 0]);
    }

    /// A path for one test's rescue file, removed when dropped.
    struct Rescue(std::path::PathBuf);

    impl Rescue {
        fn new(test: &str) -> Self {
            let name = format!("ak820-{test}-{}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }
    }

    impl Drop for Rescue {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn an_interrupted_macro_change_can_be_repaired() {
        let rescue = Rescue::new("interrupted");
        let long = macros::parse(&["text:a longer macro than before"]).unwrap();
        let change = |keyboard: &Keyboard<UnixDatagram>| {
            keyboard.set_macro(0, Some(long.clone()), &rescue.0)
        };
        // The connection fails once the index is stored but the macros are not.
        let (result, _, after) = with_fake(
            memory(),
            |reply| {
                if reply[1] == 0x25 && reply[3..5] == [0x90, 1] {
                    reply[1] = 0;
                }
            },
            change,
        );
        let message = result.unwrap_err().to_string();
        assert!(message.contains("ak820 restore"), "{message}");

        // Another change would make the loss permanent, so it is refused.
        let (again, requests, mut damaged) = with_fake(after, |_| {}, change);
        assert!(again.is_err() && requests.is_empty());

        let text = fs::read_to_string(&rescue.0).unwrap();
        let (_, saved) = Backup::from_text(&text).unwrap();
        damaged[5][..4].copy_from_slice(&100u32.to_le_bytes()); // no longer readable
        let (_, _, repaired) = with_fake(
            damaged,
            |_| {},
            |keyboard| {
                assert!(keyboard.backup(3072).is_err());
                let regions = keyboard.differences(&saved, 3072).unwrap();
                assert_eq!(regions, [Write::Macros]);
                keyboard.restore(Write::Macros, &saved).unwrap();
                assert!(keyboard.differences(&saved, 3072).unwrap().is_empty());
            },
        );
        assert_eq!(backup_of(repaired), backup_of(memory()));
    }

    #[test]
    fn keeps_macros_that_keys_run() {
        let rescue = Rescue::new("in-use");
        for (region, name) in [(2, "home"), (6, "fn+home")] {
            let mut memory = memory();
            memory[region][416..420].copy_from_slice(&[6, 2, 0, 0]);
            let (result, requests, _) = with_fake(
                memory,
                |_| {},
                |keyboard| keyboard.set_macro(2, None, &rescue.0),
            );
            let message = result.unwrap_err().to_string();
            assert!(message.starts_with(&format!("{name} runs")), "{message}");
            assert!(requests.iter().all(|r| r[1] >> 4 == 1));
        }
    }

    #[test]
    fn setting_a_macro_keeps_the_others() {
        let rescue = Rescue::new("keeps");
        let old = memory()[5][400..484].to_vec();
        let new = macros::parse(&["ctrl+c"]).unwrap();
        for slot in [0, 99] {
            let (_, _, after) = with_fake(
                memory(),
                |_| {},
                |keyboard| {
                    keyboard
                        .set_macro(slot, Some(new.clone()), &rescue.0)
                        .unwrap()
                },
            );
            assert!(!rescue.0.exists());
            let mut expected = [(2, old.clone()), (slot, new.clone())];
            expected.sort();
            assert_eq!(backup_of(after).macros, expected);
        }
    }

    #[test]
    fn deletes_and_replaces_macros() {
        let rescue = Rescue::new("deletes");
        let new = macros::parse(&["a"]).unwrap();
        let (_, _, after) = with_fake(
            memory(),
            |_| {},
            |keyboard| keyboard.set_macro(2, Some(new.clone()), &rescue.0).unwrap(),
        );
        assert_eq!(backup_of(after.clone()).macros, [(2, new)]);
        let (_, requests, after) = with_fake(
            after,
            |_| {},
            |keyboard| keyboard.set_macro(2, None, &rescue.0).unwrap(),
        );
        assert_eq!(after[5][..400], [0; 400]);
        assert!(requests.iter().all(|r| r[1] >> 4 == 1 || r[1] == 0x25));
    }

    #[test]
    fn refuses_macros_that_do_not_fit() {
        let rescue = Rescue::new("fit");
        // 400 for the index, 84 for the macro already there, 4 for the header.
        for (events, fits) in [((3072 - 488) / 4, true), ((3072 - 488) / 4 + 1, false)] {
            let mut large = vec![0; 4 + events * 4];
            large[..2].copy_from_slice(&(events as u16 * 2).to_le_bytes());
            let (result, requests, _) = with_fake(
                memory(),
                |_| {},
                |keyboard| keyboard.set_macro(0, Some(large), &rescue.0),
            );
            assert_eq!(result.is_ok(), fits);
            assert_eq!(requests.iter().any(|r| r[1] == 0x25), fits);
        }
    }

    #[test]
    fn rejects_macros_outside_memory() {
        for (address, header) in [(0xFFFF_FFFF, 0), (100, 0), (3070, 0), (3000, 0xFFFF)] {
            let mut memory = memory();
            memory[5] = vec![0; 3072];
            memory[5][..4].copy_from_slice(&u32::to_le_bytes(address));
            if header != 0 {
                memory[5][3000..3002].copy_from_slice(&u16::to_le_bytes(header));
            }
            let (result, ..) = with_fake(memory, |_| {}, |keyboard| keyboard.backup(3072));
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        }
    }

    #[test]
    fn stops_at_the_first_reply_for_another_address() {
        let (result, requests, _) = with_fake(
            memory(),
            |reply| {
                if reply[1] == 0x12 {
                    reply[3] = 0;
                }
            },
            |keyboard| keyboard.backup(3072),
        );
        let message = result.unwrap_err().to_string();
        assert!(message.starts_with("reading Keys at 0x38"), "{message}");
        assert_eq!(requests.len(), 3);
    }

    fn dimmed(keyboard: &Keyboard<UnixDatagram>) -> Lighting {
        let change = Change::parse(&["--brightness", "2"]).unwrap();
        keyboard.lighting().unwrap().with(&change).unwrap()
    }

    #[test]
    fn lighting_is_written_once_and_read_back() {
        let (_, requests, after) = with_fake(
            memory(),
            |_| {},
            |keyboard| keyboard.set_lighting(&dimmed(keyboard)).unwrap(),
        );
        let commands: Vec<_> = requests.iter().map(|r| r[1]).collect();
        assert_eq!(commands, [0x13, 0x23, 0x13]);
        assert_eq!(requests[1][..8], [0xAA, 0x23, 16, 0, 0, 0, 1, 0]);
        let written = [
            11, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 1, 3, 3, 0, 0, 0, 0xAA, 0x55,
        ];
        assert_eq!(requests[1][8..24], written);
        let mut expected = memory();
        expected[3] = written.to_vec();
        assert_eq!(after, expected);
    }

    #[test]
    fn accepts_the_color_the_keyboard_stores_for_rainbow() {
        let whiten = |reply: &mut [u8]| {
            if reply[1] == 0x13 && reply[8 + 8] == 1 {
                reply[9..12].fill(0xFF);
            }
        };
        let set = |args: &'static [&str]| {
            move |keyboard: &Keyboard<UnixDatagram>| {
                let blue = Lighting::from([1, 0, 0, 255, 0, 0, 0, 0, 0, 6, 3, 0, 0, 0, 0, 0]);
                keyboard.set_lighting(&blue.with(&Change::parse(args).unwrap()).unwrap())
            }
        };
        let (rainbow, ..) = with_fake(memory(), whiten, set(&["waves", "--color", "rainbow"]));
        rainbow.unwrap();
        // A wrong color still fails when the effect shows it.
        let redden = |reply: &mut [u8]| {
            if reply[1] == 0x13 {
                reply[9] = 0xFF;
            }
        };
        let (single, ..) = with_fake(memory(), redden, set(&["waves"]));
        assert!(single.is_err());
    }

    #[test]
    fn reports_lighting_that_did_not_stick() {
        let (result, requests, _) = with_fake(
            memory(),
            |reply| {
                if reply[1] == 0x13 {
                    reply[8 + 9] = 6;
                }
            },
            |keyboard| keyboard.set_lighting(&dimmed(keyboard)),
        );
        assert!(result.unwrap_err().to_string().contains("brightness 5"));
        assert_eq!(requests.iter().filter(|r| r[1] == 0x23).count(), 1);
    }

    #[test]
    fn coloring_changes_only_the_chosen_lights() {
        // As found on a new keyboard: nothing but the marker at the end.
        let mut blank = memory();
        blank[4].fill(0);
        blank[4][510..].copy_from_slice(&[0xAA, 0x55]);
        let mut expected = blank.clone();
        for position in 0..127 {
            expected[4][position * 4] = position as u8;
        }
        for position in [34, 85] {
            expected[4][position * 4 + 1..][..3].copy_from_slice(&[255, 128, 1]);
        }
        let (_, requests, after) = with_fake(
            blank,
            |_| {},
            |keyboard| keyboard.set_key_colors(&[34, 85], [255, 128, 1]).unwrap(),
        );
        assert_eq!(after, expected);
        let writes: Vec<_> = requests.iter().filter(|r| r[1] >> 4 == 2).collect();
        assert_eq!(writes.len(), 10);
        assert!(writes.iter().all(|r| r[1] == 0x24));
        assert!(writes[..9].iter().all(|r| r[6] == 0) && writes[9][6] == 1);
    }

    #[test]
    fn reports_colors_that_did_not_stick() {
        let (result, ..) = with_fake(
            memory(),
            |reply| {
                if reply[1] == 0x14 && reply[3] == 0 {
                    reply[8 + 1] = 7;
                }
            },
            |keyboard| keyboard.set_key_colors(&[0], [255, 0, 0]),
        );
        assert!(result.is_err());
    }

    #[test]
    fn a_setting_changes_only_its_own_byte() {
        for (setting, offset) in [(Setting::Sleep, 3), (Setting::Response, 4)] {
            let (previous, requests, after) = with_fake(
                memory(),
                |_| {},
                |keyboard| keyboard.set_setting(setting, 9).unwrap(),
            );
            let mut expected = memory();
            assert_eq!(previous, expected[1][offset]);
            expected[1][offset] = 9;
            assert_eq!(after, expected);
            let commands: Vec<_> = requests.iter().map(|r| r[1]).collect();
            assert_eq!(commands, [0x11, 0x21, 0x11]);
            assert_eq!(requests[1][..8], [0xAA, 0x21, 56, 0, 0, 0, 1, 0]);
        }
    }

    #[test]
    fn reports_settings_that_did_not_stick() {
        let (result, requests, _) = with_fake(
            memory(),
            |reply| {
                if reply[1] == 0x11 {
                    reply[8 + 3] = 5;
                }
            },
            |keyboard| keyboard.set_setting(Setting::Sleep, 1),
        );
        assert!(result.is_err());
        assert_eq!(requests.iter().filter(|r| r[1] == 0x21).count(), 1);
    }

    #[test]
    fn an_unchanged_setting_writes_nothing() {
        let current = memory()[1][3];
        let (_, requests, _) = with_fake(
            memory(),
            |_| {},
            |keyboard| keyboard.set_setting(Setting::Sleep, current).unwrap(),
        );
        assert!(requests.iter().all(|r| r[1] == 0x11));
    }

    #[test]
    fn remapping_changes_only_that_key() {
        for (name, command, region) in [("home", 0x22, 2), ("fn+home", 0x26, 6)] {
            let (previous, requests, after) = with_fake(
                memory(),
                |_| {},
                |keyboard| {
                    keyboard
                        .set_key(Key::parse(name).unwrap(), [2, 0, 77, 0])
                        .unwrap()
                },
            );
            let mut expected = memory();
            assert_eq!(previous, expected[region][416..420]);
            expected[region][416..420].copy_from_slice(&[2, 0, 77, 0]);
            assert_eq!(after, expected);
            let writes: Vec<_> = requests.iter().filter(|r| r[1] >> 4 == 2).collect();
            assert_eq!(writes.len(), 10);
            assert!(writes.iter().all(|r| r[1] == command));
            assert!(writes[..9].iter().all(|r| r[6] == 0) && writes[9][6] == 1);
        }
    }

    #[test]
    fn protects_pairs() {
        let [a, d, w] = ["a", "d", "w"].map(|name| Key::parse(name).unwrap());
        let last = keys::pair(a, d, "last").unwrap();
        let first = keys::pair(a, d, "first").unwrap();
        let (_, requests, after) = with_fake(
            memory(),
            |_| {},
            |keyboard| {
                keyboard.pair(a, d, last).unwrap();
                keyboard.pair(a, d, first).unwrap(); // the mode can change
                let other = keys::pair(w, a, "last").unwrap();
                assert!(keyboard.pair(w, a, other).is_err());
                let error = keyboard.remap(d, None).unwrap_err().to_string();
                assert_eq!(error, "d is in a pair; first use: unpair d");
                assert!(keyboard.unpair(w).is_err());
                assert_eq!(keyboard.unpair(d).unwrap(), [a, d]);
            },
        );
        let mut expected = memory();
        for key in [a, d] {
            expected[2][key.range()].copy_from_slice(&key.base_default());
        }
        assert_eq!(after, expected);
        // Only the three accepted changes were written.
        assert_eq!(requests.iter().filter(|r| r[1] == 0x22).count(), 30);
    }

    #[test]
    fn refuses_actions_that_would_not_work() {
        let (_, requests, _) = with_fake(
            memory(),
            |_| {},
            |keyboard| {
                let remap = |key: &str, action: &str| {
                    let action = keys::parse_action(action).unwrap();
                    keyboard.remap(Key::parse(key).unwrap(), Some(action))
                };
                assert!(remap("fn+home", "toggle:c").is_err());
                let error = remap("home", "macro:4").unwrap_err().to_string();
                assert_eq!(error, "macro 4 is empty");
            },
        );
        assert!(requests.iter().all(|r| r[1] >> 4 == 1));
        let (result, ..) = with_fake(
            memory(),
            |_| {},
            |keyboard| keyboard.remap(Key::parse("home").unwrap(), Some([6, 2, 0, 0])),
        );
        assert_eq!(result.unwrap().1, [6, 2, 0, 0]);
    }

    #[test]
    fn changes_two_keys_in_one_write() {
        let [a, d] = ["a", "d"].map(|name| Key::parse(name).unwrap());
        let new = [11, 3, 4, 7];
        let (_, requests, after) = with_fake(
            memory(),
            |_| {},
            |keyboard| {
                keyboard
                    .set_keys(Layer::Base, [(a, new), (d, new)])
                    .unwrap()
            },
        );
        let mut expected = memory();
        for key in [a, d] {
            expected[2][key.range()].copy_from_slice(&new);
        }
        assert_eq!(after, expected);
        assert_eq!(requests.iter().filter(|r| r[1] == 0x22).count(), 10);
    }

    #[test]
    fn remapping_to_the_current_action_writes_nothing() {
        let (_, requests, _) = with_fake(
            memory(),
            |_| {},
            |keyboard| {
                let key = Key::parse("home").unwrap();
                let current = entry(&memory()[2], key);
                keyboard.set_key(key, current).unwrap()
            },
        );
        assert!(requests.iter().all(|r| r[1] == 0x12));
    }

    #[test]
    fn reports_keys_that_did_not_stick() {
        let (result, ..) = with_fake(
            memory(),
            |reply| {
                if reply[1] == 0x12 && reply[3] == 0 {
                    reply[8] ^= 1;
                }
            },
            |keyboard| {
                let wrong = [9, 9, 9, 9];
                keyboard.set_key(Key::parse("home").unwrap(), wrong)
            },
        );
        // The fake flips one bit on every read, so key 0 never reads back as written.
        assert!(result.is_err());
    }

    #[test]
    fn defaults_come_from_the_right_place() {
        let ((base, function), requests, _) = with_fake(
            memory(),
            |_| {},
            |keyboard| {
                let default = |name| keyboard.default_entry(Key::parse(name).unwrap()).unwrap();
                (default("home"), default("fn+home"))
            },
        );
        assert_eq!(base, [2, 0, 74, 0]);
        assert_eq!(function, [0xD0; 4]);
        assert!(requests.iter().all(|r| r[1] == 0x1C));
    }

    #[test]
    fn saved_backup_restores_every_region() {
        let text = text_of(memory());
        let (firmware, saved) = Backup::from_text(&text).unwrap();
        assert_eq!(firmware, "1.20");
        assert_eq!(saved, backup_of(memory()));

        let mut blank = memory();
        blank[1..].iter_mut().for_each(|region| region.fill(0));
        let (_, requests, after) = with_fake(
            blank,
            |_| {},
            |keyboard| {
                let current = keyboard.backup(3072).unwrap();
                let regions = saved.differences(&current);
                assert_eq!(regions.len(), 6);
                for region in regions {
                    keyboard.restore(region, &saved).unwrap();
                }
            },
        );
        assert!(saved.differences(&backup_of(after)).is_empty());
        let macros: Vec<_> = requests.iter().filter(|r| r[1] == 0x25).collect();
        assert!(macros[..8].iter().all(|r| r[6] == 0)); // index
        assert_eq!(macros[8][3..7], [0x90, 0x01, 0, 0]); // address 400
        assert_eq!(macros[9][6], 1);
        assert_eq!(macros.len(), 10);
    }

    #[test]
    fn only_changed_regions_differ() {
        let saved = backup_of(memory());
        let mut dimmed = memory();
        dimmed[3][9] = 3;
        assert_eq!(saved.differences(&backup_of(dimmed)), [Write::Lighting]);
        let mut constants = memory();
        constants[3][14] = 0xAA;
        assert!(saved.differences(&backup_of(constants)).is_empty());
    }

    #[test]
    fn rejects_damaged_backup_files() {
        let good = text_of(memory());
        assert!(Backup::from_text(&good).is_ok());
        let lighting = good.lines().find(|l| l.starts_with("lighting")).unwrap();
        for bad in [
            String::new(),
            good.replace("ak820-backup 1", "ak820-backup 2"),
            good.replace(lighting, ""),
            good.replace(lighting, &lighting[..lighting.len() - 2]),
            good.replace(lighting, &lighting.replace('b', "z")),
            good.replace("macro-2 ", "macro-3 "),
            good[..good.len() - 3].to_owned(),
            format!("{good}{lighting}\n"),
            format!("{good}extra 00\n"),
        ] {
            assert!(Backup::from_text(&bad).is_err(), "{bad:.80}");
        }
    }
}
