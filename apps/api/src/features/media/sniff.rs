//! Content-type detection from magic bytes only (005 R7, FR-016). The declared type, the file
//! name and everything past the signature are ignored; anything that does not *start* with a
//! known signature (SVG, HTML, scripts, polyglots with a prefix) is `None`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sniffed {
    Jpeg,
    Png,
    Webp,
    Pdf,
}

impl Sniffed {
    pub fn content_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Pdf => "application/pdf",
        }
    }

    pub fn is_image(self) -> bool {
        self != Self::Pdf
    }
}

const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

pub fn sniff(bytes: &[u8]) -> Option<Sniffed> {
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Sniffed::Jpeg)
    } else if bytes.starts_with(PNG_SIGNATURE) {
        Some(Sniffed::Png)
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(Sniffed::Webp)
    } else if bytes.starts_with(b"%PDF-") {
        Some(Sniffed::Pdf)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_each_signature() {
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0]), Some(Sniffed::Jpeg));
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n rest"), Some(Sniffed::Png));
        assert_eq!(sniff(b"RIFF\x10\0\0\0WEBPVP8L"), Some(Sniffed::Webp));
        assert_eq!(sniff(b"%PDF-1.7\n"), Some(Sniffed::Pdf));
        assert_eq!(Sniffed::Pdf.content_type(), "application/pdf");
        assert!(Sniffed::Webp.is_image() && !Sniffed::Pdf.is_image());
    }

    #[test]
    fn refuses_everything_else() {
        let cases: [&[u8]; 12] = [
            b"",
            b"<svg xmlns='http://www.w3.org/2000/svg'><script/></svg>",
            b"<!doctype html><script>1</script>",
            b"<?xml version='1.0'?><svg/>",
            b"alert(1)",
            b"  %PDF-1.4",           // leading whitespace: not a PDF header
            b"\xEF\xBB\xBF%PDF-1.4", // BOM prefix
            b"<html>\xFF\xD8\xFF\xE0",
            b"GIF89a",
            b"RIFF\x10\0\0\0WAVEfmt ", // RIFF but not WebP
            b"RIFF\x10\0\0\0WEB",      // truncated
            b"\xFF\xD8",               // too short for a JPEG signature
        ];
        for c in cases {
            assert_eq!(sniff(c), None, "{:?}", String::from_utf8_lossy(c));
        }
    }
}
