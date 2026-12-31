//! 48-byte zero-heap `QecpKemRef` sidecar handle for the 42 MiB Prolog Sentinel.
//!
//! Mirrors `QecpProofRef`: keeps multi-kilobyte hybrid KEM public keys and
//! ciphertexts in a cold sidecar table while committing a single 48-byte
//! parity-protected `NQuin` handle in `SlgArena`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::cnsa2::{Cnsa2Ciphertext, Cnsa2PublicKey, CNSA2_CT_LEN};
use super::xwing::{XWingCiphertext, XWingPublicKey, XWingSharedSecret, XWING_CT_LEN};
use crate::network::errors::CryptoError;
use qualia_core_types::NQuin;

/// Suite byte for IETF X-Wing (`ML-KEM-768 + X25519`).
pub const QECP_KEM_SUITE_XWING: u8 = 0x76;
/// Suite byte for CNSA 2.0 (`ML-KEM-1024 + X25519`).
pub const QECP_KEM_SUITE_CNSA2: u8 = 0xA4;

/// Fixed 48-byte wire size for [`QecpKemRef`] (6 × `u64`, zero heap).
pub const QECP_KEM_REF_WIRE_LEN: usize = 48;

/// 48-byte zero-heap external KEM exchange reference (`#[repr(C)]`) for `SlgArena`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QecpKemRef {
    /// BLAKE3 transcript commitment low 64 bits.
    pub exchange_digest_lo: u64,
    /// BLAKE3 transcript commitment high 64 bits.
    pub exchange_digest_hi: u64,
    /// Sidecar slot ID (`[0..62]`) with `MSB=1` (`did:q42` topological pointer bit).
    pub sidecar_slot_ptr: u64,
    /// Recipient public-key fingerprint prefix (64 bits).
    pub recipient_fp_prefix: u64,
    /// Suite (`u8` in `[56..63]`) + ciphertext len (`u24` in `[32..55]`) + UNIX epoch (`u32` in `[0..31]`).
    pub suite_len_epoch: u64,
    /// Parity word (`XOR` fold over the first five words).
    pub parity: u64,
}

const _: () = assert!(core::mem::size_of::<QecpKemRef>() == QECP_KEM_REF_WIRE_LEN);

impl QecpKemRef {
    #[inline]
    fn compute_parity(a: u64, b: u64, c: u64, d: u64, e: u64) -> u64 {
        a ^ b ^ c ^ d ^ e
    }

    fn build(
        suite: u8,
        ct_len: usize,
        sidecar_slot: u64,
        pk_bytes: &[u8],
        ct_bytes: &[u8],
        ss_binding: Option<&[u8; 32]>,
        established_at_unix: u32,
    ) -> Self {
        let mut pk_h = blake3::Hasher::new_derive_key("qualia:qecp-kem:v1:pk-fp");
        pk_h.update(&[suite]);
        pk_h.update(pk_bytes);
        let pk_fp = *pk_h.finalize().as_bytes();

        let mut ex_h = blake3::Hasher::new_derive_key("qualia:qecp-kem:v1:exchange-ref");
        ex_h.update(&[suite]);
        ex_h.update(&pk_fp);
        ex_h.update(ct_bytes);
        if let Some(ss) = ss_binding {
            // Only a one-way BLAKE3 key-commitment tag is folded in; secret bytes never stored.
            let mut ss_h = blake3::Hasher::new_derive_key("qualia:qecp-kem:v1:ss-confirm");
            ss_h.update(ss);
            ex_h.update(ss_h.finalize().as_bytes());
        }
        let digest = *ex_h.finalize().as_bytes();

        let exchange_digest_lo = u64::from_le_bytes(digest[0..8].try_into().unwrap());
        let exchange_digest_hi = u64::from_le_bytes(digest[8..16].try_into().unwrap());
        let sidecar_slot_ptr = (sidecar_slot & 0x7FFF_FFFF_FFFF_FFFF) | (1u64 << 63);
        let recipient_fp_prefix = u64::from_le_bytes(pk_fp[0..8].try_into().unwrap());
        let suite_len_epoch = ((suite as u64) << 56)
            | (((ct_len as u64) & 0x00FF_FFFF) << 32)
            | (established_at_unix as u64);
        let parity = Self::compute_parity(
            exchange_digest_lo,
            exchange_digest_hi,
            sidecar_slot_ptr,
            recipient_fp_prefix,
            suite_len_epoch,
        );

        Self {
            exchange_digest_lo,
            exchange_digest_hi,
            sidecar_slot_ptr,
            recipient_fp_prefix,
            suite_len_epoch,
            parity,
        }
    }

    /// Creates a zero-heap 48-byte sidecar reference for an X-Wing exchange.
    pub fn from_xwing(
        sidecar_slot: u64,
        pk: &XWingPublicKey,
        ct: &XWingCiphertext,
        established_at_unix: u32,
    ) -> Self {
        Self::build(
            QECP_KEM_SUITE_XWING,
            XWING_CT_LEN,
            sidecar_slot,
            pk.as_bytes(),
            ct.as_bytes(),
            None,
            established_at_unix,
        )
    }

    /// Creates a zero-heap 48-byte sidecar reference for an X-Wing exchange with one-way
    /// shared-secret confirmation commitment (never stores secret bytes).
    pub fn from_xwing_exchange(
        sidecar_slot: u64,
        pk: &XWingPublicKey,
        ct: &XWingCiphertext,
        ss: &XWingSharedSecret,
        established_at_unix: u32,
    ) -> Self {
        Self::build(
            QECP_KEM_SUITE_XWING,
            XWING_CT_LEN,
            sidecar_slot,
            pk.as_bytes(),
            ct.as_bytes(),
            Some(ss.as_bytes()),
            established_at_unix,
        )
    }

    /// Creates a zero-heap 48-byte sidecar reference for a CNSA 2.0 hybrid KEM exchange.
    pub fn from_cnsa2(
        sidecar_slot: u64,
        pk: &Cnsa2PublicKey,
        ct: &Cnsa2Ciphertext,
        established_at_unix: u32,
    ) -> Self {
        Self::build(
            QECP_KEM_SUITE_CNSA2,
            CNSA2_CT_LEN,
            sidecar_slot,
            pk.as_bytes(),
            ct.as_bytes(),
            None,
            established_at_unix,
        )
    }

    /// Suite identifier byte (`0x76` for X-Wing, `0xA4` for CNSA 2.0).
    #[inline]
    pub const fn suite(&self) -> u8 {
        (self.suite_len_epoch >> 56) as u8
    }

    /// Pack into a single parity-valid 48-byte `NQuin` for `SlgArena` (zero heap).
    #[inline]
    pub fn to_nquin(&self, predicate_opcode_quin: u64) -> NQuin {
        let subject = self.recipient_fp_prefix & 0x7FFF_FFFF_FFFF_FFFF;
        let predicate = predicate_opcode_quin;
        let object = self.sidecar_slot_ptr;
        let context = self.exchange_digest_lo & 0x00FF_FFFF_FFFF_FFFF;
        let metadata = self.suite_len_epoch & 0x1FFF_FFFF_FFFF_FFFF;
        let parity = NQuin::calculate_parity(subject, predicate, object, context, metadata);
        NQuin {
            subject,
            predicate,
            object,
            context,
            metadata,
            parity,
        }
    }

    /// Serializes into a canonical 48-byte little-endian array (zero heap).
    pub fn to_wire_bytes(&self) -> [u8; QECP_KEM_REF_WIRE_LEN] {
        let mut out = [0u8; QECP_KEM_REF_WIRE_LEN];
        out[0..8].copy_from_slice(&self.exchange_digest_lo.to_le_bytes());
        out[8..16].copy_from_slice(&self.exchange_digest_hi.to_le_bytes());
        out[16..24].copy_from_slice(&self.sidecar_slot_ptr.to_le_bytes());
        out[24..32].copy_from_slice(&self.recipient_fp_prefix.to_le_bytes());
        out[32..40].copy_from_slice(&self.suite_len_epoch.to_le_bytes());
        out[40..48].copy_from_slice(&self.parity.to_le_bytes());
        out
    }

    /// Parses and validates a 48-byte wire [`QecpKemRef`].
    /// Fails closed on wrong length, unknown suite, missing MSB=1 pointer, zero digest, or parity error.
    pub fn from_wire_bytes(src: &[u8]) -> Result<Self, CryptoError> {
        if src.len() < QECP_KEM_REF_WIRE_LEN {
            return Err(CryptoError::Truncated);
        }
        if src.len() != QECP_KEM_REF_WIRE_LEN {
            return Err(CryptoError::Malformed);
        }
        let exchange_digest_lo = u64::from_le_bytes(src[0..8].try_into().unwrap());
        let exchange_digest_hi = u64::from_le_bytes(src[8..16].try_into().unwrap());
        let sidecar_slot_ptr = u64::from_le_bytes(src[16..24].try_into().unwrap());
        let recipient_fp_prefix = u64::from_le_bytes(src[24..32].try_into().unwrap());
        let suite_len_epoch = u64::from_le_bytes(src[32..40].try_into().unwrap());
        let parity = u64::from_le_bytes(src[40..48].try_into().unwrap());

        let suite = (suite_len_epoch >> 56) as u8;
        if suite != QECP_KEM_SUITE_XWING && suite != QECP_KEM_SUITE_CNSA2 {
            return Err(CryptoError::Unsupported);
        }
        if (sidecar_slot_ptr & (1u64 << 63)) == 0 {
            return Err(CryptoError::Malformed);
        }
        if exchange_digest_lo == 0 && exchange_digest_hi == 0 {
            return Err(CryptoError::Malformed);
        }
        let expected_parity = Self::compute_parity(
            exchange_digest_lo,
            exchange_digest_hi,
            sidecar_slot_ptr,
            recipient_fp_prefix,
            suite_len_epoch,
        );
        if parity != expected_parity {
            return Err(CryptoError::Malformed);
        }

        Ok(Self {
            exchange_digest_lo,
            exchange_digest_hi,
            sidecar_slot_ptr,
            recipient_fp_prefix,
            suite_len_epoch,
            parity,
        })
    }
}
