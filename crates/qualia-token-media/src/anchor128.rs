// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! QR-free `Anchor128` GF(256) Reed-Solomon parity codec with strict domain separation.

use core::mem::{align_of, offset_of, size_of};

const RS_GENERATOR: [u8; 4] = compute_rs_gen();
const RS_ROOTS: [u8; 4] = [1, 2, 4, 8];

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

pub const fn rs_verify_codeword(codeword: &[u8; 16]) -> bool {
    let mut r_idx = 0;
    while r_idx < 4 {
        let root = RS_ROOTS[r_idx];
        let mut acc = 0u8;
        let mut i = 0;
        while i < 16 {
            acc = gf_mul(acc, root) ^ codeword[i];
            i += 1;
        }
        if acc != 0 {
            return false;
        }
        r_idx += 1;
    }
    true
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
