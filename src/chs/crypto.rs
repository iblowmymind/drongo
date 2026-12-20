//! The Authentication Protocol's encryption (XSIS 098404 section 5):
//! DES in Electronic Code Book mode, cipher block chaining with checksum
//! (CBCC: CBC from a zero vector, the last plain block also XORed with
//! the sum of those before it), and the strong key made from a password.

use des::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use des::Des;

pub type Block = [u8; 8];

fn des(key: &Block) -> Des {
    Des::new(&(*key).into())
}

pub fn ecb_encrypt(key: &Block, b: Block) -> Block {
    let mut a = b.into();
    des(key).encrypt_block(&mut a);
    a.into()
}

pub fn ecb_decrypt(key: &Block, b: Block) -> Block {
    let mut a = b.into();
    des(key).decrypt_block(&mut a);
    a.into()
}

fn xor(a: Block, b: Block) -> Block {
    std::array::from_fn(|i| a[i] ^ b[i])
}

fn blocks(data: &[u8]) -> Vec<Block> {
    data.chunks(8)
        .map(|c| {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            b
        })
        .collect()
}

/// CBCC encryption of `data`, zero-filled to whole blocks.
pub fn cbcc_encrypt(key: &Block, data: &[u8]) -> Vec<u8> {
    let d = des(key);
    let plain = blocks(data);
    let n = plain.len();
    let mut sum = [0u8; 8];
    let mut prev = [0u8; 8];
    let mut out = Vec::with_capacity(n * 8);
    for (i, p) in plain.into_iter().enumerate() {
        let mut x = xor(p, prev);
        if i + 1 == n {
            x = xor(x, sum);
        }
        sum = xor(sum, p);
        let mut a = x.into();
        d.encrypt_block(&mut a);
        prev = a.into();
        out.extend_from_slice(&prev);
    }
    out
}

/// CBCC decryption; `data` must be whole blocks.
pub fn cbcc_decrypt(key: &Block, data: &[u8]) -> Option<Vec<u8>> {
    if !data.len().is_multiple_of(8) {
        return None;
    }
    let d = des(key);
    let cipher = blocks(data);
    let n = cipher.len();
    let mut sum = [0u8; 8];
    let mut prev = [0u8; 8];
    let mut out = Vec::with_capacity(data.len());
    for (i, c) in cipher.into_iter().enumerate() {
        let mut a = c.into();
        d.decrypt_block(&mut a);
        let mut p = xor(a.into(), prev);
        if i + 1 == n {
            p = xor(p, sum);
        }
        sum = xor(sum, p);
        prev = c;
        out.extend_from_slice(&p);
    }
    Some(out)
}

/// Each octet's low bit set to make its parity odd.
pub fn odd_parity(mut k: Block) -> Block {
    for b in &mut k {
        let high = *b & 0xfe;
        *b = high | u8::from(high.count_ones() % 2 == 0);
    }
    k
}

/// The 16-bit character codes of a password as the protocol takes them:
/// ASCII capitals made small.
fn codes(password: &str) -> Vec<u16> {
    password.chars().map(|c| c.to_ascii_lowercase() as u32 as u16).collect()
}

/// A password's strong key (XSIS 098404 section 5.3): its codes in
/// 64-bit blocks; starting from zero, the value so far is the key each
/// block is encrypted with, and the result is given odd parity. This is
/// how the SDS 14 fsadmin (Create_Strong_Key_From_Pas: ATH_BUILD_KEY of
/// the running value, ATH_ENCRYPT_ECB of the block) and PARC's Cedar
/// XNSAuthImpl (StrongKeyFromPassword: EncryptBlock[key~ki, from~bi])
/// make it, and the key ViewPoint 2.0's Installer logs on with.
pub fn strong_key(password: &str) -> Block {
    let bytes: Vec<u8> = codes(password).iter().flat_map(|c| c.to_be_bytes()).collect();
    let mut k = [0u8; 8];
    for b in blocks(&bytes) {
        k = ecb_encrypt(&odd_parity(k), b);
    }
    odd_parity(k)
}

/// The strong key Drongo made before it followed SDS and Cedar (each
/// block the key the value so far was encrypted with). Kept only so a
/// prefix made then can still check its users' passwords and store the
/// right key in place of this one.
pub fn strong_key_before_sds_order(password: &str) -> Block {
    let bytes: Vec<u8> = codes(password).iter().flat_map(|c| c.to_be_bytes()).collect();
    let mut k = [0u8; 8];
    for b in blocks(&bytes) {
        k = ecb_encrypt(&b, k);
    }
    odd_parity(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_key_encrypts_each_block_with_the_value_so_far_as_sds_and_cedar_do() {
        // E[k, b] with k from zero: what SDS 14's Create_Strong_Key_From_Pas
        // and Cedar's StrongKeyFromPassword compute for "Cat".
        assert_eq!(strong_key("Cat"), [0o235, 0o135, 0o323, 0o136, 0o307, 0o1, 0o222, 0o7]);
        assert_eq!(strong_key("cat"), strong_key("CAT"));
        // XSIS 098404 section 5.3's worked example, [142B, 337B, 332B, 315B,
        // 172B, 224B, 230B, 40B], comes out only the other way round, the
        // way Drongo used to make keys.
        assert_eq!(strong_key_before_sds_order("Cat"), [0o142, 0o337, 0o332, 0o315, 0o172, 0o224, 0o230, 0o40]);
    }

    #[test]
    fn cbcc_round_trips_and_a_changed_block_spoils_the_checksum() {
        let k = strong_key("secret");
        let data: Vec<u8> = (0..20).collect();
        let c = cbcc_encrypt(&k, &data);
        assert_eq!(c.len(), 24);
        let p = cbcc_decrypt(&k, &c).unwrap();
        assert_eq!(&p[..20], &data[..]);
        assert_eq!(&p[20..], &[0, 0, 0, 0]);
        let mut bad = c.clone();
        bad[3] ^= 1;
        assert_ne!(cbcc_decrypt(&k, &bad).unwrap()[16..], p[16..], "the last block carries the checksum");
    }
}
