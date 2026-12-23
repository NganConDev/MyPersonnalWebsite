//! Safe ingest of uploaded bytes (005 R7, FR-016, FR-017, SC-003). Pure CPU work on bytes with
//! no database or file-system access: run it inside `spawn_blocking`.
//!
//! Order: size cap (also enforced while streaming via [`SizeCap`]) → magic-byte sniff → for
//! images a header-only dimension check, then a limited decode and a full **re-encode** (every
//! metadata block is dropped; ICC profiles are dropped, not converted) → WebP variants; for PDFs
//! parse, refuse encrypted/script-bearing files, delete `/Info` and `/Metadata`, save.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use lopdf::{Document, Object};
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

fn digest(master: &[u8]) -> [u8; 32] {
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
    variant_widths(w)
        .into_iter()
        .map(|vw| {
            let scaled = if vw == w {
                img.clone()
            } else {
                let vh = (u64::from(h) * u64::from(vw) + u64::from(w) / 2) / u64::from(w);
                img.resize_exact(
                    vw,
                    u32::try_from(vh).unwrap_or(1).max(1),
                    FilterType::Lanczos3,
                )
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

// ---------------------------------------------------------------- PDF

/// Name tokens (without `/`) that make a PDF unsafe to serve.
const UNSAFE_NAMES: [&[u8]; 4] = [b"JS", b"JavaScript", b"Launch", b"Encrypt"];

/// Raw scan for `/Name` tokens, as a belt for names the parser might not surface (and so that
/// an encrypted file is refused before parsing anything else).
fn raw_has_unsafe_name(bytes: &[u8]) -> bool {
    bytes.windows(2).enumerate().any(|(i, w)| {
        w[0] == b'/'
            && UNSAFE_NAMES.iter().any(|n| {
                bytes[i + 1..].starts_with(n)
                    && bytes
                        .get(i + 1 + n.len())
                        .is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'#' || *c == b'_'))
            })
    })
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

fn ingest_pdf(bytes: &[u8]) -> Result<Ingested, MediaRefusal> {
    if raw_has_unsafe_name(bytes) {
        return Err(MediaRefusal::PdfUnsafe);
    }
    let mut doc = Document::load_mem(bytes).map_err(|_| MediaRefusal::Corrupt)?;
    if doc.is_encrypted() || doc.was_encrypted() || doc.trailer.has(b"Encrypt") {
        return Err(MediaRefusal::PdfUnsafe);
    }
    if doc.objects.values().any(object_is_unsafe)
        || doc.trailer.iter().any(|(_, v)| object_is_unsafe(v))
    {
        return Err(MediaRefusal::PdfUnsafe);
    }

    // Collect then delete: the Info object, every Metadata stream, and the Metadata keys that
    // point at them.
    let mut doomed = Vec::new();
    if let Ok(Object::Reference(id)) = doc.trailer.get(b"Info") {
        doomed.push(*id);
    }
    for (id, obj) in &doc.objects {
        let dict = match obj {
            Object::Dictionary(d) => Some(d),
            Object::Stream(s) => Some(&s.dict),
            _ => None,
        };
        if let Some(d) = dict {
            if matches!(d.get(b"Type"), Ok(Object::Name(n)) if n == b"Metadata") {
                doomed.push(*id);
            }
            if let Ok(Object::Reference(r)) = d.get(b"Metadata") {
                doomed.push(*r);
            }
        }
    }
    doc.trailer.remove(b"Info");
    doc.trailer.remove(b"ID");
    for obj in doc.objects.values_mut() {
        match obj {
            Object::Dictionary(d) => {
                d.remove(b"Metadata");
            }
            Object::Stream(s) => {
                s.dict.remove(b"Metadata");
            }
            _ => {}
        }
    }
    for id in doomed {
        doc.objects.remove(&id);
    }

    let mut master = Vec::new();
    doc.save_to(&mut master)
        .map_err(|_| MediaRefusal::Corrupt)?;
    // Defence in depth: the result must still be a PDF and carry no markers.
    if sniff(&master) != Some(Sniffed::Pdf) {
        return Err(MediaRefusal::Corrupt);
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
    }
}
