// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! QR-free `Anchor128` GF(256) Reed-Solomon RS(16,12) codec with single-symbol error correction
//! and guaranteed rejection of 2- and 3-symbol corruptions (`d_min = 5`).

use core::mem::{align_of, offset_of, size_of};

const RS_GENERATOR: [u8; 4] = compute_rs_gen();
const RS_ROOTS: [u8; 4] = [1, 2, 4, 8];
const RS_ALPHA: u8 = 2;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum AnchorDomain {
    DidQ42 = 0x01,
    DidQi = 0x02,
    FiscalSeal = 0x03,
    GuildPatronage = 0x04,
}

impl AnchorDomain {
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::DidQ42),
            0x02 => Some(Self::DidQi),
            0x03 => Some(Self::FiscalSeal),
            0x04 => Some(Self::GuildPatronage),
            _ => None,
        }
    }

    #[inline]
    pub const fn domain_tag(self) -> &'static [u8] {
        match self {
            Self::DidQ42 => b"qualia-anchor128/did:q42/v1\0",
            Self::DidQi => b"qualia-anchor128/did:qi/v1\0",
            Self::FiscalSeal => b"qualia-anchor128/fiscal-seal/v1\0",
            Self::GuildPatronage => b"qualia-anchor128/guild-patronage/v1\0",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AnchorError {
    DomainMismatch,
    ParityCheckFailed,
    UncorrectableError,
}

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Anchor128 {
    pub payload: [u8; 12],
    pub parity: [u8; 4],
}

const _: () = {
    assert!(size_of::<Anchor128>() == 16 && align_of::<Anchor128>() == 8);
    assert!(offset_of!(Anchor128, payload) == 0);
    assert!(offset_of!(Anchor128, parity) == 12);
};

impl Anchor128 {
    pub const fn to_bytes(&self) -> [u8; 16] {
        let mut out = [0u8; 16];
        let mut i = 0;
        while i < 12 {
            out[i] = self.payload[i];
            i += 1;
        }
        let mut j = 0;
        while j < 4 {
            out[12 + j] = self.parity[j];
            j += 1;
        }
        out
    }

    pub const fn from_bytes(bytes: &[u8; 16]) -> Self {
        let mut payload = [0u8; 12];
        let mut parity = [0u8; 4];
        let mut i = 0;
        while i < 12 {
            payload[i] = bytes[i];
            i += 1;
        }
        let mut j = 0;
        while j < 4 {
            parity[j] = bytes[12 + j];
            j += 1;
        }
        Self { payload, parity }
    }
}

#[inline]
const fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut acc: u8 = 0;
    let mut i = 0;
    while i < 8 {
        if (b & 1) != 0 {
            acc ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1D;
        }
        b >>= 1;
        i += 1;
    }
    acc
}

#[inline]
const fn gf_pow(mut base: u8, mut exp: u32) -> u8 {
    let mut result = 1u8;
    while exp > 0 {
        if (exp & 1) != 0 {
            result = gf_mul(result, base);
        }
        base = gf_mul(base, base);
        exp >>= 1;
    }
    result
}

#[inline]
const fn gf_inv(a: u8) -> u8 {
    if a == 0 {
        0
    } else {
        gf_pow(a, 254)
    }
}

const fn compute_rs_gen() -> [u8; 4] {
    let mut c = [1u8, 0, 0, 0, 0];
    let roots = [1u8, 2u8, 4u8, 8u8];
    let mut r_idx = 0;
    while r_idx < 4 {
        let r = roots[r_idx];
        let mut next = [0u8; 5];
        let mut i = 0;
        while i < 4 {
            next[i + 1] ^= c[i];
            next[i] ^= gf_mul(c[i], r);
            i += 1;
        }
        c = next;
        r_idx += 1;
    }
    [c[0], c[1], c[2], c[3]]
}

pub const fn rs_parity_encode(payload: &[u8; 12]) -> [u8; 4] {
    let mut rem = [0u8; 4];
    let mut i = 0;
    while i < 12 {
        let fb = payload[i] ^ rem[0];
        rem[0] = rem[1] ^ gf_mul(fb, RS_GENERATOR[3]);
        rem[1] = rem[2] ^ gf_mul(fb, RS_GENERATOR[2]);
        rem[2] = rem[3] ^ gf_mul(fb, RS_GENERATOR[1]);
        rem[3] = gf_mul(fb, RS_GENERATOR[0]);
        i += 1;
    }
    rem
}

/// Evaluates the four RS(16,12) syndrome values `[S_0, S_1, S_2, S_3]` at roots `[1, 2, 4, 8]`.
pub const fn rs_syndromes(codeword: &[u8; 16]) -> [u8; 4] {
    let mut syn = [0u8; 4];
    let mut r_idx = 0;
    while r_idx < 4 {
        let root = RS_ROOTS[r_idx];
        let mut acc = 0u8;
        let mut i = 0;
        while i < 16 {
            acc = gf_mul(acc, root) ^ codeword[i];
            i += 1;
        }
        syn[r_idx] = acc;
        r_idx += 1;
    }
    syn
}

pub const fn rs_verify_codeword(codeword: &[u8; 16]) -> bool {
    let s = rs_syndromes(codeword);
    s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0
}

/// Detects and repairs up to 1 corrupted GF(256) byte in an RS(16,12) codeword.
///
/// Because RS(16,12) has `d_min = 5`, single-symbol decoding guarantees `3 + 1 < 5`,
/// so every 2-byte and 3-byte corruption is mathematically rejected without miscorrection.
pub const fn rs_correct_single_error(
    codeword: &[u8; 16],
) -> Result<([u8; 16], Option<usize>), AnchorError> {
    let s = rs_syndromes(codeword);
    if s[0] == 0 && s[1] == 0 && s[2] == 0 && s[3] == 0 {
        return Ok((*codeword, None));
    }
    if s[0] == 0 {
        return Err(AnchorError::UncorrectableError);
    }
    let err_mag = s[0];
    let err_loc = gf_mul(s[1], gf_inv(s[0]));
    if gf_mul(s[1], err_loc) != s[2] || gf_mul(s[2], err_loc) != s[3] {
        return Err(AnchorError::UncorrectableError);
    }
    let mut idx = 0usize;
    let mut found: Option<usize> = None;
    while idx < 16 {
        let deg = (15 - idx) as u32;
        if gf_pow(RS_ALPHA, deg) == err_loc {
            found = Some(idx);
            break;
        }
        idx += 1;
    }
    let err_idx = match found {
        Some(pos) => pos,
        None => return Err(AnchorError::UncorrectableError),
    };
    let mut repaired = *codeword;
    repaired[err_idx] ^= err_mag;
    if !rs_verify_codeword(&repaired) {
        return Err(AnchorError::UncorrectableError);
    }
    Ok((repaired, Some(err_idx)))
}

pub fn derive_anchor128(
    domain: AnchorDomain,
    subject_digest: &[u8; 32],
    ontology_qhash: u64,
    branch_q: u8,
) -> Anchor128 {
    let mut h = blake3::Hasher::new();
    h.update(domain.domain_tag());
    h.update(&[domain.as_u8(), branch_q]);
    h.update(&ontology_qhash.to_le_bytes());
    h.update(subject_digest);
    let digest = h.finalize();
    let mut payload = [0u8; 12];
    payload[0] = domain.as_u8();
    payload[1..12].copy_from_slice(&digest.as_bytes()[..11]);
    let parity = rs_parity_encode(&payload);
    Anchor128 { payload, parity }
}

/// Strict zero-error verification of an `Anchor128` domain and RS(16,12) parity.
pub fn verify_anchor128(anchor: &Anchor128, expected_domain: AnchorDomain) -> Result<(), AnchorError> {
    if AnchorDomain::from_u8(anchor.payload[0]) != Some(expected_domain) {
        return Err(AnchorError::DomainMismatch);
    }
    let codeword = anchor.to_bytes();
    if !rs_verify_codeword(&codeword) {
        return Err(AnchorError::ParityCheckFailed);
    }
    Ok(())
}

/// Repairs up to 1 corrupted optical byte via GF(256) RS(16,12) before enforcing domain equality.
pub fn verify_and_repair_anchor128(
    anchor: &Anchor128,
    expected_domain: AnchorDomain,
) -> Result<(Anchor128, Option<usize>), AnchorError> {
    let (repaired_bytes, repaired_idx) = rs_correct_single_error(&anchor.to_bytes())?;
    let repaired = Anchor128::from_bytes(&repaired_bytes);
    if AnchorDomain::from_u8(repaired.payload[0]) != Some(expected_domain) {
        return Err(AnchorError::DomainMismatch);
    }
    Ok((repaired, repaired_idx))
}
