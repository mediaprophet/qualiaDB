// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `HDC1` offline `<= 1 MiB` sanctuary hyperdimensional computing cartridges (`8,192`-bit),
//! unbiased majority bundling, nearest-prototype classification, and pinned `ML-DSA-65` verification.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{ct_eq_32, decode_mldsa65_vk, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};

use crate::BioError;

pub const HDC_DIM_BITS: usize = 8_192;
pub const HDC_WORDS: usize = HDC_DIM_BITS / 64;
pub const HDC_PROTOTYPE_BYTES: usize = HDC_WORDS * 8;
pub const HDC_CARTRIDGE_MAX_BYTES: usize = 1_048_576;
pub const MAGIC_HDC_CARTRIDGE: [u8; 4] = *b"HDC1";
pub const CTX_HDC_SANCTUARY_CARTRIDGE: &[u8] = b"qualia-bio-pouw/hdc1-cartridge/v1";

/// 64-byte header for an offline `<= 1 MiB` `Wellfair` (`Sphere::Selfhood`) `HDC1` cartridge.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HdcSanctuaryCartridgeHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub class_count: u16,
    pub dim_bits: u32,
    pub payload_len: u32,
    pub zero_phi_flag: u8,
    pub reserved_pad: [u8; 7],
    pub ontology_qhash: u64,
    pub payload_blake3: [u8; 32],
}

const _: () = {
    assert!(size_of::<HdcSanctuaryCartridgeHeader>() == 64);
    assert!(align_of::<HdcSanctuaryCartridgeHeader>() == 8);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, magic) == 0);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, version) == 4);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, class_count) == 6);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, dim_bits) == 8);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, payload_len) == 12);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, zero_phi_flag) == 16);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, reserved_pad) == 17);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, ontology_qhash) == 24);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, payload_blake3) == 32);
};

impl HdcSanctuaryCartridgeHeader {
    /// Validates magic, version, `8,192`-bit width, zero-PHI flag, `<= 1 MiB` cap, and BLAKE3 digest.
    pub fn validate(&self, payload: &[u8]) -> Result<(), BioError> {
        if self.magic != MAGIC_HDC_CARTRIDGE || self.version != 1 {
            return Err(BioError::InvalidCartridge);
        }
        if self.reserved_pad != [0u8; 7] {
            return Err(BioError::NonZeroPadding);
        }
        if self.zero_phi_flag != 1 {
            return Err(BioError::ZeroPhiRequired);
        }
        if self.dim_bits != HDC_DIM_BITS as u32 || self.class_count == 0 {
            return Err(BioError::InvalidCartridge);
        }
        let expected = usize::from(self.class_count)
            .checked_mul(HDC_PROTOTYPE_BYTES)
            .ok_or(BioError::ArithmeticOverflow)?;
        if expected > HDC_CARTRIDGE_MAX_BYTES
            || payload.len() != expected
            || usize::try_from(self.payload_len).ok() != Some(expected)
        {
            return Err(BioError::InvalidCartridge);
        }
        if !ct_eq_32(&self.payload_blake3, blake3::hash(payload).as_bytes()) {
            return Err(BioError::WitnessMismatch);
        }
        Ok(())
    }
}

/// Computes the canonical signing digest for an `HDC1` cartridge header and bound payload hash.
pub fn hdc_cartridge_signing_digest(hdr: &HdcSanctuaryCartridgeHeader) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/hdc1-sig/v1\0");
    h.update(&hdr.magic);
    h.update(&hdr.version.to_le_bytes());
    h.update(&hdr.class_count.to_le_bytes());
    h.update(&hdr.dim_bits.to_le_bytes());
    h.update(&hdr.payload_len.to_le_bytes());
    h.update(&[hdr.zero_phi_flag]);
    h.update(&hdr.reserved_pad);
    h.update(&hdr.ontology_qhash.to_le_bytes());
    h.update(&hdr.payload_blake3);
    *h.finalize().as_bytes()
}

/// Validates an `HDC1` cartridge header, payload BLAKE3, pinned issuer key digest, and `ML-DSA-65` signature.
pub fn verify_hdc_cartridge_signed(
    hdr: &HdcSanctuaryCartridgeHeader,
    payload: &[u8],
    issuer_pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
    trusted_issuer_pk_digests: &[[u8; 32]],
) -> Result<(), BioError> {
    hdr.validate(payload)?;
    let pk_digest = *blake3::hash(issuer_pk_bytes).as_bytes();
    let mut trusted = false;
    for pinned in trusted_issuer_pk_digests {
        trusted |= ct_eq_32(&pk_digest, pinned);
    }
    if !trusted {
        return Err(BioError::UntrustedCartridgeIssuer);
    }
    let vk = decode_mldsa65_vk(issuer_pk_bytes).map_err(|_| BioError::InvalidCartridgeSignature)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice())
        .map_err(|_| BioError::InvalidCartridgeSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(BioError::InvalidCartridgeSignature)?;
    let digest = hdc_cartridge_signing_digest(hdr);
    if !vk.verify_with_context(&digest, CTX_HDC_SANCTUARY_CARTRIDGE, &sig) {
        return Err(BioError::InvalidCartridgeSignature);
    }
    Ok(())
}

/// Classification result returned by [`hdc_classify_nearest`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HdcClassifyResult {
    Unique { class_index: u16, distance: u32 },
    AmbiguousTie { best_distance: u32, first_class: u16, second_class: u16 },
}

/// Nearest-prototype Hamming classifier over a validated `HDC1` cartridge payload.
/// Explicitly reports [`HdcClassifyResult::AmbiguousTie`] on equal minimum distances.
pub fn hdc_classify_nearest(
    hdr: &HdcSanctuaryCartridgeHeader,
    payload: &[u8],
    query: &[u64; HDC_WORDS],
) -> Result<HdcClassifyResult, BioError> {
    hdr.validate(payload)?;
    let mut best_dist = u32::MAX;
    let mut best_idx = 0u16;
    let mut tie_idx: Option<u16> = None;

    for cls in 0..hdr.class_count {
        let base = usize::from(cls) * HDC_PROTOTYPE_BYTES;
        let mut dist = 0u32;
        for w in 0..HDC_WORDS {
            let off = base + w * 8;
            let word = u64::from_le_bytes([
                payload[off], payload[off + 1], payload[off + 2], payload[off + 3],
                payload[off + 4], payload[off + 5], payload[off + 6], payload[off + 7],
            ]);
            dist += (word ^ query[w]).count_ones();
        }
        if dist < best_dist {
            best_dist = dist;
            best_idx = cls;
            tie_idx = None;
        } else if dist == best_dist && tie_idx.is_none() {
            tie_idx = Some(cls);
        }
    }

    match tie_idx {
        Some(second) => Ok(HdcClassifyResult::AmbiguousTie {
            best_distance: best_dist,
            first_class: best_idx,
            second_class: second,
        }),
        None => Ok(HdcClassifyResult::Unique {
            class_index: best_idx,
            distance: best_dist,
        }),
    }
}

/// Bipolar `8,192`-bit `HDC` XOR binding (`a ^ b`).
pub fn hdc_bind_xor(a: &[u64; HDC_WORDS], b: &[u64; HDC_WORDS]) -> [u64; HDC_WORDS] {
    let mut out = [0u64; HDC_WORDS];
    for i in 0..HDC_WORDS {
        out[i] = a[i] ^ b[i];
    }
    out
}

/// Bit-exact cyclic permutation across an `8,192`-bit `HDC` hypervector.
pub fn hdc_permute_cyclic(v: &[u64; HDC_WORDS], shift_bits: usize) -> [u64; HDC_WORDS] {
    let shift = shift_bits % HDC_DIM_BITS;
    if shift == 0 {
        return *v;
    }
    let (word_shift, bit_shift) = (shift / 64, shift % 64);
    let mut out = [0u64; HDC_WORDS];
    for i in 0..HDC_WORDS {
        let lo = v[(i + HDC_WORDS - word_shift) % HDC_WORDS];
        out[i] = if bit_shift == 0 {
            lo
        } else {
            let hi = v[(i + HDC_WORDS - word_shift - 1) % HDC_WORDS];
            (lo << bit_shift) | (hi >> (64 - bit_shift))
        };
    }
    out
}

/// Deterministic integer majority-vote bundling of `8,192`-bit `HDC` hypervectors with an
/// unbiased order-independent `BLAKE3` tie-breaker on exact 50/50 bit splits.
pub fn hdc_bundle_majority(vectors: &[[u64; HDC_WORDS]]) -> Result<[u64; HDC_WORDS], BioError> {
    if vectors.is_empty() {
        return Err(BioError::InvalidDimensions);
    }
    let n = vectors.len();
    let mut xor_acc = [0u64; HDC_WORDS];
    for vec in vectors {
        for w in 0..HDC_WORDS {
            xor_acc[w] ^= vec[w];
        }
    }
    let mut tie_h = blake3::Hasher::new();
    tie_h.update(b"qualia-bio-pouw/hdc-tie/v1\0");
    tie_h.update(&(n as u64).to_le_bytes());
    for w in xor_acc {
        tie_h.update(&w.to_le_bytes());
    }
    let mut tie_xof = tie_h.finalize_xof();
    let mut tie_buf = [0u8; 8];
    let mut out = [0u64; HDC_WORDS];
    for w in 0..HDC_WORDS {
        tie_xof.fill(&mut tie_buf);
        let tie_word = u64::from_le_bytes(tie_buf);
        let mut word = 0u64;
        for b in 0..64 {
            let mut ones = 0usize;
            for vec in vectors {
                ones += ((vec[w] >> b) & 1) as usize;
            }
            if ones * 2 > n || (ones * 2 == n && ((tie_word >> b) & 1) == 1) {
                word |= 1u64 << b;
            }
        }
        out[w] = word;
    }
    Ok(out)
}

/// Exact Hamming distance (`0..=8,192`) between two `8,192`-bit `HDC` hypervectors.
pub fn hdc_hamming_distance(a: &[u64; HDC_WORDS], b: &[u64; HDC_WORDS]) -> u32 {
    let mut dist = 0u32;
    for i in 0..HDC_WORDS {
        dist += (a[i] ^ b[i]).count_ones();
    }
    dist
}
