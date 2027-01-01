//! Wire format for `0c45:880d`. See PROTOCOL.md.

use std::fmt;

pub const FRAME_LEN: usize = 64;
const HEADER_LEN: usize = 8;
/// Payload bytes that fit in one frame.
pub const CHUNK_LEN: usize = FRAME_LEN - HEADER_LEN;

/// Commands that read from the keyboard. Requests can only be built from these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Read {
    DeviceInfo = 0x10,
    Settings = 0x11,
    Keys = 0x12,
    Lighting = 0x13,
    KeyColors = 0x14,
    Macros = 0x15,
    FnKeys = 0x16,
    DefaultFnKeys = 0x1C,
}

/// Commands that change what the keyboard stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Write {
    Settings = 0x21,
    Keys = 0x22,
    Lighting = 0x23,
    KeyColors = 0x24,
    Macros = 0x25,
    FnKeys = 0x26,
}

/// Commands that carry data but store nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Live {
    /// Shows colors on the keys for a moment.
    Lights = 0x32,
    /// Asks for the colors that the keys have right now, through the cable.
    ReadLights = 0x33,
    Clock = 0x34,
    /// The same as `ReadLights`, but in another format, for the receiver.
    ReadLightsWireless = 0x3B,
}

/// Builds a request for `len` bytes (at most [`CHUNK_LEN`]) at `address`.
pub fn request(command: Read, address: u16, len: u8, last: bool) -> [u8; FRAME_LEN] {
    frame(command as u8, address, len, last)
}

/// Builds a write of `data` (at most [`CHUNK_LEN`] bytes) at `address`.
pub fn write_request(command: Write, address: u16, data: &[u8], last: bool) -> [u8; FRAME_LEN] {
    data_frame(command as u8, address, data, last)
}

/// Like [`write_request`], for a command that stores nothing.
pub fn live_request(command: Live, address: u16, data: &[u8], last: bool) -> [u8; FRAME_LEN] {
    data_frame(command as u8, address, data, last)
}

/// The command byte of the answer to a screen packet.
pub const SCREEN_RESPONSE: u8 = 0x41;
/// Picture bytes in one screen packet.
pub const SCREEN_CHUNK_LEN: usize = 4096;
pub const SCREEN_PACKET_LEN: usize = HEADER_LEN + SCREEN_CHUNK_LEN;

/// Builds packet `index` of `count` for the screen; short data is padded with zeros.
pub fn screen_packet(index: u16, count: u16, data: &[u8]) -> Vec<u8> {
    let ([index0, index1], [count0, count1]) = (index.to_le_bytes(), count.to_le_bytes());
    let mut packet = vec![0xAA, 0x50, index0, index1, count0, count1, 0x50, 6];
    packet.extend_from_slice(data);
    packet.resize(SCREEN_PACKET_LEN, 0);
    packet
}

fn data_frame(command: u8, address: u16, data: &[u8], last: bool) -> [u8; FRAME_LEN] {
    let mut frame = frame(command, address, data.len() as u8, last);
    frame[HEADER_LEN..HEADER_LEN + data.len()].copy_from_slice(data);
    frame
}

fn frame(command: u8, address: u16, len: u8, last: bool) -> [u8; FRAME_LEN] {
    let [low, high] = address.to_le_bytes();
    let mut frame = [0; FRAME_LEN];
    frame[..HEADER_LEN].copy_from_slice(&[0xAA, command, len, low, high, 0, last.into(), 0]);
    frame
}

/// Whether an input report answers `command`. Other reports can arrive at any time.
pub fn is_response(report: &[u8], command: u8) -> bool {
    report.starts_with(&[0x55, command])
}

/// Returns the payload of `response` if it matches the length and address of `request`.
pub fn payload<'a>(request: &[u8; FRAME_LEN], response: &'a [u8]) -> Option<&'a [u8]> {
    let len = usize::from(request[2]);
    (response.get(1..5)? == &request[1..5])
        .then(|| response.get(HEADER_LEN..HEADER_LEN + len))
        .flatten()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub vendor_id: u16,
    /// Firmware-internal. Differs from the USB product ID.
    pub product_id: u16,
    pub firmware: Version,
    pub macro_space: u16,
    pub work_mode: u8,
    /// Zero over USB on the tested keyboard. The official driver hides a zero level.
    pub battery_level: u8,
    /// The official driver treats only 1 as charging.
    pub charge_status: u8,
    pub current_profile: u8,
    pub max_profile: u8,
    pub screen_max_frames: u16,
    /// `0xFF` means no screen.
    pub screen_direction: u8,
    pub frame_version: u8,
    pub lighting_version: u8,
    pub firmware_status: u8,
}

/// Firmware version whose hex digits are the decimal digits: `0x0107` is 1.07.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Version(pub u16);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:x}.{:02x}", self.0 >> 8, self.0 & 0xFF)
    }
}

impl DeviceInfo {
    pub const LEN: usize = 48;

    pub fn parse(p: &[u8; Self::LEN]) -> Self {
        let word = |i: usize| u16::from_le_bytes([p[i], p[i + 1]]);
        Self {
            macro_space: word(2),
            vendor_id: word(4),
            product_id: word(6),
            firmware: Version(word(8)),
            work_mode: p[16],
            battery_level: p[17],
            charge_status: p[18],
            current_profile: p[19],
            screen_max_frames: word(22),
            screen_direction: p[28],
            frame_version: p[30],
            lighting_version: p[31],
            firmware_status: p[32],
            max_profile: p[33],
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn captured_device_info() -> Vec<u8> {
        include_str!("../tests/fixtures/device-info-880d.hex")
            .split_whitespace()
            .map(|byte| u8::from_str_radix(byte, 16).unwrap())
            .collect()
    }

    #[test]
    fn request_matches_official_driver_bytes() {
        let frame = request(Read::DeviceInfo, 0, 48, true);
        assert_eq!(frame[..8], [0xAA, 0x10, 0x30, 0, 0, 0, 1, 0]);
        assert_eq!(frame[8..], [0; 56]);
        let frame = request(Read::Keys, 0x01C0, 56, false);
        assert_eq!(frame[..8], [0xAA, 0x12, 56, 0xC0, 0x01, 0, 0, 0]);
    }

    #[test]
    fn parses_reply_captured_from_keyboard() {
        let report = captured_device_info();
        assert!(is_response(&report, 0x10));
        let data = payload(&request(Read::DeviceInfo, 0, 48, true), &report).unwrap();
        let info = DeviceInfo::parse(data.try_into().unwrap());
        assert_eq!(
            info,
            DeviceInfo {
                vendor_id: 0x0C45,
                product_id: 0x8006,
                firmware: Version(0x0120), // equals the USB bcdDevice
                macro_space: 3072,
                work_mode: 0,
                battery_level: 0,
                charge_status: 2,
                current_profile: 0,
                max_profile: 0,
                screen_max_frames: 132,
                screen_direction: 0,
                frame_version: 0,
                lighting_version: 1,
                firmware_status: 0,
            }
        );
        assert_eq!(info.firmware.to_string(), "1.20");
    }

    #[test]
    fn builds_screen_packets() {
        let packet = screen_packet(0x0102, 0x0403, &[7, 8]);
        assert_eq!(packet[..11], [0xAA, 0x50, 2, 1, 3, 4, 0x50, 6, 7, 8, 0]);
        assert_eq!(packet.len(), 4104);
    }

    #[test]
    fn rejects_responses_that_do_not_match_the_request() {
        let request = request(Read::Keys, 0x0138, 56, false);
        let mut response = [0x55; FRAME_LEN];
        response[1..5].copy_from_slice(&[0x12, 56, 0x38, 0x01]);
        assert_eq!(payload(&request, &response).unwrap().len(), 56);
        assert_eq!(payload(&request, &response[..63]), None); // truncated
        response[3] = 0;
        assert_eq!(payload(&request, &response), None); // other address
        response[3] = 0x38;
        response[2] = 55;
        assert_eq!(payload(&request, &response), None); // other length
    }

    #[test]
    fn matches_only_the_requested_response() {
        assert!(is_response(&[0x55, 0x10, 0], 0x10));
        assert!(!is_response(&[0x55, 0x11, 0], 0x10));
        assert!(!is_response(&[0xAA, 0x10, 0], 0x10));
        assert!(!is_response(&[0x55], 0x10));
    }
}
