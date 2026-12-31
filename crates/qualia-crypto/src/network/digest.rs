//! SHA-384 typed digest. Compact q_hash is never produced here.

use sha2::{Digest, Sha384};

use super::errors::CryptoError;
use super::types::SHA384_LEN;
use qualia_qdnf_types::types::StrongDigest;

/// SHA-384 digest of `data` as a `StrongDigest`.
pub fn sha384(data: &[u8]) -> StrongDigest {
    let mut hasher = Sha384::new();
    hasher.update(data);
    let out = hasher.finalize();
    let mut d = StrongDigest::ZERO;
    d.0.copy_from_slice(&out);
    d
}

/// SHA-384 into caller `out`; returns digest length.
pub fn sha384_into(data: &[u8], out: &mut [u8]) -> Result<usize, CryptoError> {
    if out.len() < SHA384_LEN {
        return Err(CryptoError::Capacity);
    }
    let digest = sha384(data);
    out[..SHA384_LEN].copy_from_slice(&digest.0);
    Ok(SHA384_LEN)
}

/// Pure-Rust FIPS 202 SHAKE256 XOF writing arbitrary output length into `out`.
pub fn shake256_xof(parts: &[&[u8]], out: &mut [u8]) {
    const RATE: usize = 136; // 1088 bits
    const RC: [u64; 24] = [
        0x0000_0000_0000_0001, 0x0000_0000_0000_8082, 0x8000_0000_0000_808a, 0x8000_0000_8000_8000,
        0x0000_0000_0000_808b, 0x0000_0000_8000_0001, 0x8000_0000_8000_8081, 0x8000_0000_0000_8009,
        0x0000_0000_0000_008a, 0x0000_0000_0000_0088, 0x0000_0000_8000_8009, 0x0000_0000_8000_000a,
        0x0000_0000_8000_808b, 0x8000_0000_0000_008b, 0x8000_0000_0000_8089, 0x8000_0000_0000_8003,
        0x8000_0000_0000_8002, 0x8000_0000_0000_0080, 0x0000_0000_0000_800a, 0x8000_0000_8000_000a,
        0x8000_0000_8000_8081, 0x8000_0000_0000_8080, 0x0000_0000_8000_0001, 0x8000_0000_8000_8008,
    ];
    const RHO: [u32; 24] = [
        1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44,
    ];
    const PI: [usize; 24] = [
        10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1,
    ];

    fn keccak_f1600(st: &mut [u64; 25]) {
        for &rc in &RC {
            let mut c = [0u64; 5];
            for x in 0..5 {
                c[x] = st[x] ^ st[x + 5] ^ st[x + 10] ^ st[x + 15] ^ st[x + 20];
            }
            for x in 0..5 {
                let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
                for y in 0..5 {
                    st[x + 5 * y] ^= d;
                }
            }
            let mut t = st[1];
            for i in 0..24 {
                let j = PI[i];
                let tmp = st[j];
                st[j] = t.rotate_left(RHO[i]);
                t = tmp;
            }
            for y in 0..5 {
                let row = [
                    st[5 * y],
                    st[5 * y + 1],
                    st[5 * y + 2],
                    st[5 * y + 3],
                    st[5 * y + 4],
                ];
                for x in 0..5 {
                    st[5 * y + x] = row[x] ^ ((!row[(x + 1) % 5]) & row[(x + 2) % 5]);
                }
            }
            st[0] ^= rc;
        }
    }

    let mut st = [0u64; 25];
    let mut block = [0u8; RATE];
    let mut pos = 0usize;

    for part in parts {
        for &b in *part {
            block[pos] = b;
            pos += 1;
            if pos == RATE {
                for i in 0..(RATE / 8) {
                    st[i] ^= u64::from_le_bytes(block[i * 8..i * 8 + 8].try_into().unwrap());
                }
                keccak_f1600(&mut st);
                block = [0u8; RATE];
                pos = 0;
            }
        }
    }
    // SHAKE256 domain separation suffix 0x1F and multi-rate padding 0x80.
    block[pos] ^= 0x1F;
    block[RATE - 1] ^= 0x80;
    for i in 0..(RATE / 8) {
        st[i] ^= u64::from_le_bytes(block[i * 8..i * 8 + 8].try_into().unwrap());
    }
    keccak_f1600(&mut st);

    let mut written = 0usize;
    while written < out.len() {
        for i in 0..(RATE / 8) {
            if written >= out.len() {
                break;
            }
            let lane = st[i].to_le_bytes();
            let take = (out.len() - written).min(8);
            out[written..written + take].copy_from_slice(&lane[..take]);
            written += take;
        }
        if written < out.len() {
            keccak_f1600(&mut st);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_is_stable() {
        let a = sha384(b"");
        let b = sha384(b"");
        assert_eq!(a, b);
        assert_ne!(a, StrongDigest::ZERO);
    }

    #[test]
    fn short_output_is_capacity() {
        let mut buf = [0u8; 8];
        assert_eq!(sha384_into(b"x", &mut buf), Err(CryptoError::Capacity));
    }

    #[test]
    fn shake256_empty_matches_nist_fips202_vector() {
        let mut out = [0u8; 32];
        shake256_xof(&[b""], &mut out);
        assert_eq!(
            hex::encode(out),
            "46b9dd2b0ba88d13233b3feb743eeb243fcd52ea62b81b82b50c27646ed5762f"
        );
    }
}
