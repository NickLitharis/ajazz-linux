//! Turns sound into bars of light across the keyboard.

use std::f32::consts::TAU;

pub const SAMPLE_RATE: usize = 48_000;
/// New samples per picture, which gives 30 pictures a second.
pub const HOP: usize = SAMPLE_RATE / 30;
const WINDOW: usize = 2048;

const ROWS: usize = 6;
const COLUMNS: usize = 15;
/// Each light's position and column, from the top row to the bottom row.
const LAYOUT: [&[(u8, u8)]; ROWS] = [
    &[
        (0, 0),
        (1, 1),
        (2, 2),
        (3, 3),
        (4, 4),
        (5, 5),
        (6, 6),
        (7, 7),
        (8, 8),
        (9, 9),
        (10, 10),
        (11, 11),
        (12, 12),
        (106, 13),
    ],
    &[
        (16, 0),
        (17, 1),
        (18, 2),
        (19, 3),
        (20, 4),
        (21, 5),
        (22, 6),
        (23, 7),
        (24, 8),
        (25, 9),
        (26, 10),
        (27, 11),
        (28, 12),
        (92, 13),
        (104, 14),
    ],
    &[
        (32, 0),
        (33, 1),
        (34, 2),
        (35, 3),
        (36, 4),
        (37, 5),
        (38, 6),
        (39, 7),
        (40, 8),
        (41, 9),
        (42, 10),
        (43, 11),
        (44, 12),
        (60, 13),
        (105, 14),
    ],
    &[
        (48, 0),
        (49, 1),
        (50, 2),
        (51, 3),
        (52, 4),
        (53, 5),
        (54, 6),
        (55, 7),
        (56, 8),
        (57, 9),
        (58, 10),
        (59, 11),
        (76, 13),
        (108, 14),
    ],
    &[
        (64, 0),
        (65, 2),
        (66, 3),
        (67, 4),
        (68, 5),
        (69, 6),
        (70, 7),
        (71, 8),
        (72, 9),
        (73, 10),
        (74, 11),
        (75, 12),
        (90, 13),
    ],
    &[
        (80, 0),
        (81, 1),
        (82, 2),
        (83, 6),
        (84, 9),
        (85, 10),
        (87, 11),
        (88, 12),
        (89, 13),
        (91, 14),
    ],
];

const LOWEST_HZ: f32 = 50.0;
const HIGHEST_HZ: f32 = 12_000.0;
/// How far below the loudest recent sound the bars reach, in decibels.
const RANGE_DB: f32 = 30.0;
/// Anything quieter than this counts as silence.
const QUIETEST: f32 = 0.02;
/// Rows that a bar drops per picture.
const FALL: f32 = 0.4;

pub struct Visualizer {
    color: Option<[u8; 3]>,
    window: Vec<f32>,
    /// The loudest recent band, so that quiet and loud music both fill the keyboard.
    loudest: f32,
    bars: [f32; COLUMNS],
}

impl Visualizer {
    /// Uses a rainbow if there is no `color`.
    pub fn new(color: Option<[u8; 3]>) -> Self {
        Self {
            color,
            window: vec![0.0; WINDOW],
            loudest: QUIETEST,
            bars: [0.0; COLUMNS],
        }
    }

    /// Adds new samples and returns the position, red, green and blue of each light.
    pub fn update(&mut self, samples: &[f32]) -> Vec<u8> {
        self.window.extend_from_slice(samples);
        self.window.drain(..self.window.len() - WINDOW);
        let bands = bands(&self.window);
        let peak = bands.iter().copied().fold(QUIETEST, f32::max);
        self.loudest = (self.loudest * 0.995).max(peak);
        for (bar, band) in self.bars.iter_mut().zip(bands) {
            let db = 20.0 * (band / self.loudest).max(f32::MIN_POSITIVE).log10();
            let height = (1.0 + db / RANGE_DB).max(0.0) * ROWS as f32;
            *bar = height.max(*bar - FALL).max(0.0);
        }
        self.lights()
    }

    fn lights(&self) -> Vec<u8> {
        let mut lights = Vec::new();
        for (row, keys) in LAYOUT.iter().enumerate() {
            let below = (ROWS - 1 - row) as f32;
            for &(position, column) in *keys {
                let brightness = (self.bars[usize::from(column)] - below).clamp(0.0, 1.0);
                let color = self.color.unwrap_or_else(|| rainbow(column));
                lights.push(position);
                lights.extend(color.map(|part| (f32::from(part) * brightness) as u8));
            }
        }
        lights
    }
}

/// Red at the left edge to magenta at the right edge.
fn rainbow(column: u8) -> [u8; 3] {
    let hue = f32::from(column) * 5.0 / COLUMNS as f32;
    [5.0, 3.0, 1.0].map(|offset| {
        let k = (offset + hue) % 6.0;
        (255.0 * (1.0 - k.min(4.0 - k).clamp(0.0, 1.0))) as u8
    })
}

/// The loudness of each column's share of the frequencies, lowest first.
fn bands(samples: &[f32]) -> [f32; COLUMNS] {
    let len = samples.len();
    let mut real: Vec<f32> = samples
        .iter()
        .enumerate()
        // A Hann window keeps one tone from spilling into all bands.
        .map(|(i, sample)| sample * (0.5 - 0.5 * (TAU * i as f32 / len as f32).cos()))
        .collect();
    let mut imaginary = vec![0.0; len];
    fft(&mut real, &mut imaginary);

    let bin_hz = SAMPLE_RATE as f32 / len as f32;
    let edge = |column: usize| {
        let hz = LOWEST_HZ * (HIGHEST_HZ / LOWEST_HZ).powf(column as f32 / COLUMNS as f32);
        (hz / bin_hz).round() as usize
    };
    std::array::from_fn(|column| {
        let start = edge(column);
        let bins = start..edge(column + 1).max(start + 1);
        let loudest = bins
            .map(|bin| real[bin].hypot(imaginary[bin]))
            .fold(0.0, f32::max);
        // Music has less energy in high tones; this evens out the bars.
        let boost = (start.max(1) as f32).sqrt();
        loudest * boost * 4.0 / len as f32
    })
}

/// In-place radix-2 Fourier transform. The length must be a power of two.
fn fft(real: &mut [f32], imaginary: &mut [f32]) {
    let len = real.len();
    assert!(len.is_power_of_two() && len > 1 && imaginary.len() == len);
    let shift = usize::BITS - len.trailing_zeros();
    for i in 0..len {
        let j = i.reverse_bits() >> shift;
        if i < j {
            real.swap(i, j);
            imaginary.swap(i, j);
        }
    }
    let mut half = 1;
    while half < len {
        for k in 0..half {
            let (sin, cos) = (-TAU * k as f32 / (2 * half) as f32).sin_cos();
            for even in (k..len).step_by(2 * half) {
                let odd = even + half;
                let r = real[odd] * cos - imaginary[odd] * sin;
                let i = real[odd] * sin + imaginary[odd] * cos;
                (real[odd], imaginary[odd]) = (real[even] - r, imaginary[even] - i);
                real[even] += r;
                imaginary[even] += i;
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys;

    fn tone(hz: f32, volume: f32) -> Vec<f32> {
        (0..WINDOW)
            .map(|i| volume * (TAU * hz * i as f32 / SAMPLE_RATE as f32).sin())
            .collect()
    }

    fn tallest(bars: &[f32]) -> usize {
        (0..bars.len())
            .max_by(|&a, &b| bars[a].total_cmp(&bars[b]))
            .unwrap()
    }

    #[test]
    fn covers_every_light_once() {
        let mut laid_out: Vec<_> = LAYOUT
            .iter()
            .flat_map(|row| row.iter().map(|&(position, _)| usize::from(position)))
            .collect();
        let mut lights: Vec<_> = keys::lights().map(|(_, position)| position).collect();
        laid_out.sort_unstable();
        lights.sort_unstable();
        assert_eq!(laid_out, lights);
    }

    #[test]
    fn low_tones_are_left_and_high_tones_right() {
        let columns = [50.0, 440.0, 2_000.0, 10_000.0].map(|hz| {
            let mut visualizer = Visualizer::new(None);
            visualizer.update(&tone(hz, 0.5));
            tallest(&visualizer.bars)
        });
        assert_eq!(columns[0], 0);
        assert!(columns.is_sorted_by(|a, b| a < b), "{columns:?}");
        assert_eq!(columns[3], COLUMNS - 1);
    }

    #[test]
    fn silence_goes_dark() {
        let mut visualizer = Visualizer::new(Some([255, 0, 0]));
        let lights = visualizer.update(&tone(440.0, 0.5));
        assert!(lights.chunks(4).any(|light| light[1..] == [255, 0, 0]));
        let mut lights = Vec::new();
        for _ in 0..30 {
            lights = visualizer.update(&[0.0; HOP]);
        }
        assert!(lights.chunks(4).all(|light| light[1..] == [0, 0, 0]));
    }

    #[test]
    fn quiet_music_still_fills_the_keyboard() {
        let mut visualizer = Visualizer::new(None);
        visualizer.update(&tone(440.0, 0.05));
        assert!(visualizer.bars[tallest(&visualizer.bars)] > 5.5);
    }

    #[test]
    fn rainbow_starts_red() {
        assert_eq!(rainbow(0), [255, 0, 0]);
        assert_eq!(rainbow(3), [255, 255, 0]);
        assert_eq!(rainbow(6), [0, 255, 0]);
        assert_eq!(rainbow(12), [0, 0, 255]);
    }
}
