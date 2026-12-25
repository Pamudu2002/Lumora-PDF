//! Gives pictures only as many pixels as their size on the page needs, and packs them tighter.

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use image::imageops::{FilterType, resize};
use image::{ExtendedColorType, GrayImage, ImageBuffer, ImageFormat, ImageReader, RgbImage};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use super::super::store::{ObjectStore, is_name};
use super::usage::Usage;
use crate::error::EngineError;
use crate::pages::{CompressPreset, Progress};

/// Pictures smaller than this are left alone: icons gain nothing and lose their edges.
const MIN_BYTES: usize = 4 * 1024;
const MIN_SIDE: u32 = 32;
/// Largest picture unpacked.
const MAX_PIXELS: u64 = 120_000_000;
/// Pictures worked on at the same time. Each can need a few hundred megabytes.
const MAX_THREADS: usize = 4;

struct Target {
    /// Pixels per inch to keep.
    dpi: f64,
    /// JPEG quality, 1 to 100.
    quality: u8,
    /// Packs a JPEG again even when its size in pixels stays.
    repack: bool,
}

impl Target {
    fn of(preset: CompressPreset) -> Self {
        match preset {
            CompressPreset::HighQuality => Self {
                dpi: 300.0,
                quality: 88,
                repack: false,
            },
            CompressPreset::Balanced => Self {
                dpi: 150.0,
                quality: 75,
                repack: true,
            },
            CompressPreset::Smallest => Self {
                dpi: 96.0,
                quality: 55,
                repack: true,
            },
        }
    }
}

/// Makes pictures smaller. Returns how many.
pub(super) fn reduce(
    document: &mut Document,
    usage: &Usage,
    preset: CompressPreset,
    progress: Progress<'_>,
) -> Result<u32, EngineError> {
    let target = Target::of(preset);
    let jobs: Vec<Job> = jobs(document, usage);
    let total = jobs.len() as u32 + 1;
    let (next, done, stopped) = (
        AtomicUsize::new(0),
        AtomicU32::new(0),
        AtomicBool::new(false),
    );
    let results: Mutex<Vec<(ObjectId, Stream)>> = Mutex::default();
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get().saturating_sub(1))
        .clamp(1, MAX_THREADS);
    {
        let document = &*document;
        let work = || {
            while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                if !progress(done.load(Ordering::Relaxed), total) {
                    stopped.store(true, Ordering::Relaxed);
                }
                if stopped.load(Ordering::Relaxed) {
                    return;
                }
                // Decoders read untrusted data; a panic only means that the picture stays.
                let smaller = catch_unwind(AssertUnwindSafe(|| job.run(document, &target)));
                if let Ok(Some(stream)) = smaller {
                    results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push((job.id, stream));
                }
                done.fetch_add(1, Ordering::Relaxed);
            }
        };
        std::thread::scope(|scope| {
            for _ in 0..threads {
                scope.spawn(work);
            }
        });
    }
    if stopped.load(Ordering::Relaxed) || !progress(total - 1, total) {
        return Err(EngineError::Cancelled);
    }
    let results = results.into_inner().unwrap_or_else(|e| e.into_inner());
    let count = results.len() as u32;
    for (id, stream) in results {
        document.objects.insert(id, stream.into());
    }
    Ok(count)
}

struct Job {
    id: ObjectId,
    /// Size on the page in points; `None` when it isn't known.
    shown: Option<(f64, f64)>,
    /// True for the transparency of another picture.
    mask: bool,
}

fn jobs(document: &Document, usage: &Usage) -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    let mut masks: BTreeSet<ObjectId> = BTreeSet::new();
    let ids = usage.pictures.keys().chain(&usage.unsized_pictures);
    for id in ids.copied().collect::<BTreeSet<_>>() {
        // Without the whole story a picture may be shown larger somewhere else.
        let shown = usage
            .pictures
            .get(&id)
            .filter(|_| usage.complete && !usage.unsized_pictures.contains(&id))
            .copied();
        jobs.push(Job {
            id,
            shown,
            mask: false,
        });
        let mask = document
            .object(id)
            .and_then(|o| o.as_stream().ok())
            .and_then(|s| s.dict.get(b"SMask").ok()?.as_reference().ok());
        // A mask that several pictures share would need the largest of their sizes.
        if let Some(mask) = mask
            && masks.insert(mask)
        {
            jobs.push(Job {
                id: mask,
                shown,
                mask: true,
            });
        } else if let Some(mask) = mask
            && let Some(job) = jobs.iter_mut().find(|job| job.id == mask)
        {
            job.shown = job
                .shown
                .zip(shown)
                .map(|(a, b)| (a.0.max(b.0), a.1.max(b.1)));
        }
    }
    jobs
}

/// Samples of a picture, 8 bits each.
enum Pixels {
    Gray(GrayImage),
    Color(RgbImage),
}

impl Pixels {
    fn size(&self) -> (u32, u32) {
        match self {
            Self::Gray(image) => image.dimensions(),
            Self::Color(image) => image.dimensions(),
        }
    }

    fn resized(self, (width, height): (u32, u32)) -> Self {
        match self {
            Self::Gray(image) => Self::Gray(resize(&image, width, height, FilterType::Triangle)),
            Self::Color(image) => Self::Color(resize(&image, width, height, FilterType::Triangle)),
        }
    }

    fn samples(&self) -> &[u8] {
        match self {
            Self::Gray(image) => image.as_raw(),
            Self::Color(image) => image.as_raw(),
        }
    }

    fn jpeg(&self, quality: u8) -> Option<Vec<u8>> {
        let (width, height) = self.size();
        let kind = match self {
            Self::Gray(_) => ExtendedColorType::L8,
            Self::Color(_) => ExtendedColorType::Rgb8,
        };
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, quality)
            .encode(self.samples(), width, height, kind)
            .ok()?;
        Some(bytes)
    }

    /// True for drawings and screenshots with few colors, which JPEG would smear.
    fn is_drawing(&self) -> bool {
        const FEW: usize = 256;
        let mut colors = BTreeSet::new();
        let step = if matches!(self, Self::Gray(_)) { 1 } else { 3 };
        if step == 1 {
            // Every gray picture has few shades; look for ones with next to none.
            let shades: BTreeSet<&u8> = self.samples().iter().collect();
            return shades.len() <= 16;
        }
        self.samples().chunks_exact(step).all(|pixel| {
            colors.insert(pixel);
            colors.len() <= FEW
        })
    }
}

impl Job {
    /// The picture with less data; `None` when it stays as it is.
    fn run(&self, document: &Document, target: &Target) -> Option<Stream> {
        let stream = document.object(self.id)?.as_stream().ok()?;
        if stream.content.len() < MIN_BYTES {
            return None;
        }
        let was_jpeg = is_jpeg(&stream.dict);
        let size = (
            number(document, &stream.dict, b"Width")?,
            number(document, &stream.dict, b"Height")?,
        );
        let wanted = self.pixels(size, target.dpi);
        if wanted.is_none() && ((was_jpeg && !target.repack) || self.mask) {
            return None;
        }
        let channels = channels(document, &stream.dict)?;
        let pixels = decode(stream, was_jpeg, size, channels)?;
        let drawing = !was_jpeg && pixels.is_drawing();
        let pixels = match wanted {
            Some(wanted) => pixels.resized(wanted),
            None => pixels,
        };

        let mut dict = stream.dict.clone();
        for key in [&b"DecodeParms"[..], b"Filter", b"Length"] {
            dict.remove(key);
        }
        let (width, height) = pixels.size();
        dict.set("Width", i64::from(width));
        dict.set("Height", i64::from(height));
        let jpeg = if self.mask || drawing {
            None
        } else {
            pixels.jpeg(target.quality)
        };
        let result = match jpeg {
            // Pictures that were kept exactly only turn into JPEGs when that pays off.
            Some(jpeg) if was_jpeg || jpeg.len() * 10 < stream.content.len() * 7 => {
                dict.set("Filter", "DCTDecode");
                Stream::new(dict, jpeg).with_compression(false)
            }
            _ if was_jpeg => return None,
            _ => {
                let mut packed = Stream::new(dict, pixels.samples().to_vec());
                packed.compress().ok()?;
                packed
            }
        };
        // Losing quality for a few percent isn't worth it.
        (result.content.len() * 10 < stream.content.len() * 9).then_some(result)
    }

    /// The size in pixels a picture should get; `None` when it has no more than it needs.
    fn pixels(&self, (width, height): (u32, u32), dpi: f64) -> Option<(u32, u32)> {
        let (w, h) = self.shown?;
        if width.min(height) < MIN_SIDE || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let needed = |points: f64| points / 72.0 * dpi;
        // The sharper direction decides, so nothing gets less than it needs.
        let scale = (needed(w) / f64::from(width)).max(needed(h) / f64::from(height));
        // A little more than needed isn't worth the blur.
        if scale > 0.8 {
            return None;
        }
        let side = |pixels: u32| ((f64::from(pixels) * scale).ceil() as u32).clamp(1, pixels);
        Some((side(width), side(height)))
    }
}

fn number(document: &Document, dict: &Dictionary, key: &[u8]) -> Option<u32> {
    let value = document.entry(dict, key).as_i64().ok()?;
    u32::try_from(value).ok().filter(|v| *v > 0)
}

fn is_jpeg(dict: &Dictionary) -> bool {
    match dict.get(b"Filter") {
        Ok(Object::Name(name)) => name == b"DCTDecode",
        Ok(Object::Array(names)) => {
            matches!(names.as_slice(), [Object::Name(name)] if name == b"DCTDecode")
        }
        _ => false,
    }
}

/// Samples per pixel; `None` for pictures that are left alone, e.g. ones in print colors.
fn channels(document: &Document, dict: &Dictionary) -> Option<u8> {
    let odd = document
        .entry(dict, b"ImageMask")
        .as_bool()
        .unwrap_or(false)
        || number(document, dict, b"BitsPerComponent") != Some(8)
        || dict.has(b"Decode")
        || dict.has(b"Matte")
        // A color that stands for "transparent" wouldn't survive.
        || matches!(document.entry(dict, b"Mask"), Object::Array(_));
    if odd {
        return None;
    }
    match document.entry(dict, b"ColorSpace") {
        Object::Name(name) => match name.as_slice() {
            b"DeviceGray" | b"CalGray" | b"G" => Some(1),
            b"DeviceRGB" | b"CalRGB" | b"RGB" => Some(3),
            _ => None,
        },
        Object::Array(space) => match space.first()?.as_name().ok()? {
            b"CalGray" => Some(1),
            b"CalRGB" => Some(3),
            b"ICCBased" => {
                let profile = document.resolve(space.get(1)?).as_stream().ok()?;
                match number(document, &profile.dict, b"N")? {
                    1 => Some(1),
                    3 => Some(3),
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

fn decode(
    stream: &Stream,
    is_jpeg: bool,
    (width, height): (u32, u32),
    channels: u8,
) -> Option<Pixels> {
    let count = u64::from(width) * u64::from(height);
    if count > MAX_PIXELS {
        return None;
    }
    if is_jpeg {
        let mut reader =
            ImageReader::with_format(std::io::Cursor::new(&stream.content), ImageFormat::Jpeg);
        reader.no_limits();
        let image = reader.decode().ok()?;
        if (image.width(), image.height()) != (width, height) {
            return None;
        }
        return match (channels, image.color().channel_count()) {
            (1, 1) => Some(Pixels::Gray(image.into_luma8())),
            (3, 3) => Some(Pixels::Color(image.into_rgb8())),
            _ => None,
        };
    }
    if [
        &b"JPXDecode"[..],
        b"CCITTFaxDecode",
        b"JBIG2Decode",
        b"DCTDecode",
    ]
    .iter()
    .any(|name| {
        is_name(&stream.dict, b"Filter", name)
            || stream.filters().is_ok_and(|filters| filters.contains(name))
    }) {
        return None;
    }
    let length = usize::try_from(count * u64::from(channels)).ok()?;
    let mut samples = if stream.dict.has(b"Filter") {
        stream.decompressed_content_with_limit(length + 4096).ok()?
    } else {
        stream.content.clone()
    };
    if samples.len() < length {
        return None;
    }
    samples.truncate(length);
    if channels == 1 {
        ImageBuffer::from_raw(width, height, samples).map(Pixels::Gray)
    } else {
        ImageBuffer::from_raw(width, height, samples).map(Pixels::Color)
    }
}
