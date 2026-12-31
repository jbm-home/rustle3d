//! Videos as MP4 files (spec 89): H.264 pictures (ITU-T H.264, encoded by
//! OpenH264) in the ISO base media file format (ISO/IEC 14496-12, and
//! 14496-15 for H.264 in it), one track, the index before the pictures so
//! that a player on the web can start at once.

use openh264::OpenH264API;
use openh264::encoder::{
    BitRate, Encoder, EncoderConfig, FrameRate, IntraFramePeriod, Profile, QpRange,
    RateControlMode, VuiConfig,
};
use openh264::formats::YUVSlices;

/// The largest sides the encoder takes (pixels): the longer, the shorter.
pub const MAX_SIDES: (u32, u32) = (3840, 2160);
/// The smallest side (pixels).
pub const MIN_SIDE: u32 = 16;

/// The quantizer of every picture (0 to 51, finer when lower).
const QUALITY: u8 = 20;

/// Ticks of the track's clock per picture.
const TICKS: u32 = 512;

/// Why a video could not be made.
#[derive(Debug, thiserror::Error)]
pub enum VideoError {
    #[error("a video cannot be {width} × {height} pixels")]
    Size { width: u32, height: u32 },
    #[error("a picture has {found} bytes, not {expected}")]
    Picture { found: usize, expected: usize },
    #[error("cannot encode the video: {0}")]
    Encoder(String),
}

impl From<openh264::Error> for VideoError {
    fn from(e: openh264::Error) -> Self {
        Self::Encoder(e.to_string())
    }
}

/// Whether a video can be `width × height`: even sides, within
/// [`MIN_SIDE`] and [`MAX_SIDES`].
pub fn size_fits(width: u32, height: u32) -> bool {
    let (long, short) = (width.max(height), width.min(height));
    width.is_multiple_of(2)
        && height.is_multiple_of(2)
        && short >= MIN_SIDE
        && long <= MAX_SIDES.0
        && short <= MAX_SIDES.1
}

/// One picture in the file.
#[derive(Clone, Copy, Debug)]
struct Sample {
    size: u32,
    /// Can be shown without the ones before.
    key: bool,
}

/// Makes a video picture by picture.
pub struct Mp4 {
    encoder: Encoder,
    width: u32,
    height: u32,
    fps: u32,
    /// The picture being encoded: Y, then U and V at half the size.
    planes: Vec<u8>,
    samples: Vec<Sample>,
    /// The pictures' bytes.
    data: Vec<u8>,
    /// The stream's parameter sets, which the index holds.
    sps: Vec<u8>,
    pps: Vec<u8>,
}

impl std::fmt::Debug for Mp4 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mp4")
            .field("size", &(self.width, self.height))
            .field("pictures", &self.samples.len())
            .finish_non_exhaustive()
    }
}

impl Mp4 {
    /// A video of `width × height` pixels ([`size_fits`]), `fps` pictures
    /// per second.
    pub fn new(width: u32, height: u32, fps: u32) -> Result<Self, VideoError> {
        if !size_fits(width, height) {
            return Err(VideoError::Size { width, height });
        }
        let fps = fps.clamp(1, 120);
        // The same quality all along, visually clean: the size follows from
        // what moves, and no picture is left out (the encoder warns that it
        // then cannot hold the bit rate, which only sets the level here).
        let bits = u64::from(width) * u64::from(height) * u64::from(fps) * 2 / 5;
        let config = EncoderConfig::new()
            .max_frame_rate(FrameRate::from_hz(fps as f32))
            .rate_control_mode(RateControlMode::Quality)
            .bitrate(BitRate::from_bps(
                u32::try_from(bits).unwrap_or(u32::MAX).min(200_000_000),
            ))
            .qp(QpRange::new(QUALITY, QUALITY))
            .skip_frames(false)
            .scene_change_detect(false)
            .background_detection(false)
            .profile(Profile::High)
            .intra_frame_period(IntraFramePeriod::from_num_frames(fps * 2))
            .vui(VuiConfig::bt709());
        let pixels = width as usize * height as usize;
        Ok(Self {
            encoder: Encoder::with_api_config(OpenH264API::from_source(), config)?,
            width,
            height,
            fps,
            planes: vec![0; pixels + pixels / 2],
            samples: Vec::new(),
            data: Vec::new(),
            sps: Vec::new(),
            pps: Vec::new(),
        })
    }

    /// Add a picture: its RGBA pixels (sRGB, 8 bits), row by row; alpha is
    /// not used.
    pub fn push(&mut self, rgba: &[u8]) -> Result<(), VideoError> {
        let (w, h) = (self.width as usize, self.height as usize);
        if rgba.len() != w * h * 4 {
            return Err(VideoError::Picture {
                found: rgba.len(),
                expected: w * h * 4,
            });
        }
        let (y, chroma) = self.planes.split_at_mut(w * h);
        let (u, v) = chroma.split_at_mut(w * h / 4);
        to_yuv(rgba, w, y, u, v);
        let picture = YUVSlices::new((y, u, v), (w, h), (w, w / 2, w / 2));
        let stream = self.encoder.encode(&picture)?;
        let start = self.data.len();
        let mut key = false;
        for layer in (0..stream.num_layers()).filter_map(|i| stream.layer(i)) {
            for unit in (0..layer.nal_count()).filter_map(|i| layer.nal_unit(i)) {
                let unit = without_start_code(unit);
                // The unit's kind (H.264 table 7-1).
                match unit.first().map(|b| b & 0x1F) {
                    Some(7) => self.sps = unit.to_vec(),
                    Some(8) => self.pps = unit.to_vec(),
                    Some(kind) => {
                        key |= kind == 5;
                        self.data
                            .extend_from_slice(&(unit.len() as u32).to_be_bytes());
                        self.data.extend_from_slice(unit);
                    }
                    None => {}
                }
            }
        }
        if self.data.len() == start {
            return Err(VideoError::Encoder("a picture was left out".into()));
        }
        self.samples.push(Sample {
            size: (self.data.len() - start) as u32,
            key,
        });
        Ok(())
    }

    /// The file.
    pub fn finish(self) -> Result<Vec<u8>, VideoError> {
        if self.sps.len() < 4 || self.pps.is_empty() {
            return Err(VideoError::Encoder("no picture".into()));
        }
        let ftyp = boxed(b"ftyp", |b| {
            b.extend_from_slice(b"isom");
            put32(b, 0x200);
            b.extend_from_slice(b"isomiso2avc1mp41");
        });
        // The index's size does not depend on where the pictures start.
        let before = ftyp.len() + self.index(0).len() + 8;
        let too_long = |_| VideoError::Encoder("the video is too long".into());
        let at = u32::try_from(before).map_err(too_long)?;
        let size = u32::try_from(self.data.len() + 8).map_err(too_long)?;
        let mut out = ftyp;
        out.extend(self.index(at));
        put32(&mut out, size);
        out.extend_from_slice(b"mdat");
        out.extend(self.data);
        Ok(out)
    }

    /// The `moov` box, the first picture at `at` in the file.
    fn index(&self, at: u32) -> Vec<u8> {
        const MOVIE_CLOCK: u32 = 1000;
        let count = self.samples.len() as u32;
        let seconds = f64::from(count) / f64::from(self.fps);
        let length = (seconds * f64::from(MOVIE_CLOCK)).round() as u32;
        let matrix = |b: &mut Vec<u8>| {
            for v in [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000] {
                put32(b, v);
            }
        };
        boxed(b"moov", |b| {
            b.extend(full(b"mvhd", 0, |b| {
                // Made and changed: not said, so that the same pictures
                // give the same file.
                for v in [0, 0, MOVIE_CLOCK, length, 0x1_0000] {
                    put32(b, v);
                }
                put16(b, 0x100);
                b.extend([0; 10]);
                matrix(b);
                b.extend([0; 24]);
                put32(b, 2);
            }));
            b.extend(boxed(b"trak", |b| {
                b.extend(full(b"tkhd", 3, |b| {
                    for v in [0, 0, 1, 0, length, 0, 0, 0, 0] {
                        put32(b, v);
                    }
                    matrix(b);
                    put32(b, self.width << 16);
                    put32(b, self.height << 16);
                }));
                b.extend(boxed(b"mdia", |b| {
                    b.extend(full(b"mdhd", 0, |b| {
                        for v in [0, 0, self.fps * TICKS, count * TICKS] {
                            put32(b, v);
                        }
                        // Language: undetermined ("und").
                        put16(b, 0x55C4);
                        put16(b, 0);
                    }));
                    b.extend(full(b"hdlr", 0, |b| {
                        put32(b, 0);
                        b.extend_from_slice(b"vide");
                        b.extend([0; 12]);
                        b.extend_from_slice(b"Video\0");
                    }));
                    b.extend(boxed(b"minf", |b| {
                        b.extend(full(b"vmhd", 1, |b| b.extend([0; 8])));
                        b.extend(boxed(b"dinf", |b| {
                            b.extend(full(b"dref", 0, |b| {
                                put32(b, 1);
                                b.extend(full(b"url ", 1, |_| {}));
                            }));
                        }));
                        b.extend(self.sample_table(at));
                    }));
                }));
            }));
        })
    }

    /// The `stbl` box: what the pictures are, how long each shows, where
    /// each lies.
    fn sample_table(&self, at: u32) -> Vec<u8> {
        let count = self.samples.len() as u32;
        boxed(b"stbl", |b| {
            b.extend(full(b"stsd", 0, |b| {
                put32(b, 1);
                b.extend(boxed(b"avc1", |b| {
                    b.extend([0; 6]);
                    put16(b, 1);
                    b.extend([0; 16]);
                    put16(b, self.width as u16);
                    put16(b, self.height as u16);
                    put32(b, 0x48_0000);
                    put32(b, 0x48_0000);
                    put32(b, 0);
                    put16(b, 1);
                    b.extend([0; 32]);
                    put16(b, 24);
                    put16(b, 0xFFFF);
                    b.extend(self.decoder_setup());
                    b.extend(boxed(b"colr", |b| {
                        // BT.709, limited range, as the stream says.
                        b.extend_from_slice(b"nclx");
                        put16(b, 1);
                        put16(b, 1);
                        put16(b, 1);
                        b.push(0);
                    }));
                }));
            }));
            b.extend(full(b"stts", 0, |b| {
                for v in [1, count, TICKS] {
                    put32(b, v);
                }
            }));
            b.extend(full(b"stss", 0, |b| {
                let keys: Vec<u32> = (1u32..)
                    .zip(&self.samples)
                    .filter(|(_, s)| s.key)
                    .map(|(n, _)| n)
                    .collect();
                put32(b, keys.len() as u32);
                for n in keys {
                    put32(b, n);
                }
            }));
            // All the pictures in one run.
            b.extend(full(b"stsc", 0, |b| {
                for v in [1, 1, count, 1] {
                    put32(b, v);
                }
            }));
            b.extend(full(b"stsz", 0, |b| {
                put32(b, 0);
                put32(b, count);
                for s in &self.samples {
                    put32(b, s.size);
                }
            }));
            b.extend(full(b"stco", 0, |b| {
                put32(b, 1);
                put32(b, at);
            }));
        })
    }

    /// The `avcC` box (ISO/IEC 14496-15, 5.3.3): the parameter sets.
    fn decoder_setup(&self) -> Vec<u8> {
        boxed(b"avcC", |b| {
            b.push(1);
            b.extend(self.sps.iter().skip(1).take(3));
            // Four bytes of length before each unit; one set of each.
            b.extend([0xFF, 0xE1]);
            put16(b, self.sps.len() as u16);
            b.extend(&self.sps);
            b.push(1);
            put16(b, self.pps.len() as u16);
            b.extend(&self.pps);
            // High profile: 4:2:0, 8 bits, no extension.
            if self.sps.get(1).is_some_and(|p| *p >= 100) {
                b.extend([0xFD, 0xF8, 0xF8, 0]);
            }
        })
    }
}

/// A unit of the stream without the zeros and the one that announce it.
fn without_start_code(unit: &[u8]) -> &[u8] {
    let zeros = unit.iter().take_while(|b| **b == 0).count();
    match unit.get(zeros) {
        Some(1) if zeros >= 2 => unit.get(zeros + 1..).unwrap_or_default(),
        _ => unit,
    }
}

/// RGBA rows of `w` pixels as BT.709 luma and chroma in the limited range
/// (ITU-R BT.709-6), the chroma of each two by two pixels averaged.
fn to_yuv(rgba: &[u8], w: usize, y: &mut [u8], u: &mut [u8], v: &mut [u8]) {
    const R: f32 = 0.2126;
    const B: f32 = 0.0722;
    const G: f32 = 1.0 - R - B;
    let rgb = |[r, g, b, _]: [u8; 4]| [r, g, b].map(f32::from);
    let luma = |[r, g, b]: [f32; 3]| R * r + G * g + B * b;
    let (pixels, _) = rgba.as_chunks::<4>();
    for (out, p) in y.iter_mut().zip(pixels) {
        *out = (16.5 + luma(rgb(*p)) * 219.0 / 255.0) as u8;
    }
    let half = w / 2;
    let chroma = u.chunks_exact_mut(half).zip(v.chunks_exact_mut(half));
    for (rows, (us, vs)) in pixels.chunks_exact(w * 2).zip(chroma) {
        let (top, bottom) = rows.split_at(w);
        let pairs = top.as_chunks::<2>().0.iter().zip(bottom.as_chunks::<2>().0);
        for ((a, b), (u, v)) in pairs.zip(us.iter_mut().zip(vs)) {
            let mut mean = [0.0f32; 3];
            for p in a.iter().chain(b) {
                for (m, c) in mean.iter_mut().zip(rgb(*p)) {
                    *m += c / 4.0;
                }
            }
            let l = luma(mean);
            let [r, _, b] = mean;
            let scale = 224.0 / 255.0;
            *u = (128.5 + (b - l) / (2.0 * (1.0 - B)) * scale) as u8;
            *v = (128.5 + (r - l) / (2.0 * (1.0 - R)) * scale) as u8;
        }
    }
}

fn put16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// A box of the file: its size, its name, what `fill` writes.
fn boxed(name: &[u8; 4], fill: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut out = vec![0; 4];
    out.extend_from_slice(name);
    fill(&mut out);
    let size = (out.len() as u32).to_be_bytes();
    for (to, from) in out.iter_mut().zip(size) {
        *to = from;
    }
    out
}

/// A box with a version (0) and flags.
fn full(name: &[u8; 4], flags: u32, fill: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    boxed(name, |b| {
        put32(b, flags);
        fill(b);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use openh264::decoder::Decoder;
    use openh264::formats::YUVSource;

    /// What follows the box named `name`'s header, wherever it is.
    fn inside<'a>(file: &'a [u8], name: &[u8; 4]) -> &'a [u8] {
        let at = file.windows(4).position(|w| w == name).unwrap();
        let size = u32::from_be_bytes(file[at - 4..at].try_into().unwrap()) as usize;
        &file[at + 4..at - 4 + size]
    }

    fn word(b: &[u8], i: usize) -> usize {
        u32::from_be_bytes(b[i * 4..i * 4 + 4].try_into().unwrap()) as usize
    }

    /// A grey picture with a red square, `x` pixels from the left.
    fn picture(w: usize, h: usize, x: usize) -> Vec<u8> {
        let mut out = Vec::new();
        for row in 0..h {
            for col in 0..w {
                let red = (x..x + 32).contains(&col) && (16..48).contains(&row);
                out.extend(if red {
                    [200, 30, 40, 255]
                } else {
                    [190, 190, 190, 255]
                });
            }
        }
        out
    }

    #[test]
    fn the_pictures_come_back() {
        let (w, h, n) = (160, 90, 70);
        let mut video = Mp4::new(w, h, 30).unwrap();
        for i in 0..n {
            video.push(&picture(w as usize, h as usize, i)).unwrap();
        }
        let file = video.finish().unwrap();
        assert_eq!(&file[4..8], b"ftyp");
        // The index comes first, and says where the pictures are.
        let sizes = inside(&file, b"stsz");
        assert_eq!(word(sizes, 2), n);
        assert_eq!(word(inside(&file, b"mdhd"), 3), 30 * 512);
        assert_eq!(word(inside(&file, b"mdhd"), 4), n * 512);
        // A key picture every two seconds.
        let keys = inside(&file, b"stss");
        assert_eq!((word(keys, 1), word(keys, 2), word(keys, 3)), (2, 1, 61));
        let mut at = word(inside(&file, b"stco"), 2);
        assert_eq!(&file[at - 4..at], b"mdat");

        // Read back as a player does.
        let start = [0u8, 0, 0, 1];
        let setup = inside(&file, b"avcC");
        let sps = usize::from(u16::from_be_bytes([setup[6], setup[7]]));
        let pps_at = 8 + sps + 3;
        let pps = usize::from(u16::from_be_bytes([setup[pps_at - 2], setup[pps_at - 1]]));
        let sets = [
            &start[..],
            &setup[8..8 + sps],
            &start[..],
            &setup[pps_at..pps_at + pps],
        ]
        .concat();
        let mut decoder = Decoder::new().unwrap();
        decoder.decode(&sets).unwrap();
        for i in 0..n {
            let end = at + word(sizes, 3 + i);
            let mut stream = Vec::new();
            while at < end {
                let len = u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
                stream.extend(start);
                stream.extend(&file[at + 4..at + 4 + len]);
                at += 4 + len;
            }
            assert_eq!(at, end);
            let shown = decoder.decode(&stream).unwrap().unwrap();
            assert_eq!(shown.dimensions(), (160, 90));
            let (sy, su, sv) = shown.strides();
            let at = |x: usize, row: usize| {
                let c = |plane: &[u8], stride: usize| i32::from(plane[row / 2 * stride + x / 2]);
                [
                    i32::from(shown.y()[row * sy + x]),
                    c(shown.u(), su),
                    c(shown.v(), sv),
                ]
            };
            // BT.709: the grey, and the red in the middle of the square.
            for (got, want) in [
                (at(150, 80), [179, 128, 128]),
                (at(i + 16, 32), [73, 111, 200]),
            ] {
                for (g, w) in got.iter().zip(want) {
                    assert!((g - w).abs() <= 4, "picture {i}: {got:?}, not {want:?}");
                }
            }
        }
        assert_eq!(at, file.len());
    }

    #[test]
    fn odd_sizes_are_refused() {
        assert!(size_fits(1920, 1080) && size_fits(1080, 1920) && size_fits(2160, 3840));
        for (w, h) in [(1921, 1080), (0, 0), (8, 8), (4096, 2160), (2200, 2200)] {
            assert!(matches!(Mp4::new(w, h, 30), Err(VideoError::Size { .. })));
        }
        let mut video = Mp4::new(64, 64, 30).unwrap();
        assert!(video.push(&[0; 16]).is_err());
        assert!(video.finish().is_err());
    }
}
