//! Standard base64 (RFC 4648, with padding), for the files the API
//! carries: fonts and boot files sent, printed PDFs received.  A dozen
//! lines here rather than a dependency; Drongo's own copy is in its API.

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const DEC: [u8; 256] = {
    let mut t = [0xFF; 256];
    let mut i = 0usize;
    while i < 64 {
        t[ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    t
};

pub fn encode(data: &[u8]) -> String {
    let mut out = Vec::with_capacity(data.len().div_ceil(3) * 4);
    let mut iter = data.chunks_exact(3);
    for c in &mut iter {
        let [b0, b1, b2] = [c.first().copied().unwrap_or(0), c.get(1).copied().unwrap_or(0), c.get(2).copied().unwrap_or(0)];
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        for shift in [18, 12, 6, 0] {
            let idx = ((n >> shift) & 63) as usize;
            out.push(ALPHABET.get(idx).copied().unwrap_or(b'='));
        }
    }
    let rem = iter.remainder();
    if !rem.is_empty() {
        let b0 = rem.first().copied().unwrap_or(0);
        let b1 = rem.get(1).copied().unwrap_or(0);
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8);
        out.push(ALPHABET.get(((n >> 18) & 63) as usize).copied().unwrap_or(b'='));
        out.push(ALPHABET.get(((n >> 12) & 63) as usize).copied().unwrap_or(b'='));
        out.push(if rem.len() == 2 { ALPHABET.get(((n >> 6) & 63) as usize).copied().unwrap_or(b'=') } else { b'=' });
        out.push(b'=');
    }
    String::from_utf8(out).unwrap_or_default()
}

/// None when `s` is not base64.
pub fn decode(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=');
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes() {
        let v = DEC.get(usize::from(c)).copied()?;
        if v == 0xFF {
            return None;
        }
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits & 0xff) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_every_length_and_matches_the_standard() {
        assert_eq!(encode(b"Man"), "TWFu");
        assert_eq!(encode(b"Ma"), "TWE=");
        assert_eq!(encode(b"M"), "TQ==");
        for n in 0..40u8 {
            let data: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(decode(&encode(&data)), Some(data));
        }
        assert_eq!(decode("not base64!"), None);
    }
}
