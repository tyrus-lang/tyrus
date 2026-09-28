//! Entry point for the `compress_decompress` fuzz target. The first byte picks
//! a format (or detection) and a level; the rest is decoded with small limits,
//! which must never panic or produce more than they allow, and compressed and
//! decoded back, which must give the same bytes.

use crate::codec::{compress, decompress, CodecError, Format, Limits};

const LIMITS: Limits = Limits {
    max_output: 4 * 1024 * 1024,
    max_ratio: 200,
};

const FORMATS: [Format; 4] = [
    Format::Gzip,
    Format::Deflate,
    Format::DeflateRaw,
    Format::Brotli,
];

pub fn compress_and_decompress(data: &[u8]) {
    let Some((&selector, payload)) = data.split_first() else {
        return;
    };
    let format = FORMATS[usize::from(selector) % FORMATS.len()];
    let requested = if selector & 0x80 == 0 {
        Some(format)
    } else {
        None
    };
    match decompress(payload, requested, LIMITS) {
        Ok(output) => assert!(output.len() as u64 <= LIMITS.max_output),
        Err(CodecError::InvalidLevel) => panic!("decoding never reports a level"),
        Err(_) => {}
    }
    let level = i32::from(selector >> 2) % 10;
    let packed = compress(payload, format, Some(level)).expect("every input compresses");
    let generous = Limits {
        max_output: u64::MAX,
        max_ratio: u32::MAX,
    };
    assert_eq!(
        decompress(&packed, Some(format), generous).expect("own output decodes"),
        payload
    );
}
