//! Base64 for keys and tokens (RFC 4648). Encoding only, not cryptography; kept here so the
//! project needs no extra crate for two small functions.

const STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn encode(bytes: &[u8], alphabet: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        let chars = chunk.len() + 1;
        for i in 0..4 {
            if i < chars {
                out.push(char::from(alphabet[((n >> (18 - 6 * i)) & 63) as usize]));
            } else if pad {
                out.push('=');
            }
        }
    }
    out
}

/// Unpadded base64url, used for cookie tokens.
pub fn base64url(bytes: &[u8]) -> String {
    encode(bytes, URL, false)
}

/// Padded standard base64.
pub fn base64(bytes: &[u8]) -> String {
    encode(bytes, STD, true)
}

fn decode(text: &str, alphabet: &[u8; 64]) -> Option<Vec<u8>> {
    let trimmed = text.trim_end_matches('=');
    let padded = text.len() != trimmed.len();
    if text.len() - trimmed.len() > 2
        || trimmed.len() % 4 == 1
        || (padded && !text.len().is_multiple_of(4))
    {
        return None;
    }
    let mut out = Vec::with_capacity(trimmed.len() * 3 / 4);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for c in trimmed.bytes() {
        let v = alphabet.iter().position(|&a| a == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    // Non-canonical trailing bits are rejected.
    (acc == 0).then_some(out)
}

/// Standard base64, padding optional.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    decode(text, STD)
}

/// Unpadded base64url.
pub fn from_base64url(text: &str) -> Option<Vec<u8>> {
    if text.contains('=') {
        return None;
    }
    decode(text, URL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc4648_vectors_round_trip() {
        for (raw, b64) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(raw.as_bytes()), b64);
            assert_eq!(from_base64(b64).unwrap(), raw.as_bytes());
        }
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(from_base64url(&base64url(&bytes)).unwrap(), bytes);
        assert!(!base64url(&bytes).contains(['+', '/', '=']));
    }

    #[test]
    fn rejects_invalid_input() {
        for bad in ["Zg=", "Z", "Zh==", "Zm9v!", "Zg==="] {
            assert!(from_base64(bad).is_none(), "{bad}");
        }
        assert!(from_base64url("Zg==").is_none());
    }
}
