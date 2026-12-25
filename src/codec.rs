//! Z85 streaming and slice encoder/decoder with optional strict PKCS#7 padding.

use std::error::Error;
use std::fmt;
use std::io::{self, Read, Write};

/// The 85 ASCII characters used for Z85 encoding (ZeroMQ RFC 32).
pub const Z85_CHARS: &[u8; 85] =
    b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#";

const INVALID_CHAR: u8 = u8::MAX;
const RADIX: u32 = 85;
const RADIX_U64: u64 = 85;
const IO_BUF_SIZE: usize = 8 * 1024;
const ENCODE_OUT_BUF_SIZE: usize = (IO_BUF_SIZE / 4) * 5;

/// Lookup table mapping ASCII byte to Z85 value (0..=84), or `INVALID_CHAR` for invalid bytes.
static Z85_DECODE_TABLE: [u8; 256] = {
    let mut table = [INVALID_CHAR; 256];
    let mut i = 0;
    while i < Z85_CHARS.len() {
        table[Z85_CHARS[i] as usize] = i as u8;
        i += 1;
    }
    table
};

/// Errors returned by Z85 encoding and decoding operations.
#[derive(Debug)]
pub enum CodecError {
    UnalignedInput,
    InvalidInput,
    InvalidPadding,
    Io(io::Error),
}

impl CodecError {
    /// Returns `true` if this error is an underlying `BrokenPipe` I/O error.
    pub fn is_broken_pipe(&self) -> bool {
        matches!(self, Self::Io(err) if err.kind() == io::ErrorKind::BrokenPipe)
    }
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnalignedInput => write!(
                f,
                "input length must be a multiple of 4 bytes (use -p/--padding to pad)"
            ),
            Self::InvalidInput => write!(f, "invalid input"),
            Self::InvalidPadding => write!(f, "invalid PKCS#7 padding"),
            Self::Io(err) => write!(f, "{err}"),
        }
    }
}

impl Error for CodecError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for CodecError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

#[inline]
fn encode_block(block: [u8; 4]) -> [u8; 5] {
    let mut value = u32::from_be_bytes(block);
    let mut out = [0u8; 5];
    for slot in out.iter_mut().rev() {
        *slot = Z85_CHARS[(value % RADIX) as usize];
        value /= RADIX;
    }
    out
}

#[inline]
fn decode_block(values: [u8; 5]) -> Result<[u8; 4], CodecError> {
    let mut acc: u64 = 0;
    for v in values {
        acc = acc * RADIX_U64 + u64::from(v);
    }
    let val32 = u32::try_from(acc).map_err(|_| CodecError::InvalidInput)?;
    Ok(val32.to_be_bytes())
}

#[inline]
fn unpad_block(block: &[u8; 4]) -> Result<&[u8], CodecError> {
    let pad_byte = block[3];
    let pad_len = usize::from(pad_byte);
    if !(1..=4).contains(&pad_len) {
        return Err(CodecError::InvalidPadding);
    }
    let data_len = 4 - pad_len;
    if block[data_len..].iter().all(|&b| b == pad_byte) {
        Ok(&block[..data_len])
    } else {
        Err(CodecError::InvalidPadding)
    }
}

/// Streaming line wrapper for pure-ASCII Z85 output.
///
/// Aligns with GNU `base64`:
/// - `wrap_cols == 0`: writes raw encoded bytes with no wrapping and no trailing newline.
/// - `wrap_cols > 0`: wraps after `wrap_cols` characters and terminates non-empty output with `\n`.
struct LineWrapWriter<'a, W: Write> {
    inner: &'a mut W,
    wrap_cols: usize,
    col: usize,
}

impl<'a, W: Write> LineWrapWriter<'a, W> {
    fn new(inner: &'a mut W, wrap_cols: usize) -> Self {
        Self {
            inner,
            wrap_cols,
            col: 0,
        }
    }

    fn write_bytes(&mut self, mut bytes: &[u8]) -> io::Result<()> {
        if self.wrap_cols == 0 {
            return self.inner.write_all(bytes);
        }

        while !bytes.is_empty() {
            let space = self.wrap_cols - self.col;
            let n = bytes.len().min(space);
            self.inner.write_all(&bytes[..n])?;
            bytes = &bytes[n..];
            self.col += n;
            if self.col == self.wrap_cols {
                self.inner.write_all(b"\n")?;
                self.col = 0;
            }
        }
        Ok(())
    }

    fn finish(self) -> io::Result<()> {
        if self.wrap_cols > 0 && self.col > 0 {
            self.inner.write_all(b"\n")?;
        }
        Ok(())
    }
}

/// Streams binary data from `reader`, encodes it as Z85, and writes it to `writer`.
///
/// - When `padding` is `false`, input length must be a multiple of 4 bytes (empty input produces
///   empty output, matching GNU `base64`).
/// - When `padding` is `true`, strict PKCS#7 padding (1..=4 bytes) is always appended, so even
///   empty input produces a 5-character encoded padding block.
pub fn encode_stream<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    padding: bool,
    wrap_cols: usize,
) -> Result<(), CodecError> {
    let mut wrap = LineWrapWriter::new(writer, wrap_cols);
    let mut in_buf = [0u8; IO_BUF_SIZE];
    let mut out_buf = [0u8; ENCODE_OUT_BUF_SIZE];
    let mut carry = [0u8; 4];
    let mut carry_len = 0usize;

    loop {
        let n = reader.read(&mut in_buf)?;
        if n == 0 {
            break;
        }
        let mut slice = &in_buf[..n];
        let mut out_len = 0usize;

        if carry_len > 0 {
            let need = 4 - carry_len;
            let take = slice.len().min(need);
            carry[carry_len..carry_len + take].copy_from_slice(&slice[..take]);
            carry_len += take;
            slice = &slice[take..];

            if carry_len == 4 {
                out_buf[out_len..out_len + 5].copy_from_slice(&encode_block(carry));
                out_len += 5;
                carry_len = 0;
            }
        }

        let (chunks, remainder) = slice.as_chunks::<4>();
        for &chunk in chunks {
            if out_len + 5 > out_buf.len() {
                wrap.write_bytes(&out_buf[..out_len])?;
                out_len = 0;
            }
            out_buf[out_len..out_len + 5].copy_from_slice(&encode_block(chunk));
            out_len += 5;
        }

        if out_len > 0 {
            wrap.write_bytes(&out_buf[..out_len])?;
        }

        if !remainder.is_empty() {
            carry[..remainder.len()].copy_from_slice(remainder);
            carry_len = remainder.len();
        }
    }

    if padding {
        let pad_len = 4 - carry_len;
        carry[carry_len..4].fill(pad_len as u8);
        let encoded = encode_block(carry);
        wrap.write_bytes(&encoded)?;
    } else if carry_len != 0 {
        return Err(CodecError::UnalignedInput);
    }

    wrap.finish()?;
    Ok(())
}

/// Streams Z85 text from `reader`, decodes it, and writes raw binary bytes to `writer`.
///
/// - ASCII whitespace is ignored by default. If `ignore_garbage` is `true`, all non-alphabet
///   bytes are skipped.
/// - When `padding` is `false`, empty input decodes to empty output (matching GNU `base64`).
/// - When `padding` is `true`, strict PKCS#7 unpadding is enforced; empty input is rejected
///   because a valid padded stream is always non-empty.
pub fn decode_stream<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    ignore_garbage: bool,
    padding: bool,
) -> Result<(), CodecError> {
    let mut in_buf = [0u8; IO_BUF_SIZE];
    let mut out_buf = [0u8; IO_BUF_SIZE];
    let mut out_len = 0usize;

    let mut digits = [0u8; 5];
    let mut digit_len = 0usize;
    let mut pending_block: Option<[u8; 4]> = None;

    loop {
        let n = reader.read(&mut in_buf)?;
        if n == 0 {
            break;
        }

        for &b in &in_buf[..n] {
            let val = Z85_DECODE_TABLE[b as usize];
            if val != INVALID_CHAR {
                digits[digit_len] = val;
                digit_len += 1;

                if digit_len == 5 {
                    let decoded = decode_block(digits)?;
                    digit_len = 0;

                    let emit = if padding {
                        pending_block.replace(decoded)
                    } else {
                        Some(decoded)
                    };
                    if let Some(block) = emit {
                        if out_len + 4 > out_buf.len() {
                            writer.write_all(&out_buf[..out_len])?;
                            out_len = 0;
                        }
                        out_buf[out_len..out_len + 4].copy_from_slice(&block);
                        out_len += 4;
                    }
                }
            } else if b.is_ascii_whitespace() || ignore_garbage {
                continue;
            } else {
                return Err(CodecError::InvalidInput);
            }
        }
    }

    if digit_len != 0 {
        return Err(CodecError::InvalidInput);
    }

    if padding {
        let last_block = pending_block.ok_or(CodecError::InvalidPadding)?;
        let unpadded = unpad_block(&last_block)?;
        if out_len + unpadded.len() > out_buf.len() {
            writer.write_all(&out_buf[..out_len])?;
            out_len = 0;
        }
        out_buf[out_len..out_len + unpadded.len()].copy_from_slice(unpadded);
        out_len += unpadded.len();
    }

    if out_len > 0 {
        writer.write_all(&out_buf[..out_len])?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(data: &[u8], padding: bool) -> Result<String, CodecError> {
        let blocks = if padding {
            (data.len() / 4) + 1
        } else {
            data.len() / 4
        };
        let mut out = Vec::with_capacity(blocks * 5);
        let mut cursor = data;
        encode_stream(&mut cursor, &mut out, padding, 0)?;
        Ok(String::from_utf8(out).expect("Z85 alphabet is strictly ASCII"))
    }

    fn decode(input: &[u8], ignore_garbage: bool, padding: bool) -> Result<Vec<u8>, CodecError> {
        let mut out = Vec::with_capacity((input.len() / 5) * 4);
        let mut cursor = input;
        decode_stream(&mut cursor, &mut out, ignore_garbage, padding)?;
        Ok(out)
    }

    struct OneByteReader<'a> {
        data: &'a [u8],
        pos: usize,
    }

    impl<'a> OneByteReader<'a> {
        fn new(data: &'a [u8]) -> Self {
            Self { data, pos: 0 }
        }
    }

    impl Read for OneByteReader<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.data.len() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.data[self.pos];
            self.pos += 1;
            Ok(1)
        }
    }

    #[test]
    fn test_rfc32_helloworld() {
        let binary = [0x86, 0x4F, 0xD2, 0x6F, 0xB5, 0x59, 0xF7, 0x5B];
        let encoded = encode(&binary, false).unwrap();
        assert_eq!(encoded, "HelloWorld");

        let decoded = decode(encoded.as_bytes(), false, false).unwrap();
        assert_eq!(decoded, binary);
    }

    #[test]
    fn test_unaligned_error_without_padding() {
        let binary = b"Hello";
        assert!(matches!(
            encode(binary, false),
            Err(CodecError::UnalignedInput)
        ));
    }

    #[test]
    fn test_pkcs7_padding_roundtrip() {
        let binary = b"Hello, World!"; // 13 bytes
        let encoded = encode(binary, true).unwrap();
        let decoded = decode(encoded.as_bytes(), false, true).unwrap();
        assert_eq!(decoded, binary);
    }

    #[test]
    fn test_whitespace_and_garbage() {
        let input = "SGVs~bG8s~IFdv~cmxk~IQ=="; // '~' is not a valid Z85 character
        assert!(matches!(
            decode(input.as_bytes(), false, false),
            Err(CodecError::InvalidInput)
        ));

        let valid = "Hello World\n"; // Space and newline should be ignored by default
        let decoded = decode(valid.as_bytes(), false, false).unwrap();
        assert_eq!(decoded, [0x86, 0x4F, 0xD2, 0x6F, 0xB5, 0x59, 0xF7, 0x5B]);
    }

    #[test]
    fn test_ignore_garbage_enabled() {
        let noisy = b"He~ll\"oW\\or\x00ld\xFF\n";
        assert!(decode(noisy, false, false).is_err());

        let decoded = decode(noisy, true, false).unwrap();
        assert_eq!(decoded, [0x86, 0x4F, 0xD2, 0x6F, 0xB5, 0x59, 0xF7, 0x5B]);
    }

    #[test]
    fn test_empty_without_padding() {
        assert_eq!(encode(&[], false).unwrap(), "");
        assert_eq!(decode(b"", false, false).unwrap(), Vec::<u8>::new());
        assert_eq!(decode(b" \t\r\n", false, false).unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn test_empty_with_padding_strict_bijection() {
        let encoded = encode(&[], true).unwrap();
        assert_eq!(encoded.len(), 5);
        assert_eq!(decode(encoded.as_bytes(), false, true).unwrap(), b"");

        // Strict PKCS#7: a valid padded stream is never empty.
        assert!(matches!(
            decode(b"", false, true),
            Err(CodecError::InvalidPadding)
        ));
        assert!(matches!(
            decode(b" \t\r\n", false, true),
            Err(CodecError::InvalidPadding)
        ));
    }

    #[test]
    fn test_u32_boundaries_and_overflow() {
        let min_bytes = [0x00, 0x00, 0x00, 0x00];
        let max_bytes = [0xFF, 0xFF, 0xFF, 0xFF];

        assert_eq!(encode(&min_bytes, false).unwrap(), "00000");
        assert_eq!(decode(b"00000", false, false).unwrap(), min_bytes);

        assert_eq!(encode(&max_bytes, false).unwrap(), "%nSc0");
        assert_eq!(decode(b"%nSc0", false, false).unwrap(), max_bytes);

        // u32::MAX + 1 and 85^5 - 1 must be rejected.
        assert!(decode(b"%nSc1", false, false).is_err());
        assert!(decode(b"#####", false, false).is_err());
    }

    #[test]
    fn test_pkcs7_all_remainders() {
        for len in [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 13, 16] {
            let data: Vec<u8> = (0..len).map(|i| (i * 37 + 11) as u8).collect();
            let encoded = encode(&data, true).unwrap();
            assert_eq!(encoded.len(), ((len / 4) + 1) * 5);
            let decoded = decode(encoded.as_bytes(), false, true).unwrap();
            assert_eq!(decoded, data, "roundtrip failed for len={len}");
        }
    }

    #[test]
    fn test_pkcs7_invalid_padding_rejected() {
        let invalid_blocks: [[u8; 4]; 5] = [
            [0x00, 0x00, 0x00, 0x00], // pad_len == 0
            [0x00, 0x00, 0x00, 0x05], // pad_len == 5 (> 4)
            [0x00, 0x00, 0x00, 0xFF], // pad_len == 255
            [0x41, 0x42, 0x01, 0x02], // mismatched 2-byte pad
            [0x41, 0x03, 0x02, 0x03], // mismatched 3-byte pad
        ];

        for block in invalid_blocks {
            let encoded = encode(&block, false).unwrap();
            assert!(
                matches!(
                    decode(encoded.as_bytes(), false, true),
                    Err(CodecError::InvalidPadding)
                ),
                "expected invalid PKCS#7 padding error for block {block:?}"
            );
        }
    }

    #[test]
    fn test_invalid_decode_lengths() {
        for bad in [b"a".as_slice(), b"ab", b"abc", b"abcd", b"HelloW"] {
            assert!(decode(bad, false, false).is_err());
        }
    }

    #[test]
    fn test_streaming_one_byte_reads_and_wrapping() {
        let payload = b"Hello, streaming Z85 world!";
        let mut reader = OneByteReader::new(payload);
        let mut encoded = Vec::new();
        encode_stream(&mut reader, &mut encoded, true, 7).unwrap();
        assert!(encoded.ends_with(b"\n"));

        let mut dec_reader = OneByteReader::new(&encoded);
        let mut decoded = Vec::new();
        decode_stream(&mut dec_reader, &mut decoded, false, true).unwrap();
        assert_eq!(decoded, payload);
    }
}
