//! Detects the character encoding of an erabasic source file and decodes it
//! into UTF-8.
//!
//! Detection order:
//!
//! 1. A byte order mark (UTF-8, UTF-16LE or UTF-16BE) decides the encoding.
//! 2. Otherwise, input that is valid UTF-8 is taken as UTF-8.
//! 3. Otherwise, the input is decoded as Shift_JIS (in practice CP932, which
//!    is what the WHATWG `Shift_JIS` decoder implements).
//!
//! Decoding never fails: malformed sequences become U+FFFD and are reported
//! through [`Decoded::had_errors`]. The BOM is always stripped, so byte
//! offsets into [`Decoded::text`] are independent of whether one was present.

/// An encoding this crate can detect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SourceEncoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    ShiftJis,
}

impl SourceEncoding {
    fn to_encoding_rs(self) -> &'static encoding_rs::Encoding {
        match self {
            Self::Utf8 => encoding_rs::UTF_8,
            Self::Utf16Le => encoding_rs::UTF_16LE,
            Self::Utf16Be => encoding_rs::UTF_16BE,
            Self::ShiftJis => encoding_rs::SHIFT_JIS,
        }
    }

    fn from_encoding_rs(encoding: &'static encoding_rs::Encoding) -> Option<Self> {
        [Self::Utf8, Self::Utf16Le, Self::Utf16Be, Self::ShiftJis]
            .into_iter()
            .find(|e| e.to_encoding_rs() == encoding)
    }
}

/// The result of [`decode`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    /// The decoded text, without the BOM.
    pub text: String,
    /// The encoding the input was decoded with.
    pub encoding: SourceEncoding,
    /// Length in bytes of the BOM stripped from the input (0 if none).
    pub bom_len: usize,
    /// Whether malformed sequences were replaced with U+FFFD.
    pub had_errors: bool,
}

/// Detects the encoding of `bytes` and decodes them into UTF-8.
pub fn decode(bytes: Vec<u8>) -> Decoded {
    if let Some((encoding, bom_len)) = encoding_rs::Encoding::for_bom(&bytes) {
        let encoding = SourceEncoding::from_encoding_rs(encoding)
            .expect("for_bom only returns UTF-8 or UTF-16");
        let (text, had_errors) = encoding
            .to_encoding_rs()
            .decode_without_bom_handling(&bytes[bom_len..]);
        return Decoded {
            text: text.into_owned(),
            encoding,
            bom_len,
            had_errors,
        };
    }

    match String::from_utf8(bytes) {
        Ok(text) => Decoded {
            text,
            encoding: SourceEncoding::Utf8,
            bom_len: 0,
            had_errors: false,
        },
        Err(err) => {
            let bytes = err.into_bytes();
            let (text, had_errors) = encoding_rs::SHIFT_JIS.decode_without_bom_handling(&bytes);
            Decoded {
                text: text.into_owned(),
                encoding: SourceEncoding::ShiftJis,
                bom_len: 0,
                had_errors,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // "あ" in each encoding.
    const SJIS_A: &[u8] = &[0x82, 0xA0];
    const UTF8_A: &[u8] = "あ".as_bytes();

    fn concat(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    #[test]
    fn utf8_without_bom() {
        let d = decode(UTF8_A.to_vec());
        assert_eq!(d.text, "あ");
        assert_eq!(d.encoding, SourceEncoding::Utf8);
        assert_eq!(d.bom_len, 0);
        assert!(!d.had_errors);
    }

    #[test]
    fn utf8_with_bom_is_stripped() {
        let d = decode(concat(&[&[0xEF, 0xBB, 0xBF], UTF8_A]));
        assert_eq!(d.text, "あ");
        assert_eq!(d.encoding, SourceEncoding::Utf8);
        assert_eq!(d.bom_len, 3);
        assert!(!d.had_errors);
    }

    #[test]
    fn utf16le_with_bom() {
        let d = decode(vec![0xFF, 0xFE, 0x42, 0x30]);
        assert_eq!(d.text, "あ");
        assert_eq!(d.encoding, SourceEncoding::Utf16Le);
        assert_eq!(d.bom_len, 2);
    }

    #[test]
    fn utf16be_with_bom() {
        let d = decode(vec![0xFE, 0xFF, 0x30, 0x42]);
        assert_eq!(d.text, "あ");
        assert_eq!(d.encoding, SourceEncoding::Utf16Be);
        assert_eq!(d.bom_len, 2);
    }

    #[test]
    fn shift_jis_fallback() {
        let d = decode(concat(&[b"PRINTL ", SJIS_A]));
        assert_eq!(d.text, "PRINTL あ");
        assert_eq!(d.encoding, SourceEncoding::ShiftJis);
        assert!(!d.had_errors);
    }

    #[test]
    fn cp932_extension_characters() {
        // "①" (NEC special character, 0x8740) exists only in CP932.
        let d = decode(vec![0x87, 0x40]);
        assert_eq!(d.text, "①");
        assert_eq!(d.encoding, SourceEncoding::ShiftJis);
        assert!(!d.had_errors);
    }

    #[test]
    fn malformed_shift_jis_is_replaced() {
        // A lone lead byte at end of input.
        let d = decode(vec![b'A', 0x82]);
        assert_eq!(d.encoding, SourceEncoding::ShiftJis);
        assert!(d.had_errors);
        assert_eq!(d.text, "A\u{FFFD}");
    }

    #[test]
    fn empty_input() {
        let d = decode(Vec::new());
        assert_eq!(d.text, "");
        assert_eq!(d.encoding, SourceEncoding::Utf8);
    }
}
