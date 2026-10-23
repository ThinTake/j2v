//! RFC 2397 `data:` URI parsing and decoding.
//!
//! The parser is intentionally tolerant: it accepts uppercase schemes and MIME
//! types, whitespace around the URI, MIME parameters in any order, URL-safe or
//! unpadded base64, and percent-escaped base64 alphabet characters. It never
//! embeds the full payload in an error, so failed assets cannot flood logs with
//! megabytes of encoded data.

use base64::Engine;
use thiserror::Error;

/// A parsed `data:` URI split into metadata and its still-encoded payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataUri<'a> {
    /// MIME type before the first `;`, trimmed. `None` when omitted.
    pub media_type: Option<&'a str>,
    /// True when a `base64` metadata parameter is present.
    pub is_base64: bool,
    /// Raw payload after the first comma, still percent/base64 encoded.
    pub payload: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DataUriError {
    #[error("not a data URI")]
    MissingScheme,
    #[error("data URI is missing the comma separating metadata and the payload")]
    MissingComma,
    #[error("invalid base64 payload: {0}")]
    InvalidBase64(String),
    #[error("data URI payload is not valid UTF-8: {0}")]
    InvalidUtf8(String),
}

impl<'a> DataUri<'a> {
    /// Parses a `data:` URI. Leading/trailing whitespace and a leading UTF-8
    /// BOM are ignored.
    pub fn parse(input: &'a str) -> Result<Self, DataUriError> {
        let input = prepare(input);
        if !has_data_scheme(input) {
            return Err(DataUriError::MissingScheme);
        }

        let rest = &input[5..];
        let comma = rest.find(',').ok_or(DataUriError::MissingComma)?;
        let metadata = &rest[..comma];
        let payload = &rest[comma + 1..];

        let mut parts = metadata.split(';');
        let media_type = parts.next().unwrap_or("").trim();
        let media_type = if media_type.is_empty() {
            None
        } else {
            Some(media_type)
        };
        let is_base64 = metadata
            .split(';')
            .any(|part| part.trim().eq_ignore_ascii_case("base64"));

        Ok(Self {
            media_type,
            is_base64,
            payload,
        })
    }

    /// Decodes the payload to bytes. Non-base64 payloads are percent-decoded;
    /// base64 payloads are percent-decoded, whitespace-stripped, URL-safe
    /// normalized, padded, and then decoded.
    pub fn decode(&self) -> Result<Vec<u8>, DataUriError> {
        if self.is_base64 {
            decode_base64(self.payload)
        } else {
            Ok(percent_decode(self.payload.as_bytes()))
        }
    }

    /// Decodes the payload and validates that it is UTF-8.
    pub fn decode_string(&self) -> Result<String, DataUriError> {
        String::from_utf8(self.decode()?).map_err(|e| DataUriError::InvalidUtf8(e.to_string()))
    }

    /// Case-insensitive MIME comparison. Parameters on the data URI are ignored.
    pub fn mime_eq(&self, expected: &str) -> bool {
        self.media_type
            .map(|mime| mime.eq_ignore_ascii_case(expected.trim()))
            .unwrap_or(false)
    }
}

/// True when `input` starts with `data:` after trimming whitespace/BOM.
pub fn is_data_uri(input: &str) -> bool {
    has_data_scheme(prepare(input))
}

/// Parses and decodes a complete data URI to bytes.
pub fn decode(input: &str) -> Result<Vec<u8>, DataUriError> {
    DataUri::parse(input)?.decode()
}

/// Parses and decodes a complete data URI to a UTF-8 string.
pub fn decode_string(input: &str) -> Result<String, DataUriError> {
    DataUri::parse(input)?.decode_string()
}

fn prepare(input: &str) -> &str {
    let trimmed = input.trim();
    let without_bom = trimmed.strip_prefix('\u{feff}').unwrap_or(trimmed);
    without_bom.trim()
}

fn has_data_scheme(input: &str) -> bool {
    input
        .get(..5)
        .map(|prefix| prefix.eq_ignore_ascii_case("data:"))
        .unwrap_or(false)
}

fn percent_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' && i + 2 < input.len() {
            if let (Some(hi), Some(lo)) = (hex_value(input[i + 1]), hex_value(input[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(input[i]);
        i += 1;
    }
    out
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_base64(payload: &str) -> Result<Vec<u8>, DataUriError> {
    let decoded = percent_decode(payload.as_bytes());
    let mut normalized = Vec::with_capacity(decoded.len() + 3);
    for byte in decoded {
        if byte.is_ascii_whitespace() {
            continue;
        }
        match byte {
            b'-' => normalized.push(b'+'),
            b'_' => normalized.push(b'/'),
            _ => normalized.push(byte),
        }
    }

    match normalized.len() % 4 {
        0 => {}
        2 => normalized.extend_from_slice(b"=="),
        3 => normalized.push(b'='),
        _ => {
            return Err(DataUriError::InvalidBase64(
                "invalid base64 length".to_string(),
            ))
        }
    }

    base64::engine::general_purpose::STANDARD
        .decode(&normalized)
        .map_err(|e| DataUriError::InvalidBase64(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_base64_payloads() {
        let uri = "data:image/svg+xml;base64,PHN2Zy8+";
        let parsed = DataUri::parse(uri).unwrap();
        assert_eq!(parsed.media_type, Some("image/svg+xml"));
        assert!(parsed.is_base64);
        assert_eq!(parsed.decode_string().unwrap(), "<svg/>");
        assert!(parsed.mime_eq("IMAGE/SVG+XML"));
        assert!(decode(uri).is_ok());
        assert!(decode_string(uri).is_ok());
    }

    #[test]
    fn decodes_percent_encoded_text() {
        let uri = "data:image/svg+xml,%3Csvg%20width%3D%2210%22%3E%3C%2Fsvg%3E";
        let parsed = DataUri::parse(uri).unwrap();
        assert!(!parsed.is_base64);
        assert_eq!(parsed.decode_string().unwrap(), r#"<svg width="10"></svg>"#);
    }

    #[test]
    fn supports_mime_parameters_and_uppercase_scheme() {
        let uri = "DATA:image/svg+xml;charset=utf-8;base64,PHN2Zy8+";
        let parsed = DataUri::parse(uri).unwrap();
        assert!(parsed.is_base64);
        assert_eq!(parsed.media_type, Some("image/svg+xml"));
        assert_eq!(parsed.decode_string().unwrap(), "<svg/>");
    }

    #[test]
    fn keeps_payload_commas_and_plus_signs() {
        let uri = "data:text/plain,a+b,c%2Cd";
        let parsed = DataUri::parse(uri).unwrap();
        assert_eq!(parsed.decode_string().unwrap(), "a+b,c,d");
    }

    #[test]
    fn accepts_url_safe_and_unpadded_base64() {
        let standard = base64::engine::general_purpose::STANDARD.encode([0xfb, 0xff, 0xbf]);
        let url_safe = standard.replace('+', "-").replace('/', "_");
        let unpadded = url_safe.trim_end_matches('=');
        let uri = format!("data:application/octet-stream;base64,{}", unpadded);
        assert_eq!(decode(&uri).unwrap(), vec![0xfb, 0xff, 0xbf]);
    }

    #[test]
    fn accepts_percent_escaped_base64_characters() {
        // Standard base64 of `<svg/>` ends in `+`; some encoders escape it as
        // `%2B` when embedding the URI in a URL context.
        assert_eq!(
            decode_string("data:image/svg+xml;base64,PHN2Zy8%2B").unwrap(),
            "<svg/>"
        );

        let plus = base64::engine::general_purpose::STANDARD.encode([0xfb, 0xff]);
        let escaped_plus = plus.replace('+', "%2B").replace('/', "%2F");
        let uri = format!("data:application/octet-stream;base64,{escaped_plus}");
        assert_eq!(decode(&uri).unwrap(), vec![0xfb, 0xff]);
    }

    #[test]
    fn handles_whitespace_and_bom() {
        let uri = "\u{feff}  data:text/plain,hi  ";
        assert!(is_data_uri(uri));
        assert_eq!(decode_string(uri).unwrap(), "hi");
    }

    #[test]
    fn rejects_invalid_input() {
        assert_eq!(
            DataUri::parse("http://example.com").unwrap_err(),
            DataUriError::MissingScheme
        );
        assert_eq!(
            DataUri::parse("data:text/plain").unwrap_err(),
            DataUriError::MissingComma
        );
        assert!(matches!(
            decode("data:text/plain;base64,%%%%"),
            Err(DataUriError::InvalidBase64(_))
        ));
        assert!(matches!(
            decode_string("data:application/octet-stream,%FF"),
            Err(DataUriError::InvalidUtf8(_))
        ));
    }

    #[test]
    fn percent_decoding_keeps_invalid_escapes_literal() {
        assert_eq!(
            decode_string("data:text/plain,100%25%ZZ").unwrap(),
            "100%%ZZ"
        );
    }

    #[test]
    fn decode_keeps_arbitrary_bytes() {
        assert_eq!(
            decode("data:application/octet-stream,%00%FF").unwrap(),
            vec![0x00, 0xff]
        );
    }
}
