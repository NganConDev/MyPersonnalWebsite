//! Safe ingest of uploaded bytes (005 R7, FR-016, FR-017, SC-003). Pure CPU work on bytes with
//! no database or file-system access: run it inside `spawn_blocking`.
//!
//! Order: size cap (also enforced while streaming via [`SizeCap`]) → magic-byte sniff → for
//! images a header-only dimension check, then a limited decode and a full **re-encode** (every
//! metadata block is dropped; ICC profiles are dropped, not converted) → WebP variants; for PDFs
//! a bounded parse, refuse encrypted files and active or embedded content, strip metadata and
//! automatic actions, prune unreachable objects, save (security review F1, F2, F3, F9).
//!
//! Routes call this through [`super::pool::IngestPool`], which bounds concurrency and turns a
//! panic into `corrupt` (F3, F12).

use std::collections::BTreeSet;
use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use lopdf::{DecompressError, Dictionary, Document, LoadOptions, Object, ObjectId};
use sha2::{Digest, Sha256};

use super::sniff::{Sniffed, sniff};
use crate::core::error::MediaRefusal;

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_LONG_EDGE: u32 = 8_000;
pub const MAX_PIXELS: u64 = 40_000_000;
pub const MAX_DECODE_ALLOC: u64 = 512 * 1024 * 1024;
pub const VARIANT_WIDTHS: [u32; 5] = [320, 640, 960, 1_280, 1_920];
const JPEG_QUALITY: u8 = 90;

/// Running size check for a streamed upload: call [`admit`](Self::admit) with every chunk and
/// stop reading at the first `Err` (rejects at `MAX_BYTES + 1` without buffering more).
#[derive(Debug)]
pub struct SizeCap {
    max: usize,
    seen: usize,
}

impl SizeCap {
    pub fn new(max: usize) -> Self {
        Self { max, seen: 0 }
    }

    pub fn standard() -> Self {
        Self::new(MAX_BYTES)
    }

    pub fn admit(&mut self, chunk_len: usize) -> Result<(), MediaRefusal> {
        self.seen = self.seen.saturating_add(chunk_len);
        if self.seen > self.max {
            Err(MediaRefusal::Size)
        } else {
            Ok(())
        }
    }

    pub fn seen(&self) -> usize {
        self.seen
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Document,
}

#[derive(Debug)]
pub struct Variant {
    pub width: u32,
    pub height: u32,
    /// WebP bytes.
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct Ingested {
    pub kind: Kind,
    pub content_type: &'static str,
    /// Re-encoded image or rewritten PDF; this is what is stored and served.
    pub master: Vec<u8>,
    /// SHA-256 of `master` (goes into public URLs).
    pub sha256: [u8; 32],
    /// Images only; after applying EXIF orientation.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub variants: Vec<Variant>,
}

pub fn ingest(bytes: &[u8]) -> Result<Ingested, MediaRefusal> {
    if bytes.len() > MAX_BYTES {
        return Err(MediaRefusal::Size);
    }
    let sniffed = sniff(bytes).ok_or(MediaRefusal::Type)?;
    if sniffed.is_image() {
        ingest_image(bytes, sniffed)
    } else {
        ingest_pdf(bytes)
    }
}

pub(crate) fn digest(master: &[u8]) -> [u8; 32] {
    Sha256::digest(master).into()
}

// ---------------------------------------------------------------- images

fn format_of(s: Sniffed) -> ImageFormat {
    match s {
        Sniffed::Jpeg => ImageFormat::Jpeg,
        Sniffed::Png => ImageFormat::Png,
        _ => ImageFormat::WebP,
    }
}

fn check_dimensions(w: u32, h: u32) -> Result<(), MediaRefusal> {
    if w == 0 || h == 0 {
        return Err(MediaRefusal::Corrupt);
    }
    if w.max(h) > MAX_LONG_EDGE || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(MediaRefusal::Dimensions);
    }
    Ok(())
}

fn ingest_image(bytes: &[u8], sniffed: Sniffed) -> Result<Ingested, MediaRefusal> {
    let format = format_of(sniffed);
    // The JPEG decoder tolerates a missing scan (it pads), so insist on the end-of-image marker:
    // a file with a valid head and HTML where the scan belongs is corrupt, not an image.
    if sniffed == Sniffed::Jpeg && !bytes.windows(2).any(|w| w == [0xFF, 0xD9]) {
        return Err(MediaRefusal::Corrupt);
    }

    // Header-only: nothing is decoded, so a decompression bomb costs nothing here.
    let (hw, hh) = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|_| MediaRefusal::Corrupt)?;
    check_dimensions(hw, hh)?;

    let limits = {
        let mut l = Limits::default();
        l.max_image_width = Some(MAX_LONG_EDGE);
        l.max_image_height = Some(MAX_LONG_EDGE);
        l.max_alloc = Some(MAX_DECODE_ALLOC);
        l
    };
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format)
        .into_decoder()
        .map_err(|_| MediaRefusal::Corrupt)?;
    decoder
        .set_limits(limits)
        .map_err(|_| MediaRefusal::Dimensions)?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| MediaRefusal::Corrupt)?;
    img.apply_orientation(orientation);

    let master = encode_master(&img, sniffed)?;
    let variants = make_variants(&img)?;
    Ok(Ingested {
        kind: Kind::Image,
        content_type: sniffed.content_type(),
        sha256: digest(&master),
        master,
        width: Some(img.width()),
        height: Some(img.height()),
        variants,
    })
}

fn encode_master(img: &DynamicImage, sniffed: Sniffed) -> Result<Vec<u8>, MediaRefusal> {
    let mut out = Vec::new();
    match sniffed {
        Sniffed::Jpeg => {
            let rgb = DynamicImage::ImageRgb8(img.to_rgb8());
            rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY))
        }
        Sniffed::Png => img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png),
        _ => encode_webp(img, &mut out),
    }
    .map_err(|_| MediaRefusal::Corrupt)?;
    Ok(out)
}

/// Lossless WebP (the only encoder the `image` crate ships). Normalised to 8-bit RGB(A).
fn encode_webp(img: &DynamicImage, out: &mut Vec<u8>) -> image::ImageResult<()> {
    let norm = if img.color().has_alpha() {
        DynamicImage::ImageRgba8(img.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(img.to_rgb8())
    };
    norm.write_with_encoder(image::codecs::webp::WebPEncoder::new_lossless(out))
}

/// Widths from `VARIANT_WIDTHS` that do not exceed the original; an image narrower than the
/// smallest width gets a single variant at its own width. Never upscaled.
fn variant_widths(original: u32) -> Vec<u32> {
    let mut widths: Vec<u32> = VARIANT_WIDTHS
        .into_iter()
        .filter(|w| *w <= original)
        .collect();
    if widths.is_empty() {
        widths.push(original);
    }
    widths
}

fn make_variants(img: &DynamicImage) -> Result<Vec<Variant>, MediaRefusal> {
    let (w, h) = (img.width(), img.height());
    let mut resizer = Resizer::new(img);
    variant_widths(w)
        .into_iter()
        .map(|vw| {
            let scaled = if vw == w {
                img.clone()
            } else {
                let vh = (u64::from(h) * u64::from(vw) + u64::from(w) / 2) / u64::from(w);
                resizer.resize(vw, u32::try_from(vh).unwrap_or(1).max(1))
            };
            let mut bytes = Vec::new();
            encode_webp(&scaled, &mut bytes).map_err(|_| MediaRefusal::Corrupt)?;
            Ok(Variant {
                width: scaled.width(),
                height: scaled.height(),
                bytes,
            })
        })
        .collect()
}

/// Lanczos3 variant resizes with `fast_image_resize` (005 T043: about 10x faster than
/// `image::imageops::resize`, output within ±1–2 levels of it). The crate picks its backend at
/// run time — AVX2 or SSE4.1 on x86-64, NEON on aarch64, plain Rust on any other CPU — so no CPU
/// is unsupported. The source is converted once to 8-bit RGB or RGBA, the form every variant is
/// encoded in. Should the crate ever refuse, the variant falls back to `image`'s resize.
struct Resizer<'a> {
    img: &'a DynamicImage,
    src: Option<fast_image_resize::images::Image<'static>>,
    pixel: fast_image_resize::PixelType,
    inner: fast_image_resize::Resizer,
}

impl<'a> Resizer<'a> {
    fn new(img: &'a DynamicImage) -> Self {
        use fast_image_resize::PixelType;
        let (raw, pixel) = if img.color().has_alpha() {
            (img.to_rgba8().into_raw(), PixelType::U8x4)
        } else {
            (img.to_rgb8().into_raw(), PixelType::U8x3)
        };
        let src =
            fast_image_resize::images::Image::from_vec_u8(img.width(), img.height(), raw, pixel)
                .ok();
        Self {
            img,
            src,
            pixel,
            inner: fast_image_resize::Resizer::new(),
        }
    }

    fn resize(&mut self, w: u32, h: u32) -> DynamicImage {
        match self.fast(w, h) {
            Some(out) => out,
            None => {
                tracing::warn!(
                    w,
                    h,
                    "media: SIMD resize refused; using the reference resize"
                );
                reference_resize(self.img, w, h)
            }
        }
    }

    fn fast(&mut self, w: u32, h: u32) -> Option<DynamicImage> {
        use fast_image_resize::{FilterType as F, ResizeAlg, ResizeOptions, images::Image};
        let src = self.src.as_ref()?;
        let mut dst = Image::new(w, h, self.pixel);
        // Straight (not premultiplied) alpha, as `image`'s resize does: same semantics as before.
        let options = ResizeOptions::new()
            .resize_alg(ResizeAlg::Convolution(F::Lanczos3))
            .use_alpha(false);
        self.inner.resize(src, &mut dst, &options).ok()?;
        let raw = dst.into_vec();
        Some(if self.pixel == fast_image_resize::PixelType::U8x4 {
            DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w, h, raw)?)
        } else {
            DynamicImage::ImageRgb8(image::RgbImage::from_raw(w, h, raw)?)
        })
    }
}

/// The previous resize (`image`, Lanczos3): the fallback, and the reference tests compare with.
fn reference_resize(img: &DynamicImage, w: u32, h: u32) -> DynamicImage {
    img.resize_exact(w, h, FilterType::Lanczos3)
}

// ---------------------------------------------------------------- PDF

/// Name tokens (decoded, without `/`) that make a PDF unsafe to serve: script, launch,
/// encryption, XFA forms, embedded files and actions that reach outside the document (security
/// review F1). Refused whether they appear as a key or as a value.
const UNSAFE_NAMES: [&[u8]; 13] = [
    b"JS",
    b"JavaScript",
    b"Launch",
    b"Encrypt",
    b"XFA",
    b"EmbeddedFile",
    b"EmbeddedFiles",
    b"FileAttachment",
    b"RichMedia",
    b"SubmitForm",
    b"ImportData",
    b"GoToR",
    b"GoToE",
];

/// Keys removed from every dictionary: automatic actions (`OpenAction`, `AA`; F1) and
/// metadata or private application data (F2).
const STRIPPED_KEYS: [&[u8]; 5] = [b"OpenAction", b"AA", b"Metadata", b"PieceInfo", b"Thumb"];

/// Markup annotation subtypes (ISO 32000-1 § 12.5.6.2): their `/T` is the author's name. A
/// form field's `/T` is its name and is kept.
const MARKUP_SUBTYPES: [&[u8]; 17] = [
    b"Text",
    b"FreeText",
    b"Line",
    b"Square",
    b"Circle",
    b"Polygon",
    b"PolyLine",
    b"Highlight",
    b"Underline",
    b"Squiggly",
    b"StrikeOut",
    b"Stamp",
    b"Caret",
    b"Ink",
    b"FileAttachment",
    b"Sound",
    b"Redact",
];

/// Largest size any one stream may inflate to while the PDF is loaded (lopdf's default is
/// 256 MiB), and the budget for all object and cross-reference streams together (F3).
pub const PDF_MAX_STREAM_INFLATE: usize = 32 * 1024 * 1024;
pub const PDF_MAX_TOTAL_INFLATE: usize = 32 * 1024 * 1024;
/// More objects than a résumé or portfolio PDF plausibly has.
pub const PDF_MAX_OBJECTS: usize = 50_000;

/// What object streams are renamed to during the measuring pass, so lopdf keeps them
/// compressed instead of expanding them.
const DEFERRED_OBJSTM: &[u8] = b"NNKDeferredObjStm";

fn is_pdf_delimiter(c: u8) -> bool {
    matches!(
        c,
        b'\0'
            | b'\t'
            | b'\n'
            | 0x0C
            | b'\r'
            | b' '
            | b'('
            | b')'
            | b'<'
            | b'>'
            | b'['
            | b']'
            | b'{'
            | b'}'
            | b'/'
            | b'%'
    )
}

/// End (exclusive) of the literal string starting at `bytes[start] == b'('`, honouring nesting
/// and backslash escapes; `None` if it never closes.
fn literal_string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn hex_val(c: u8) -> Option<u8> {
    (c as char).to_digit(16).and_then(|d| u8::try_from(d).ok())
}

/// Every `/Name` token in the raw bytes, with `#xx` escapes decoded (F9). Literal strings are
/// skipped so that a URL such as `(https://example.com/JS)` is not a name; an unbalanced `(`
/// is not treated as a string. This is defence in depth: the parsed-object check is
/// authoritative (lopdf decodes `#xx` itself), but this scan also refuses an encrypted file
/// before anything else is parsed.
fn raw_names(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut names = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => match literal_string_end(bytes, i) {
                Some(end) => i = end,
                None => i += 1,
            },
            b'/' => {
                let mut name = Vec::new();
                i += 1;
                while i < bytes.len() && !is_pdf_delimiter(bytes[i]) {
                    let c = bytes[i];
                    let escaped = (c == b'#')
                        .then(|| Some((hex_val(*bytes.get(i + 1)?)?, hex_val(*bytes.get(i + 2)?)?)))
                        .flatten();
                    if let Some((hi, lo)) = escaped {
                        name.push(hi << 4 | lo);
                        i += 3;
                    } else {
                        name.push(c);
                        i += 1;
                    }
                }
                names.push(name);
            }
            _ => i += 1,
        }
    }
    names
}

fn raw_has_unsafe_name(bytes: &[u8]) -> bool {
    raw_names(bytes)
        .iter()
        .any(|n| UNSAFE_NAMES.contains(&n.as_slice()))
}

fn object_is_unsafe(obj: &Object) -> bool {
    let is_bad = |n: &[u8]| UNSAFE_NAMES.contains(&n);
    match obj {
        Object::Name(n) => is_bad(n),
        Object::Array(items) => items.iter().any(object_is_unsafe),
        Object::Dictionary(d) => d.iter().any(|(k, v)| is_bad(k) || object_is_unsafe(v)),
        Object::Stream(s) => s.dict.iter().any(|(k, v)| is_bad(k) || object_is_unsafe(v)),
        _ => false,
    }
}

fn load_error(e: lopdf::Error) -> MediaRefusal {
    match e {
        lopdf::Error::Decompress(DecompressError::MemoryLimitExceeded { .. }) => {
            MediaRefusal::PdfUnsafe
        }
        _ => MediaRefusal::Corrupt,
    }
}

/// Load filter for the measuring pass: object streams stay compressed (see [`load_pdf`]).
/// lopdf keeps the object as mutated here for top-level objects and the returned one for
/// object-stream members, so both must be the same.
fn defer_object_streams(id: ObjectId, obj: &mut Object) -> Option<(ObjectId, Object)> {
    if let Object::Stream(s) = obj
        && s.dict.has_type(b"ObjStm")
    {
        s.dict.set("Type", Object::Name(DEFERRED_OBJSTM.to_vec()));
    }
    Some((id, obj.clone()))
}

/// Loads with decompression bounded per stream *and* in total (F3). lopdf only bounds single
/// streams, so a first pass keeps object streams compressed and inflates each against what is
/// left of the total budget (freeing it at once); only then is the document really loaded.
/// Content streams are never inflated: the rewrite copies them as they are.
fn load_pdf(bytes: &[u8]) -> Result<Document, MediaRefusal> {
    let probe = Document::load_mem_with_options(
        bytes,
        LoadOptions {
            filter: Some(defer_object_streams),
            max_decompressed_size: Some(PDF_MAX_STREAM_INFLATE),
            ..LoadOptions::default()
        },
    )
    .map_err(load_error)?;
    let mut budget = PDF_MAX_TOTAL_INFLATE;
    for obj in probe.objects.values() {
        if let Object::Stream(s) = obj
            && (s.dict.has_type(DEFERRED_OBJSTM) || s.dict.has_type(b"XRef"))
        {
            let inflated = s
                .decompressed_content_with_limit(budget.min(PDF_MAX_STREAM_INFLATE))
                .map_err(load_error)?
                .len();
            budget = budget.saturating_sub(inflated);
        }
    }
    drop(probe);

    let doc = Document::load_mem_with_options(
        bytes,
        LoadOptions::with_max_decompressed_size(PDF_MAX_STREAM_INFLATE),
    )
    .map_err(load_error)?;
    if doc.objects.len() > PDF_MAX_OBJECTS {
        return Err(MediaRefusal::PdfUnsafe);
    }
    Ok(doc)
}

fn dict_of(obj: &Object) -> Option<&Dictionary> {
    match obj {
        Object::Dictionary(d) => Some(d),
        Object::Stream(s) => Some(&s.dict),
        _ => None,
    }
}

fn name_is(d: &Dictionary, key: &[u8], value: &[u8]) -> bool {
    matches!(d.get(key), Ok(Object::Name(n)) if n == value)
}

/// Removes metadata and automatic actions from one object, recursing into inline
/// dictionaries and arrays, and drops entries that point at a deleted object.
fn scrub(obj: &mut Object, doomed: &BTreeSet<ObjectId>) {
    match obj {
        Object::Dictionary(d) => scrub_dict(d, doomed),
        Object::Stream(s) => scrub_dict(&mut s.dict, doomed),
        Object::Array(items) => {
            for item in items.iter_mut() {
                if matches!(item, Object::Reference(r) if doomed.contains(r)) {
                    *item = Object::Null;
                } else {
                    scrub(item, doomed);
                }
            }
        }
        _ => {}
    }
}

fn scrub_dict(d: &mut Dictionary, doomed: &BTreeSet<ObjectId>) {
    for key in STRIPPED_KEYS {
        d.remove(key);
    }
    // An annotation: `/Type /Annot` is optional, `/Rect` and `/Subtype` are not.
    if d.has(b"Rect")
        && let Ok(Object::Name(subtype)) = d.get(b"Subtype")
    {
        let markup = MARKUP_SUBTYPES.contains(&subtype.as_slice());
        d.remove(b"M");
        if markup {
            d.remove(b"T");
            d.remove(b"CreationDate");
        }
    }
    let dangling: Vec<Vec<u8>> = d
        .iter()
        .filter(|(_, v)| matches!(v, Object::Reference(r) if doomed.contains(r)))
        .map(|(k, _)| k.clone())
        .collect();
    for key in dangling {
        d.remove(&key);
    }
    for (_, v) in d.iter_mut() {
        scrub(v, doomed);
    }
}

/// FR-017 / F2: the trailer keeps only `/Root` (no `/Info`, `/ID`); `/Metadata` streams, XML
/// streams, page thumbnails, `/PieceInfo`, annotation authors and dates and automatic actions
/// are removed; then everything no longer reachable from `/Root` is pruned, which also drops
/// the Info dictionaries of earlier revisions of an incrementally updated file.
fn strip_pdf(doc: &mut Document) -> Result<(), MediaRefusal> {
    let root = doc
        .trailer
        .get(b"Root")
        .map_err(|_| MediaRefusal::Corrupt)?
        .clone();
    let mut doomed = BTreeSet::new();
    for (id, obj) in &doc.objects {
        if let Some(d) = dict_of(obj)
            && (name_is(d, b"Type", b"Metadata")
                || (matches!(obj, Object::Stream(_)) && name_is(d, b"Subtype", b"XML")))
        {
            doomed.insert(*id);
        }
    }
    doc.trailer = Dictionary::new();
    doc.trailer.set("Root", root);
    for obj in doc.objects.values_mut() {
        scrub(obj, &doomed);
    }
    for id in &doomed {
        doc.objects.remove(id);
    }
    doc.prune_objects();
    Ok(())
}

fn ingest_pdf(bytes: &[u8]) -> Result<Ingested, MediaRefusal> {
    if raw_has_unsafe_name(bytes) {
        return Err(MediaRefusal::PdfUnsafe);
    }
    let mut doc = load_pdf(bytes)?;
    if doc.is_encrypted() || doc.was_encrypted() || doc.trailer.has(b"Encrypt") {
        return Err(MediaRefusal::PdfUnsafe);
    }
    // Script reachable through `/OpenAction` or `/AA` is refused here, before those keys are
    // stripped: every object is checked, referenced or not.
    if doc.objects.values().any(object_is_unsafe)
        || doc.trailer.iter().any(|(_, v)| object_is_unsafe(v))
    {
        return Err(MediaRefusal::PdfUnsafe);
    }
    strip_pdf(&mut doc)?;

    let mut master = Vec::new();
    doc.save_to(&mut master)
        .map_err(|_| MediaRefusal::Corrupt)?;
    // Defence in depth: the result must still be a PDF and carry no unsafe names.
    if sniff(&master) != Some(Sniffed::Pdf) {
        return Err(MediaRefusal::Corrupt);
    }
    if raw_has_unsafe_name(&master) {
        return Err(MediaRefusal::PdfUnsafe);
    }
    Ok(Ingested {
        kind: Kind::Document,
        content_type: Sniffed::Pdf.content_type(),
        sha256: digest(&master),
        master,
        width: None,
        height: None,
        variants: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/media")
    }

    /// Deterministic test images: smooth RGB with fine detail, and RGBA with hard and partial
    /// transparency.
    fn resize_sources() -> [(&'static str, DynamicImage); 2] {
        let mut seed = 7u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let rgb = image::RgbImage::from_fn(1500, 1000, |x, y| {
            let g = (next() % 9) as f32 - 4.0;
            let c = |a: f32, b: f32| {
                (128.0 + 100.0 * ((a * 9.0).sin() * (b * 5.0).cos()) + g).clamp(0.0, 255.0) as u8
            };
            let (fx, fy) = (x as f32 / 1500.0, y as f32 / 1000.0);
            image::Rgb([c(fx, fy), c(fy, fx), (x ^ y) as u8])
        });
        let rgba = image::RgbaImage::from_fn(1500, 1000, |x, y| {
            let a = if (x / 50 + y / 50) % 2 == 0 {
                255
            } else if x % 7 == 0 {
                0
            } else {
                128
            };
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 200, a])
        });
        [
            ("rgb", DynamicImage::ImageRgb8(rgb)),
            ("rgba", DynamicImage::ImageRgba8(rgba)),
        ]
    }

    /// T043: the SIMD resize replaces `image`'s; its output must be the same size and visually
    /// the same: PSNR ≥ 50 dB and no channel more than 32 levels off the reference resize.
    #[test]
    fn the_fast_resize_matches_the_reference_resize() {
        for (name, img) in resize_sources() {
            let mut r = Resizer::new(&img);
            assert!(r.src.is_some(), "{name}: the fast path is used");
            for (w, h) in [(320u32, 213u32), (640, 427), (960, 640), (1499, 999)] {
                let fast = r.resize(w, h);
                let reference = reference_resize(&img, w, h);
                assert_eq!((fast.width(), fast.height()), (w, h), "{name} {w}");
                assert_eq!(fast.color(), reference.color(), "{name} {w}");
                let (a, b) = (fast.to_rgba8(), reference.to_rgba8());
                let (mut max, mut se) = (0i32, 0f64);
                for (x, y) in a.as_raw().iter().zip(b.as_raw()) {
                    let d = (i32::from(*x) - i32::from(*y)).abs();
                    max = max.max(d);
                    se += f64::from(d * d);
                }
                let mse = se / a.as_raw().len() as f64;
                let psnr = if mse == 0.0 {
                    f64::INFINITY
                } else {
                    10.0 * (65025.0 / mse).log10()
                };
                assert!(psnr >= 50.0, "{name} {w}: PSNR {psnr:.1} dB");
                assert!(max <= 32, "{name} {w}: max delta {max}");
            }
        }
    }

    /// Variants keep their widths and aspect through the new resize (via the public ingest).
    #[test]
    fn variants_keep_their_widths_and_heights() {
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(2000, 1333, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])
        }));
        let mut png = Vec::new();
        img.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        let out = ingest(&png).unwrap();
        let got: Vec<(u32, u32)> = out.variants.iter().map(|v| (v.width, v.height)).collect();
        assert_eq!(
            got,
            [
                (320, 213),
                (640, 427),
                (960, 640),
                (1280, 853),
                (1920, 1280)
            ]
        );
        for v in &out.variants {
            let d = image::load_from_memory_with_format(&v.bytes, ImageFormat::WebP).unwrap();
            assert_eq!((d.width(), d.height()), (v.width, v.height));
        }
    }

    fn read(rel: &str) -> Vec<u8> {
        std::fs::read(fixtures().join(rel)).unwrap()
    }

    fn contains(hay: &[u8], needle: &str) -> bool {
        hay.windows(needle.len()).any(|w| w == needle.as_bytes())
    }

    fn reason(s: &str) -> MediaRefusal {
        match s {
            "type" => MediaRefusal::Type,
            "size" => MediaRefusal::Size,
            "dimensions" => MediaRefusal::Dimensions,
            "pdf-unsafe" => MediaRefusal::PdfUnsafe,
            "corrupt" => MediaRefusal::Corrupt,
            other => panic!("unknown reason {other}"),
        }
    }

    #[test]
    fn corpus_manifest_is_enforced() {
        let manifest: Vec<serde_json::Value> =
            serde_json::from_slice(&read("manifest.json")).unwrap();
        assert!(manifest.len() >= 19);
        for e in manifest {
            let file = e["file"].as_str().unwrap();
            let bytes = if file.starts_with('(') {
                // "generated at test time": a JPEG prefix padded to exactly 10 MB + 1.
                let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
                v.resize(MAX_BYTES + 1, 0);
                v
            } else {
                read(file)
            };
            let got = ingest(&bytes);
            match e["outcome"].as_str().unwrap() {
                "refuse" => {
                    let want = reason(e["reason"].as_str().unwrap());
                    assert_eq!(got.err(), Some(want), "{file}");
                }
                "accept" => {
                    let out = got.unwrap_or_else(|r| panic!("{file} refused: {r:?}"));
                    let mut blobs: Vec<&[u8]> = vec![&out.master];
                    blobs.extend(out.variants.iter().map(|v| v.bytes.as_slice()));
                    for marker in e["mustNotSurvive"].as_array().into_iter().flatten() {
                        let m = marker.as_str().unwrap();
                        for b in &blobs {
                            assert!(!contains(b, m), "{file}: {m} survived");
                        }
                    }
                }
                other => panic!("{other}"),
            }
        }
    }

    #[test]
    fn jpeg_is_reencoded_and_variants_never_upscale() {
        let out = ingest(&read("accepted/exif-gps.jpg")).unwrap();
        assert_eq!(out.kind, Kind::Image);
        assert_eq!(out.content_type, "image/jpeg");
        assert_eq!((out.width, out.height), (Some(64), Some(64)));
        assert_eq!(out.variants.len(), 1);
        assert_eq!(out.variants[0].width, 64);
        assert_eq!(&out.variants[0].bytes[8..12], b"WEBP");
        assert_eq!(out.sha256, digest(&out.master));
        // No APP1 (EXIF/XMP) segment survives.
        assert!(!out.master.windows(2).any(|w| w == [0xFF, 0xE1]));
    }

    #[test]
    fn png_text_chunk_is_dropped() {
        let out = ingest(&read("accepted/text-chunk.png")).unwrap();
        assert!(!contains(&out.master, "tEXt"));
        assert_eq!(out.content_type, "image/png");
    }

    #[test]
    fn one_pixel_webp_gets_one_one_pixel_variant() {
        let out = ingest(&read("accepted/pixel.webp")).unwrap();
        assert_eq!(out.variants.len(), 1);
        assert_eq!(out.variants[0].width, 1);
    }

    #[test]
    fn boundary_width_8000_is_accepted_without_upscaling() {
        let out = ingest(&read("accepted/edge-8000.png")).unwrap();
        assert_eq!(out.width, Some(8_000));
        let widths: Vec<u32> = out.variants.iter().map(|v| v.width).collect();
        assert_eq!(widths, VARIANT_WIDTHS);
    }

    #[test]
    fn variant_width_selection() {
        assert_eq!(variant_widths(1), vec![1]);
        assert_eq!(variant_widths(319), vec![319]);
        assert_eq!(variant_widths(320), vec![320]);
        assert_eq!(variant_widths(1_000), vec![320, 640, 960]);
        assert_eq!(variant_widths(1_920), VARIANT_WIDTHS.to_vec());
        assert_eq!(variant_widths(5_000), VARIANT_WIDTHS.to_vec());
    }

    #[test]
    fn generated_images_scale_with_aspect_ratio() {
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(700, 300, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, 7])
        }));
        let mut png = Vec::new();
        img.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        let out = ingest(&png).unwrap();
        let dims: Vec<(u32, u32)> = out.variants.iter().map(|v| (v.width, v.height)).collect();
        assert_eq!(dims, vec![(320, 137), (640, 274)]);
    }

    #[test]
    fn exif_orientation_is_applied_before_stripping() {
        // 4x2 JPEG with EXIF Orientation=6 (rotate 90° CW) must come out 2x4.
        let img = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 2, image::Rgb([9, 9, 9])));
        let mut jpeg = Vec::new();
        img.write_with_encoder(JpegEncoder::new_with_quality(&mut jpeg, 80))
            .unwrap();
        let exif: &[u8] =
            b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        let mut with = vec![0xFF, 0xD8, 0xFF, 0xE1];
        with.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        with.extend_from_slice(exif);
        with.extend_from_slice(&jpeg[2..]);
        let out = ingest(&with).unwrap();
        assert_eq!((out.width, out.height), (Some(2), Some(4)));
    }

    #[test]
    fn oversize_input_is_refused_by_size_first() {
        let big = vec![0u8; MAX_BYTES + 1];
        assert_eq!(ingest(&big).err(), Some(MediaRefusal::Size));
    }

    #[test]
    fn size_cap_rejects_at_one_byte_over() {
        let mut cap = SizeCap::standard();
        assert!(cap.admit(MAX_BYTES - 5).is_ok());
        assert!(cap.admit(5).is_ok());
        assert_eq!(cap.seen(), MAX_BYTES);
        assert_eq!(cap.admit(1), Err(MediaRefusal::Size));
    }

    #[test]
    fn declared_type_is_irrelevant_garbage_is_type() {
        assert_eq!(ingest(b"").err(), Some(MediaRefusal::Type));
        assert_eq!(ingest(b"just text").err(), Some(MediaRefusal::Type));
    }

    #[test]
    fn pdf_metadata_is_removed_and_output_still_parses() {
        let out = ingest(&read("accepted/metadata.pdf")).unwrap();
        assert_eq!(out.kind, Kind::Document);
        assert_eq!(out.content_type, "application/pdf");
        assert!(out.variants.is_empty());
        let doc = Document::load_mem(&out.master).unwrap();
        assert!(doc.trailer.get(b"Info").is_err());
        assert!(doc.catalog().unwrap().get(b"Metadata").is_err());
        assert_eq!(doc.get_pages().len(), 1);
        assert!(!contains(&out.master, "/Info"));
    }

    #[test]
    fn unsafe_pdf_name_scan() {
        assert!(raw_has_unsafe_name(b"<< /S /JavaScript /JS (x) >>"));
        assert!(raw_has_unsafe_name(b"trailer << /Encrypt 5 0 R >>"));
        assert!(raw_has_unsafe_name(b"<< /Type /Action /S /Launch >>"));
        assert!(!raw_has_unsafe_name(b"<< /Type /Page /JSON 1 /Jsx 2 >>"));
        assert!(!raw_has_unsafe_name(
            b"<< /Title (JS and JavaScript talk) >>"
        ));
        for name in UNSAFE_NAMES {
            let mut raw = b"<< /".to_vec();
            raw.extend_from_slice(name);
            raw.extend_from_slice(b" 1 >>");
            assert!(
                raw_has_unsafe_name(&raw),
                "{}",
                String::from_utf8_lossy(name)
            );
        }
    }

    #[test]
    fn raw_scan_decodes_hex_escapes_f9() {
        assert!(raw_has_unsafe_name(b"<< /S /JavaScr#69pt >>"));
        assert!(raw_has_unsafe_name(b"<< /J#53 (x) >>"));
        assert!(raw_has_unsafe_name(b"<</#58#46#41 1>>"));
        // An invalid escape stays literal and is not a match.
        assert!(!raw_has_unsafe_name(b"<< /J#5 1 >>"));
        assert!(!raw_has_unsafe_name(b"<< /JS#zz 1 >>"));
    }

    #[test]
    fn raw_scan_ignores_names_inside_literal_strings() {
        assert!(!raw_has_unsafe_name(
            b"<< /URI (https://example.com/JS/Launch) >>"
        ));
        assert!(!raw_has_unsafe_name(b"<< /T (a \\) /JS (b) c) >>"));
        // An unclosed '(' is not a string: what follows is still scanned.
        assert!(raw_has_unsafe_name(b"( /JavaScript"));
    }

    #[test]
    fn markup_annotation_author_goes_form_field_name_stays() {
        let out = ingest(&read("accepted/rich-metadata.pdf")).unwrap();
        assert!(contains(&out.master, "nnk-field-name"));
        let doc = Document::load_mem(&out.master).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
        for obj in doc.objects.values() {
            if let Some(d) = dict_of(obj) {
                assert!(!d.has(b"PieceInfo") && !d.has(b"Thumb") && !d.has(b"M"));
                assert!(!name_is(d, b"Subtype", b"XML"));
            }
        }
    }

    #[test]
    fn incremental_revision_info_is_pruned_f2() {
        let input = read("accepted/incremental.pdf");
        // The fixture really has the orphan: lopdf loads both Info dictionaries.
        let before = Document::load_mem(&input).unwrap();
        assert!(before.objects.contains_key(&(5, 0)));
        assert!(before.objects.contains_key(&(12, 0)));
        let out = ingest(&input).unwrap();
        let doc = Document::load_mem(&out.master).unwrap();
        assert!(!doc.objects.contains_key(&(5, 0)));
        assert!(!doc.objects.contains_key(&(12, 0)));
        assert_eq!(doc.trailer.iter().count(), 2, "only /Root and /Size");
    }

    #[test]
    fn automatic_actions_are_stripped_f1() {
        let out = ingest(&read("accepted/openaction-uri.pdf")).unwrap();
        let doc = Document::load_mem(&out.master).unwrap();
        assert!(doc.catalog().unwrap().get(b"OpenAction").is_err());
        for obj in doc.objects.values() {
            if let Some(d) = dict_of(obj) {
                assert!(!d.has(b"AA") && !d.has(b"OpenAction"));
            }
        }
    }

    #[test]
    fn decompression_limits_refuse_bombs_f3() {
        assert_eq!(
            ingest(&read("refused/objstm-bomb.pdf")).err(),
            Some(MediaRefusal::PdfUnsafe)
        );
        assert_eq!(
            ingest(&read("refused/objstm-total.pdf")).err(),
            Some(MediaRefusal::PdfUnsafe)
        );
        // Small object streams are expanded normally on the real load.
        let doc = load_pdf(&read("accepted/objstm-small.pdf")).unwrap();
        assert!(doc.objects.contains_key(&(20, 0)));
        assert!(doc.objects.contains_key(&(21, 0)));
    }
}
