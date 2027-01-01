//! Keyboard discovery through sysfs, and request/response over hidraw.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use crate::protocol::{FRAME_LEN, SCREEN_PACKET_LEN, is_response};

/// How long to wait for another program. A live preview uses the keyboard for moments only.
const LOCK_WAIT: Duration = Duration::from_secs(1);

const KEYBOARD: (u16, u16) = (0x0C45, 0x880D);
const RECEIVER: (u16, u16) = (0x0C45, 0xFEFA);

/// How the keyboard is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Cable,
    Receiver,
}

impl Link {
    fn from_id(id: (u16, u16)) -> Option<Link> {
        match id {
            KEYBOARD => Some(Link::Cable),
            RECEIVER => Some(Link::Receiver),
            _ => None,
        }
    }

    fn control_usage_page(self) -> u16 {
        match self {
            Link::Cable => 0xFF68,
            Link::Receiver => 0xFF60,
        }
    }
}

#[derive(Debug)]
pub struct Interface {
    pub node: PathBuf,
    pub link: Link,
    pub name: String,
    pub usage_page: Option<u16>,
    pub output_bytes: usize,
}

impl Interface {
    pub fn is_control(&self) -> bool {
        self.usage_page == Some(self.link.control_usage_page()) && self.output_bytes == FRAME_LEN
    }

    /// The interface that receives pictures, which only the cable has.
    pub fn is_screen(&self) -> bool {
        self.link == Link::Cable
            && self.usage_page == Some(0xFF67)
            && self.output_bytes == SCREEN_PACKET_LEN
    }
}

/// Picks the interface to talk to. The cable wins, because the receiver stays plugged in.
pub fn control(interfaces: &[Interface]) -> Result<&Interface, &'static str> {
    for link in [Link::Cable, Link::Receiver] {
        let mut controls = interfaces
            .iter()
            .filter(|interface| interface.link == link && interface.is_control());
        match (controls.next(), controls.next()) {
            (Some(control), None) => return Ok(control),
            (Some(_), Some(_)) => return Err("more than one keyboard found; connect only one"),
            (None, _) => {}
        }
    }
    Err("the keyboard has no supported control interface")
}

/// Lists the HID interfaces of the keyboard and its receiver without opening any device node.
pub fn interfaces() -> io::Result<Vec<Interface>> {
    interfaces_in(Path::new("/sys/class/hidraw"))
}

fn interfaces_in(class_dir: &Path) -> io::Result<Vec<Interface>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(class_dir)? {
        let entry = entry?;
        let device = entry.path().join("device");
        // A device can disappear while being listed.
        let Ok(uevent) = fs::read_to_string(device.join("uevent")) else {
            continue;
        };
        let field = |key: &str| {
            uevent
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        };
        let Some(link) = field("HID_ID")
            .and_then(parse_usb_id)
            .and_then(Link::from_id)
        else {
            continue;
        };
        let Ok(descriptor) = fs::read(device.join("report_descriptor")) else {
            continue;
        };
        let (usage_page, output_bytes) = inspect_descriptor(&descriptor);
        found.push(Interface {
            node: Path::new("/dev").join(entry.file_name()),
            link,
            name: field("HID_NAME").unwrap_or_default().to_owned(),
            usage_page,
            output_bytes,
        });
    }
    found.sort_by_key(|interface| interface.usage_page);
    Ok(found)
}

/// Parses `bus:vendor:product`, accepting only USB devices.
fn parse_usb_id(id: &str) -> Option<(u16, u16)> {
    let mut parts = id.split(':').map(|part| u32::from_str_radix(part, 16));
    let (bus, vendor, product) = (parts.next()?, parts.next()?, parts.next()?);
    if bus != Ok(3) {
        return None;
    }
    Some((
        vendor.ok()?.try_into().ok()?,
        product.ok()?.try_into().ok()?,
    ))
}

/// Returns the first collection's usage page and the total output size in bytes.
fn inspect_descriptor(mut bytes: &[u8]) -> (Option<u16>, usize) {
    let (mut page, mut size, mut count) = (0u32, 0u32, 0u32);
    let (mut collection_page, mut output_bits) = (None, 0u64);
    while let Some((&prefix, rest)) = bytes.split_first() {
        let len = [0, 1, 2, 4][usize::from(prefix & 3)];
        let Some((data, rest)) = rest.split_at_checked(len) else {
            break;
        };
        bytes = rest;
        let value = data.iter().rev().fold(0, |v, &b| v << 8 | u32::from(b));
        match prefix & 0xFC {
            0x04 => page = value,
            0x74 => size = value,
            0x94 => count = value,
            0x90 => output_bits += u64::from(size) * u64::from(count),
            0xA0 if collection_page.is_none() => collection_page = u16::try_from(page).ok(),
            _ => {}
        }
    }
    (collection_page, output_bits.div_ceil(8) as usize)
}

/// Opens `interface` for this program alone. Changes read a whole table and write it back,
/// so two programs at once would undo each other's changes.
pub fn open(interface: &Interface) -> io::Result<File> {
    let file = open_shared(interface)?;
    let deadline = Instant::now() + LOCK_WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::ResourceBusy,
                    "another ak820 command is using the keyboard; wait for it or stop it",
                ));
            }
            Err(TryLockError::Error(error)) => return Err(error),
        }
    }
}

/// Opens an interface without reserving it. The caller must lock the file to use it.
pub fn open_shared(interface: &Interface) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32)
        .open(&interface.node)
}

/// Throws away reports that arrived earlier, such as answers to other programs.
pub fn discard_waiting(device: impl AsFd) {
    let mut buffer = [0; FRAME_LEN];
    while matches!(rustix::io::read(&device, &mut buffer), Ok(1..)) {}
}

/// Sends `frame` exactly once and waits for a response to command `expected`.
pub fn transact(
    device: impl AsFd,
    frame: &[u8],
    expected: u8,
    timeout: Duration,
) -> io::Result<Vec<u8>> {
    let mut report = Vec::with_capacity(frame.len() + 1);
    report.push(0); // report ID
    report.extend_from_slice(frame);
    let written = rustix::io::write(&device, &report)?;
    if written != report.len() {
        return Err(io::Error::new(io::ErrorKind::WriteZero, "incomplete write"));
    }

    let deadline = Instant::now() + timeout;
    let mut buffer = [0; FRAME_LEN];
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the keyboard did not answer; if it is wireless, press a key to wake it",
            ));
        }
        let wait = Timespec::try_from(remaining).map_err(io::Error::other)?;
        let mut fds = [PollFd::new(&device, PollFlags::IN)];
        match poll(&mut fds, Some(&wait)) {
            Ok(0) | Err(Errno::INTR) => continue,
            Ok(_) => {}
            Err(error) => return Err(error.into()),
        }
        match rustix::io::read(&device, &mut buffer) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "the keyboard disconnected",
                ));
            }
            Ok(len) if is_response(&buffer[..len], expected) => return Ok(buffer[..len].to_vec()),
            Ok(_) | Err(Errno::AGAIN | Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Read, request};

    fn device_info_request() -> [u8; FRAME_LEN] {
        request(Read::DeviceInfo, 0, 48, true)
    }

    use std::os::unix::net::UnixDatagram;

    // Report descriptors read from the attached keyboard.
    const CONTROL: &[u8] = &[
        0x06, 0x68, 0xFF, 0x09, 0x61, 0xA1, 0x01, 0x06, 0xFF, 0xFF, 0x19, 0x00, 0x29, 0x7F, 0x15,
        0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x40, 0x81, 0x02, 0x06, 0xFF, 0xFF, 0x19, 0x00,
        0x29, 0x7F, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x40, 0x91, 0x02, 0xC0,
    ];
    const SCREEN: &[u8] = &[
        0x06, 0x67, 0xFF, 0x09, 0x61, 0xA1, 0x01, 0x09, 0x62, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95,
        0x40, 0x75, 0x08, 0xB1, 0x02, 0x09, 0x63, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x40, 0x75,
        0x08, 0x81, 0x02, 0x09, 0x64, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x96, 0x08, 0x10, 0x75, 0x08,
        0x91, 0x02, 0xC0,
    ];

    // Read from the receiver; its other vendor interface differs only in the usage page.
    const RECEIVER_CONTROL: &[u8] = &[
        0x06, 0x60, 0xFF, 0x09, 0x61, 0xA1, 0x01, 0x09, 0x62, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95,
        0x40, 0x75, 0x08, 0x81, 0x02, 0x09, 0x63, 0x15, 0x00, 0x26, 0xFF, 0x00, 0x95, 0x40, 0x75,
        0x08, 0x91, 0x02, 0xC0,
    ];

    fn interface(node: &str, link: Link, usage_page: u16) -> Interface {
        Interface {
            node: node.into(),
            link,
            name: String::new(),
            usage_page: Some(usage_page),
            output_bytes: FRAME_LEN,
        }
    }

    #[test]
    fn only_one_program_can_open_the_keyboard() {
        let node = std::env::temp_dir().join(format!("ak820-lock-{}", std::process::id()));
        fs::write(&node, "").unwrap();
        let interface = interface(node.to_str().unwrap(), Link::Cable, 0xFF68);
        let first = open(&interface).unwrap();
        let second = open(&interface).map(drop);
        drop(first);
        let after = open(&interface).map(drop);
        fs::remove_file(&node).unwrap();
        assert_eq!(second.unwrap_err().kind(), io::ErrorKind::ResourceBusy);
        after.unwrap();
    }

    #[test]
    fn prefers_the_cable() {
        let both = [
            interface("a", Link::Receiver, 0xFF59),
            interface("b", Link::Receiver, 0xFF60),
            interface("c", Link::Cable, 0xFF68),
        ];
        assert_eq!(control(&both).unwrap().node, Path::new("c"));
        assert_eq!(control(&both[..2]).unwrap().node, Path::new("b"));
        assert!(control(&both[..1]).is_err());
        let two = [
            interface("a", Link::Cable, 0xFF68),
            interface("b", Link::Cable, 0xFF68),
        ];
        assert!(control(&two).is_err());
    }

    #[test]
    fn reads_usage_page_and_output_size() {
        assert_eq!(inspect_descriptor(CONTROL), (Some(0xFF68), 64));
        assert_eq!(inspect_descriptor(SCREEN), (Some(0xFF67), 4104));
        assert_eq!(inspect_descriptor(RECEIVER_CONTROL), (Some(0xFF60), 64));
        assert_eq!(inspect_descriptor(&CONTROL[..2]), (None, 0));
    }

    #[test]
    fn accepts_only_usb_ids() {
        assert_eq!(parse_usb_id("0003:00000C45:0000880D"), Some(KEYBOARD));
        assert_eq!(parse_usb_id("0005:00000C45:0000880D"), None);
        assert_eq!(parse_usb_id("junk"), None);
    }

    #[test]
    fn discovery_ignores_other_devices() {
        let root = std::env::temp_dir().join(format!("ak820-sysfs-{}", std::process::id()));
        for (node, id, descriptor) in [
            ("hidraw0", "0003:00001532:00000083", CONTROL),
            ("hidraw1", "0003:00000C45:0000880D", SCREEN),
            ("hidraw2", "0003:00000C45:0000880D", CONTROL),
        ] {
            let device = root.join(node).join("device");
            fs::create_dir_all(&device).unwrap();
            let uevent = format!("DRIVER=hid-generic\nHID_ID={id}\nHID_NAME=hfdic AK820\n");
            fs::write(device.join("uevent"), uevent).unwrap();
            fs::write(device.join("report_descriptor"), descriptor).unwrap();
        }
        let found = interfaces_in(&root);
        fs::remove_dir_all(&root).unwrap();
        let found = found.unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found.iter().filter(|i| i.is_screen()).count(), 1);
        let control: Vec<_> = found.iter().filter(|i| i.is_control()).collect();
        assert_eq!(control.len(), 1);
        assert_eq!(control[0].node, Path::new("/dev/hidraw2"));
        assert_eq!(control[0].name, "hfdic AK820");
    }

    #[test]
    fn skips_unrelated_reports_and_writes_once() {
        let (host, keyboard) = UnixDatagram::pair().unwrap();
        keyboard.send(&[0x55, 0xFA, 1]).unwrap();
        keyboard.send(&[0x55, 0x10, 48]).unwrap();
        let request = device_info_request();
        let response = transact(&host, &request, 0x10, Duration::from_secs(1)).unwrap();
        assert_eq!(response, [0x55, 0x10, 48]);

        let mut sent = [0; 128];
        assert_eq!(keyboard.recv(&mut sent).unwrap(), 65);
        assert_eq!(sent[0], 0);
        assert_eq!(sent[1..65], request);
        keyboard.set_nonblocking(true).unwrap();
        assert!(keyboard.recv(&mut sent).is_err());
    }

    #[test]
    fn times_out_without_resending() {
        let (host, keyboard) = UnixDatagram::pair().unwrap();
        keyboard.send(&[0x55, 0xFA]).unwrap();
        let error = transact(
            &host,
            &device_info_request(),
            0x10,
            Duration::from_millis(30),
        )
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        let mut sent = [0; 128];
        keyboard.recv(&mut sent).unwrap();
        keyboard.set_nonblocking(true).unwrap();
        assert!(keyboard.recv(&mut sent).is_err());
    }

    #[test]
    fn reports_disconnection() {
        let (host, keyboard) = UnixDatagram::pair().unwrap();
        drop(keyboard);
        assert!(transact(&host, &device_info_request(), 0x10, Duration::from_secs(1)).is_err());
    }
}
