//! Converts pictures and animations to the form the keyboard's screen stores.

use std::cmp::Ordering;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use image::codecs::gif::GifDecoder;
use image::imageops::{self, FilterType};
use image::metadata::Orientation;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};

pub const SIZE: u32 = 128;
const HEADER_LEN: usize = 256;
const FRAME_BYTES: usize = (SIZE * SIZE * 2) as usize;
/// The longest time the screen can show one frame, in milliseconds.
const MAX_MS: u32 = 510;

/// How a picture that is not square goes on the square screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// All of it, with black around it.
    Whole,
    /// Without black. Shows the part from the left or top at 0 to the right or bottom at 1.
    Fill(f32),
}

pub struct Picture {
    /// What the keyboard stores.
    pub data: Vec<u8>,
    /// Its width compared to its height.
    pub shape: Ordering,
}

/// Loads a picture or GIF. Evenly leaves out frames if there are more than `max_frames`.
pub fn load(path: &Path, max_frames: usize, fit: Fit) -> Result<Picture, String> {
    let cannot_read = |e: &dyn std::fmt::Display| format!("cannot read {}: {e}", path.display());
    let file = File::open(path).map_err(|e| cannot_read(&e))?;
    let reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(|e| cannot_read(&e))?;
    let mut frames = Vec::new();
    let mut shape = Ordering::Equal;
    let mut pixels = |image: RgbaImage| {
        shape = image.width().cmp(&image.height());
        pixels(image, fit)
    };
    if reader.format() == Some(ImageFormat::Gif) {
        let decoder = GifDecoder::new(reader.into_inner()).map_err(|e| cannot_read(&e))?;
        for frame in decoder.into_frames() {
            let frame = frame.map_err(|e| cannot_read(&e))?;
            let (ms, divisor) = frame.delay().numer_denom_ms();
            frames.push((pixels(frame.into_buffer()), ms / divisor));
        }
    } else {
        let mut decoder = reader.into_decoder().map_err(|e| cannot_read(&e))?;
        // Cameras note how to turn a photo. A photo with a damaged note is still usable.
        let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
        let mut image = DynamicImage::from_decoder(decoder).map_err(|e| cannot_read(&e))?;
        image.apply_orientation(orientation);
        frames.push((pixels(image.into_rgba8()), 0));
    }
    if frames.is_empty() {
        return Err(cannot_read(&"it has no pictures"));
    }
    Ok(Picture {
        data: encode(&frames, max_frames),
        shape,
    })
}

/// Puts the picture on a black square and converts it to little-endian RGB565.
fn pixels(mut image: RgbaImage, fit: Fit) -> Vec<u8> {
    if let Fit::Fill(part) = fit {
        let (width, height) = image.dimensions();
        let side = width.min(height);
        let start = |length: u32| ((length - side) as f32 * part.clamp(0.0, 1.0)) as u32;
        if width != height {
            let (left, top) = (start(width), start(height));
            image = imageops::crop_imm(&image, left, top, side, side).to_image();
        }
    }
    let (width, height) = image.dimensions();
    let longest = width.max(height);
    let fit = |side: u32| (side * SIZE).div_ceil(longest).clamp(1, SIZE);
    let (width, height) = (fit(width), fit(height));
    let image = if image.dimensions() == (width, height) {
        image
    } else {
        imageops::resize(&image, width, height, FilterType::Triangle)
    };
    let (left, top) = ((SIZE - width) / 2, (SIZE - height) / 2);
    let mut data = vec![0; FRAME_BYTES];
    for (x, y, pixel) in image.enumerate_pixels() {
        let [r, g, b, alpha] = pixel.0.map(u16::from);
        let [r, g, b] = [r, g, b].map(|part| part * alpha / 255);
        let color = (r & 0xF8) << 8 | (g & 0xFC) << 3 | b >> 3;
        let at = (((top + y) * SIZE + left + x) * 2) as usize;
        data[at..at + 2].copy_from_slice(&color.to_le_bytes());
    }
    data
}

/// Lays out frames and their durations in milliseconds.
fn encode(frames: &[(Vec<u8>, u32)], max_frames: usize) -> Vec<u8> {
    // The header has room for 255 durations.
    let max = max_frames.clamp(1, 255);
    let count = frames.len().min(max);
    // Each kept frame also takes the time of the frames left out after it.
    let mut kept: Vec<_> = (0..count)
        .map(|i| {
            let group = &frames[i * frames.len() / count..(i + 1) * frames.len() / count];
            // GIFs often leave out the duration; web browsers then use 100 ms.
            let ms = group.iter().map(|&(_, ms)| if ms == 0 { 100 } else { ms });
            Shown {
                pixels: &group[0].0,
                ms: ms.fold(0, u32::saturating_add),
                times: 1,
            }
        })
        .collect();
    // Repeats the slowest frames while there is room, except in a still picture.
    if count > 1 {
        for _ in count..max {
            match kept.iter_mut().max_by_key(|frame| frame.ms / frame.times) {
                Some(frame) if frame.ms > MAX_MS * frame.times => frame.times += 1,
                _ => break,
            }
        }
    }

    let mut data = vec![0xFF; HEADER_LEN];
    let mut total = 0;
    for frame in &kept {
        for _ in 0..frame.times {
            total += 1;
            data[total] = ((frame.ms / frame.times).min(MAX_MS) / 2) as u8;
            data.extend_from_slice(frame.pixels);
        }
    }
    data[0] = total as u8;
    // As in the official driver, the last duration is always 0.
    data[total] = 0;
    data
}

/// The frames in the result of `load`: the time in milliseconds and the RGB565 pixels of each.
pub fn frames(data: &[u8]) -> impl ExactSizeIterator<Item = (u32, &[u8])> {
    let (header, pixels) = data.split_at(HEADER_LEN);
    let times = header[1..].iter().map(|half| u32::from(*half) * 2);
    let (frames, _) = pixels.as_chunks::<FRAME_BYTES>();
    times.zip(frames.iter().map(|frame| frame.as_slice()))
}

struct Shown<'a> {
    pixels: &'a [u8],
    ms: u32,
    /// How many times in a row the frame is stored.
    times: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use image::codecs::gif::GifEncoder;
    use image::codecs::png::PngEncoder;
    use image::{Delay, Frame, ImageEncoder};

    fn at(data: &[u8], x: usize, y: usize) -> u16 {
        let at = (y * 128 + x) * 2;
        u16::from_le_bytes([data[at], data[at + 1]])
    }

    #[test]
    fn converts_colors() {
        for (pixel, expected) in [
            ([255, 0, 0, 255], 0xF800),
            ([0, 255, 0, 255], 0x07E0),
            ([0, 0, 255, 255], 0x001F),
            ([255, 255, 255, 0], 0),
        ] {
            let data = pixels(RgbaImage::from_pixel(128, 128, Rgba(pixel)), Fit::Whole);
            assert_eq!(data.len(), 32768);
            assert_eq!(at(&data, 127, 127), expected);
        }
    }

    #[test]
    fn fits_any_shape_with_black_around_it() {
        let white = Rgba([255; 4]);
        let wide = pixels(RgbaImage::from_pixel(400, 200, white), Fit::Whole);
        assert_eq!(at(&wide, 0, 31), 0);
        assert_eq!(at(&wide, 0, 32), 0xFFFF);
        assert_eq!(at(&wide, 127, 95), 0xFFFF);
        assert_eq!(at(&wide, 0, 96), 0);
        let thin = pixels(RgbaImage::from_pixel(1, 3000, white), Fit::Whole);
        assert_eq!(at(&thin, 63, 64), 0xFFFF);
        assert_eq!(at(&thin, 62, 64), 0);
    }

    #[test]
    fn fills_the_screen_with_the_chosen_part() {
        // Red, green and blue from left to right.
        let wide = RgbaImage::from_fn(384, 128, |x, _| {
            let mut pixel = [0, 0, 0, 255];
            pixel[x as usize / 128] = 255;
            Rgba(pixel)
        });
        for (part, color) in [(0.0, 0xF800), (0.5, 0x07E0), (1.0, 0x001F)] {
            let data = pixels(wide.clone(), Fit::Fill(part));
            assert_eq!([at(&data, 0, 0), at(&data, 127, 127)], [color; 2]);
        }
    }

    #[test]
    fn leaves_out_frames_but_keeps_the_speed() {
        let frames: Vec<_> = (0..5).map(|i| (vec![i; FRAME_BYTES], 50)).collect();
        let data = encode(&frames, 3);
        assert_eq!(data[..5], [3, 25, 50, 0, 0xFF]);
        assert_eq!(data.len(), HEADER_LEN + 3 * FRAME_BYTES);
        let shown = [0, 1, 2].map(|i| data[HEADER_LEN + i * FRAME_BYTES]);
        assert_eq!(shown, [0, 1, 3]);
        assert_eq!(encode(&frames, 5)[..7], [5, 25, 25, 25, 25, 0, 0xFF]);
        // One frame too many costs only one frame.
        let frames = vec![(vec![0; 2], 100); 133];
        assert_eq!(encode(&frames, 132)[0], 132);
    }

    #[test]
    fn repeats_slow_frames_while_there_is_room() {
        let frame = |pixel, ms| (vec![pixel; FRAME_BYTES], ms);
        let frames = [frame(1, 0), frame(2, 2000), frame(3, 1)];
        let data = encode(&frames, 132);
        assert_eq!(data[..8], [6, 50, 250, 250, 250, 250, 0, 0xFF]);
        let shown = [0, 1, 2, 3, 4, 5].map(|i| data[HEADER_LEN + i * FRAME_BYTES]);
        assert_eq!(shown, [1, 2, 2, 2, 2, 3]);
        assert_eq!(encode(&frames, 4)[..6], [4, 50, 255, 255, 0, 0xFF]);
        assert_eq!(encode(&frames, 3)[..5], [3, 50, 255, 0, 0xFF]);
        assert_eq!(encode(&frames[1..2], 132)[..2], [1, 0]);
    }

    #[test]
    fn turns_photos_upright() {
        // Red on the left, blue on the right, with a note to turn it clockwise.
        let photo = RgbaImage::from_fn(128, 128, |x, _| {
            Rgba(if x < 64 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            })
        });
        let note = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let path = std::env::temp_dir().join(format!("ak820-photo-{}.png", std::process::id()));
        let mut encoder = PngEncoder::new(File::create(&path).unwrap());
        encoder.set_exif_metadata(note.to_vec()).unwrap();
        photo.write_with_encoder(encoder).unwrap();
        let data = load(&path, 132, Fit::Whole);
        std::fs::remove_file(&path).unwrap();
        let data = &data.unwrap().data[HEADER_LEN..];
        let corners = [at(data, 0, 0), at(data, 127, 0), at(data, 0, 127)];
        assert_eq!(corners, [0xF800, 0xF800, 0x001F]);
    }

    #[test]
    fn loads_files() {
        let dir = std::env::temp_dir().join(format!("ak820-screen-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (gif, png, text) = (dir.join("a.gif"), dir.join("a.png"), dir.join("a.txt"));
        let picture = RgbaImage::from_pixel(64, 64, Rgba([255, 0, 0, 255]));
        let frame = Frame::from_parts(picture.clone(), 0, 0, Delay::from_numer_denom_ms(70, 1));
        GifEncoder::new(File::create(&gif).unwrap())
            .encode_frames([frame.clone(), frame])
            .unwrap();
        picture.save(&png).unwrap();
        std::fs::write(&text, "not a picture").unwrap();
        let loaded =
            [&gif, &png, &text, &dir.join("missing")].map(|path| load(path, 132, Fit::Whole));
        std::fs::remove_dir_all(&dir).unwrap();

        let [gif, png, text, missing] = loaded;
        let gif = gif.unwrap().data;
        assert_eq!(gif[..3], [2, 35, 0]);
        assert_eq!(at(&gif[HEADER_LEN..], 5, 5), 0xF800);
        assert_eq!(png.unwrap().data[..3], [1, 0, 0xFF]);
        assert!(text.is_err() && missing.is_err());
    }
}
