//! File names that reach a `Content-Disposition` header (security review F7).
//!
//! Upload and import names are untrusted. [`sanitize_name`] (for `media_assets.original_name`)
//! and [`pdf_download_name`] (for PDF download names) produce names that satisfy the matching
//! database CHECKs:
//!
//! - at most [`MAX_NAME_CHARS`] characters, at least one;
//! - no control characters, no invisible or bidi-override characters (so `cv\u{202E}fdp.exe`
//!   cannot pose as a PDF), none of `" ; \ /`, and none of `: * ? < > |` (unsafe on Windows);
//! - no leading `.` or space, no trailing space or `.`;
//! - PDF download names end in lowercase `.pdf`.
//!
//! Unicode letters are kept: [`content_disposition`] sends an ASCII fallback in `filename` and
//! the exact name in `filename*` (RFC 6266 § 4.3, RFC 8187).

use std::fmt::Write as _;

pub const MAX_NAME_CHARS: usize = 100;
const PDF_SUFFIX: &str = ".pdf";

/// Characters that change meaning in a header parameter or a path, or that Windows refuses.
const REPLACED: [char; 10] = ['"', ';', '\\', '/', ':', '*', '?', '<', '>', '|'];

fn is_invisible(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
                | '\u{061C}'
        )
}

/// The characters of the last path segment, cleaned, with whitespace runs collapsed.
fn clean(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let mut out = String::with_capacity(last.len());
    for c in last.chars() {
        let c = if c.is_whitespace() {
            ' '
        } else if REPLACED.contains(&c) {
            '_'
        } else if is_invisible(c) {
            continue;
        } else {
            c
        };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        out.push(c);
    }
    out
}

fn trim_edges(s: &str) -> &str {
    s.trim_start_matches(['.', ' '])
        .trim_end_matches(['.', ' '])
}

fn truncate_chars(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((i, _)) => trim_edges(&s[..i]),
        None => s,
    }
}

/// A safe display/storage name for any upload (`media_assets.original_name`).
pub fn sanitize_name(raw: &str) -> String {
    let cleaned = clean(raw);
    let name = truncate_chars(trim_edges(&cleaned), MAX_NAME_CHARS);
    if name.is_empty() {
        "file".to_owned()
    } else {
        name.to_owned()
    }
}

/// A safe PDF download name: [`sanitize_name`] rules, always ending in `.pdf`.
pub fn pdf_download_name(raw: &str) -> String {
    let cleaned = clean(raw);
    let mut stem = trim_edges(&cleaned);
    if stem.len() >= PDF_SUFFIX.len()
        && stem.is_char_boundary(stem.len() - PDF_SUFFIX.len())
        && stem[stem.len() - PDF_SUFFIX.len()..].eq_ignore_ascii_case(PDF_SUFFIX)
    {
        stem = trim_edges(&stem[..stem.len() - PDF_SUFFIX.len()]);
    }
    let stem = truncate_chars(stem, MAX_NAME_CHARS - PDF_SUFFIX.len());
    let stem = if stem.is_empty() { "document" } else { stem };
    format!("{stem}{PDF_SUFFIX}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disposition {
    Inline,
    Attachment,
}

/// RFC 8187 `attr-char`: sent as is in `filename*`; every other byte is `%XX`.
fn is_attr_char(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#' | b'$' | b'&' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'
        )
}

/// `Content-Disposition` value with an ASCII `filename` fallback and the exact UTF-8 name in
/// `filename*`. The name is sanitized again here, so the value is always a valid header.
pub fn content_disposition(disposition: Disposition, name: &str) -> String {
    let name = sanitize_name(name);
    let fallback: String = name
        .chars()
        .map(|c| if c.is_ascii() { c } else { '_' })
        .collect();
    let mut encoded = String::with_capacity(name.len() * 3);
    for b in name.bytes() {
        if is_attr_char(b) {
            encoded.push(char::from(b));
        } else {
            let _ = write!(encoded, "%{b:02X}");
        }
    }
    let kind = match disposition {
        Disposition::Inline => "inline",
        Disposition::Attachment => "attachment",
    };
    format!("{kind}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

/// A URL path segment with every byte outside RFC 3986 `unreserved` percent-encoded: how a
/// stored file name goes into a `/files/…` URL (`#`, `%`, `?`, spaces and non-ASCII included).
pub fn path_segment(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_segment_encodes_everything_but_unreserved() {
        assert_eq!(path_segment("Lý lịch.pdf"), "L%C3%BD%20l%E1%BB%8Bch.pdf");
        assert_eq!(path_segment("a/b?c"), "a%2Fb%3Fc");
        assert_eq!(path_segment("CV #2 100%.pdf"), "CV%20%232%20100%25.pdf");
    }
    use axum::http::HeaderValue;

    const HOSTILE: [&str; 14] = [
        "cv\"; filename*=UTF-8''cv.html; x=\".pdf",
        "cv\r\nSet-Cookie: a=b.pdf",
        "..\\..\\etc/passwd",
        "../../secret.pdf",
        ".htaccess",
        "...",
        "",
        "   ",
        "cv\u{202E}fdp.exe",
        "a\u{0}b\u{7f}c\u{85}d.pdf",
        "C:\\Users\\nnk\\Desktop\\CV final.PDF",
        "Nguyễn Văn A — CV.pdf",
        "con:aux*?<>|.pdf",
        "report.pdf.pdf",
    ];

    fn assert_contract(name: &str) {
        let n = name.chars().count();
        assert!((1..=MAX_NAME_CHARS).contains(&n), "{name:?} length {n}");
        assert!(
            !name
                .chars()
                .any(|c| is_invisible(c) || REPLACED.contains(&c)),
            "{name:?}"
        );
        assert!(!name.starts_with(['.', ' ']), "{name:?}");
        assert!(!name.ends_with(' '), "{name:?}");
    }

    #[test]
    fn every_output_meets_the_check_contract() {
        let long = "x".repeat(500) + ".pdf";
        let wide = "ễ".repeat(300);
        for raw in HOSTILE
            .iter()
            .copied()
            .chain([long.as_str(), wide.as_str()])
        {
            let s = sanitize_name(raw);
            assert_contract(&s);
            assert!(!s.ends_with('.'), "{s:?}");
            let p = pdf_download_name(raw);
            assert_contract(&p);
            assert!(p.ends_with(".pdf") && p.len() > 4, "{p:?}");
            // Idempotent: a stored name sanitizes to itself.
            assert_eq!(sanitize_name(&s), s);
            assert_eq!(pdf_download_name(&p), p);
        }
    }

    #[test]
    fn examples() {
        assert_eq!(
            pdf_download_name("cv\"; filename*=UTF-8''cv.html; x=\".pdf"),
            "cv__ filename_=UTF-8''cv.html_ x=_.pdf"
        );
        assert_eq!(
            pdf_download_name("C:\\Users\\nnk\\CV final.PDF"),
            "CV final.pdf"
        );
        assert_eq!(pdf_download_name("../../secret.pdf"), "secret.pdf");
        assert_eq!(pdf_download_name(".htaccess"), "htaccess.pdf");
        assert_eq!(pdf_download_name("..."), "document.pdf");
        assert_eq!(pdf_download_name("report.pdf.pdf"), "report.pdf.pdf");
        assert_eq!(pdf_download_name("cv\u{202E}fdp.exe"), "cvfdp.exe.pdf");
        assert_eq!(pdf_download_name("a\tb\n\nc"), "a b c.pdf");
        assert_eq!(sanitize_name(""), "file");
        assert_eq!(sanitize_name("photo.JPG"), "photo.JPG");
        assert_eq!(sanitize_name("Nguyễn Văn A.png"), "Nguyễn Văn A.png");
    }

    #[test]
    fn content_disposition_is_a_valid_single_parameter_header() {
        for raw in HOSTILE {
            let v = content_disposition(Disposition::Attachment, &pdf_download_name(raw));
            assert!(HeaderValue::from_str(&v).is_ok(), "{v:?}");
            assert!(v.is_ascii());
            assert_eq!(v.matches("filename=").count(), 1, "{v:?}");
            assert_eq!(v.matches("filename*=").count(), 1, "{v:?}");
            assert_eq!(v.matches('"').count(), 2, "{v:?}");
        }
    }

    #[test]
    fn content_disposition_encodes_utf8_per_rfc_8187() {
        assert_eq!(
            content_disposition(Disposition::Attachment, "Nguyễn CV.pdf"),
            "attachment; filename=\"Nguy_n CV.pdf\"; filename*=UTF-8''Nguy%E1%BB%85n%20CV.pdf"
        );
        assert_eq!(
            content_disposition(Disposition::Inline, "a'b%c.png"),
            "inline; filename=\"a'b%c.png\"; filename*=UTF-8''a%27b%25c.png"
        );
    }
}
