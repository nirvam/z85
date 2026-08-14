//! Z85 encoder and decoder with optional PKCS#7 padding support.

/// The 85 ASCII characters used for Z85 encoding (ZeroMQ RFC 32).
pub const Z85_CHARS: &[u8; 85] =
    b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#";

/// Lookup table mapping ASCII byte to Z85 value (0..=84), or 255 for invalid characters.
static Z85_DECODE_TABLE: [u8; 256] = {
    let mut table = [255u8; 256];
    let mut i = 0;
    while i < 85 {
        table[Z85_CHARS[i] as usize] = i as u8;
        i += 1;
    }
    table
};

/// Encodes binary data into Z85 string.
///
/// If `padding` is true, PKCS#7 padding is applied to align data to 4 bytes.
/// If `padding` is false, returns an error if `data.len()` is not a multiple of 4.
pub fn encode(data: &[u8], padding: bool) -> Result<String, &'static str> {
    let mut input_data = Vec::new();
    let bytes_to_encode = if padding {
        let pad_len = 4 - (data.len() % 4);
        input_data.reserve(data.len() + pad_len);
        input_data.extend_from_slice(data);
        input_data.resize(data.len() + pad_len, pad_len as u8);
        input_data.as_slice()
    } else {
        if data.len() % 4 != 0 {
            return Err(
                "z85: input length must be a multiple of 4 bytes (use -p/--padding to pad)",
            );
        }
        data
    };

    let mut out = String::with_capacity((bytes_to_encode.len() / 4) * 5);
    for chunk in bytes_to_encode.chunks_exact(4) {
        let value = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        out.push(Z85_CHARS[(value / 52_200_625) as usize % 85] as char);
        out.push(Z85_CHARS[(value / 614_125) as usize % 85] as char);
        out.push(Z85_CHARS[(value / 7225) as usize % 85] as char);
        out.push(Z85_CHARS[(value / 85) as usize % 85] as char);
        out.push(Z85_CHARS[(value % 85) as usize] as char);
    }

    Ok(out)
}

/// Decodes Z85 string into binary data.
///
/// If `ignore_garbage` is true, non-Z85 characters (other than whitespace) are skipped.
/// If `padding` is true, PKCS#7 unpadding is performed on the decoded output.
pub fn decode(input: &[u8], ignore_garbage: bool, padding: bool) -> Result<Vec<u8>, &'static str> {
    let mut char_buf = Vec::with_capacity(input.len());

    for &b in input {
        if Z85_DECODE_TABLE[b as usize] != 255 {
            char_buf.push(b);
        } else if b.is_ascii_whitespace() || ignore_garbage {
            continue;
        } else {
            return Err("z85: invalid input");
        }
    }

    if char_buf.len() % 5 != 0 {
        return Err("z85: invalid input");
    }

    let mut raw_bytes = Vec::with_capacity((char_buf.len() / 5) * 4);
    for chunk in char_buf.chunks_exact(5) {
        let v0 = Z85_DECODE_TABLE[chunk[0] as usize] as u64;
        let v1 = Z85_DECODE_TABLE[chunk[1] as usize] as u64;
        let v2 = Z85_DECODE_TABLE[chunk[2] as usize] as u64;
        let v3 = Z85_DECODE_TABLE[chunk[3] as usize] as u64;
        let v4 = Z85_DECODE_TABLE[chunk[4] as usize] as u64;

        let value = v0 * 52_200_625 + v1 * 614_125 + v2 * 7225 + v3 * 85 + v4;
        if value > u32::MAX as u64 {
            return Err("z85: invalid input");
        }
        let val32 = value as u32;
        raw_bytes.extend_from_slice(&val32.to_be_bytes());
    }

    if padding && !raw_bytes.is_empty() {
        let last_byte = *raw_bytes.last().unwrap();
        let pad_len = last_byte as usize;
        if (1..=4).contains(&pad_len) && raw_bytes.len() >= pad_len {
            let start = raw_bytes.len() - pad_len;
            if raw_bytes[start..].iter().all(|&b| b == last_byte) {
                raw_bytes.truncate(start);
            } else {
                return Err("z85: invalid input");
            }
        } else {
            return Err("z85: invalid input");
        }
    }

    Ok(raw_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(encode(binary, false).is_err());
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
        assert!(decode(input.as_bytes(), false, false).is_err());

        let valid = "Hello World\n"; // Space and newline should be ignored by default
        let decoded = decode(valid.as_bytes(), false, false).unwrap();
        assert_eq!(decoded, [0x86, 0x4F, 0xD2, 0x6F, 0xB5, 0x59, 0xF7, 0x5B]);
    }
}
