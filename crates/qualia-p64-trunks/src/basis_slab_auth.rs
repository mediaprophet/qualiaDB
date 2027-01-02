// Copyright (c) 2026-2027 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` zero-heap `ML-DSA-65` signer, pinned-key verifier, and exact `i128` `Q16.16`
//! basis/adapter orthogonality admission gate over 64-byte-aligned `.p64b` (`P64BasisSlab`) slabs.

use core::mem::{align_of, offset_of, size_of};

use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use qualia_p64_runtime::HostFamilyArch;
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, ML_DSA_65_SIG_LEN};

use crate::verify::{check_lora_orthogonality, P64TrunkError};

pub const P64_BASIS_SLAB_MAGIC: [u8; 4] = *b"P64B";
pub const P64_BASIS_SLAB_VERSION: u16 = 1;
pub const P64_BASIS_SLAB_HEADER_BYTES: usize = 128;
pub const P64_BASIS_LAYER_ENTRY_BYTES: usize = 64;
pub const P64_BASIS_SLAB_ALIGN_BYTES: usize = 64;
pub const P64_BASIS_SLAB_MAX_TOL_Q16: u8 = 16;
pub const P64_BASIS_SLAB_MLDSA_CTX: &[u8] = b"etalon-model/p64-basis-slab/v1";

pub const P64B_FLAG_LITTLE_ENDIAN: u16 = 1 << 0;
pub const P64B_FLAG_DUAL_FP32_Q16: u16 = 1 << 1;
pub const P64B_FLAG_INFLORA_DUAL_GPM: u16 = 1 << 2;
pub const P64B_KNOWN_FLAGS_MASK: u16 =
    P64B_FLAG_LITTLE_ENDIAN | P64B_FLAG_DUAL_FP32_Q16 | P64B_FLAG_INFLORA_DUAL_GPM;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BasisSlabAuthError {
    Trunk(P64TrunkError),
    TruncatedHeader,
    UnalignedSlabSize,
    InvalidMagic,
    UnsupportedVersion(u16),
    UnsupportedFlags(u16),
    NonZeroReserved,
    ZeroDigest,
    TrunkDigestMismatch,
    InvalidTolerance(u8),
    InvalidOffsets,
    PayloadChecksumMismatch,
    UntrustedSignerKey,
    SignatureVerificationFailed,
    InvalidLayerDimensions(usize),
    DuplicateOrUnsortedLayer(usize),
    UnalignedLayerBlob(usize),
    OverlappingOrOutOfBoundsBlob(usize),
    EntryChecksumMismatch(usize),
    LayerRoleNotFound { layer_index: u16, projection_role: u16 },
    BufferTooSmall { required: usize, actual: usize },
}

impl From<P64TrunkError> for BasisSlabAuthError {
    #[inline]
    fn from(e: P64TrunkError) -> Self {
        Self::Trunk(e)
    }
}

#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64BasisSlabHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub flags: u16,
    pub layer_count: u32,
    pub host_arch: u8,
    pub max_tol_q16: u8,
    pub reserved0: [u8; 2],
    pub layer_table_offset: u64,
    pub data_blob_offset: u64,
    pub signature_offset: u64,
    pub total_file_bytes: u64,
    pub epoch: u64,
    pub trunk_sha256: [u8; 32],
    pub signer_pk_digest: [u8; 32],
    pub payload_crc32c: u32,
    pub signature_len: u32,
}

#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64BasisLayerEntry {
    pub layer_index: u16,
    pub projection_role: u16,
    pub basis_rows: u16,
    pub entry_flags: u16,
    pub cols: u32,
    pub entry_crc32c: u32,
    pub fp32_offset: u64,
    pub fp32_byte_len: u64,
    pub q16_offset: u64,
    pub q16_byte_len: u64,
    pub fp32_crc32c: u32,
    pub q16_crc32c: u32,
    pub reserved: [u8; 8],
}

const _: () = {
    assert!(size_of::<P64BasisSlabHeader>() == 128 && align_of::<P64BasisSlabHeader>() == 64);
    assert!(offset_of!(P64BasisSlabHeader, version) == 4 && offset_of!(P64BasisSlabHeader, flags) == 6);
    assert!(offset_of!(P64BasisSlabHeader, layer_count) == 8 && offset_of!(P64BasisSlabHeader, signature_offset) == 32);
    assert!(offset_of!(P64BasisSlabHeader, trunk_sha256) == 56 && offset_of!(P64BasisSlabHeader, signer_pk_digest) == 88);
    assert!(offset_of!(P64BasisSlabHeader, payload_crc32c) == 120 && offset_of!(P64BasisSlabHeader, signature_len) == 124);
    assert!(size_of::<P64BasisLayerEntry>() == 64 && align_of::<P64BasisLayerEntry>() == 64);
    assert!(offset_of!(P64BasisLayerEntry, layer_index) == 0 && offset_of!(P64BasisLayerEntry, projection_role) == 2);
    assert!(offset_of!(P64BasisLayerEntry, basis_rows) == 4 && offset_of!(P64BasisLayerEntry, cols) == 8);
    assert!(offset_of!(P64BasisLayerEntry, entry_crc32c) == 12 && offset_of!(P64BasisLayerEntry, fp32_offset) == 16);
    assert!(offset_of!(P64BasisLayerEntry, q16_offset) == 32 && offset_of!(P64BasisLayerEntry, reserved) == 56);
};

const fn build_crc32c_table() -> [u32; 256] {
    let (mut t, mut i) = ([0u32; 256], 0usize);
    while i < 256 {
        let (mut c, mut b) = (i as u32, 0);
        while b < 8 {
            c = (c >> 1) ^ (0x82F6_3B78 & 0u32.wrapping_sub(c & 1));
            b += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const CRC_TAB: [u32; 256] = build_crc32c_table();

fn crc32c_two(a: &[u8], b: &[u8]) -> u32 {
    let mut s = u32::MAX;
    for sl in [a, b] {
        for &byte in sl {
            s = CRC_TAB[((s ^ (byte as u32)) & 255) as usize] ^ (s >> 8);
        }
    }
    !s
}

#[inline]
const fn align64(x: usize) -> Option<usize> {
    match x.checked_add(63) {
        Some(v) => Some(v & !63),
        None => None,
    }
}

#[inline]
fn le16(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }
#[inline]
fn le32(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
#[inline]
fn le64(b: &[u8], o: usize) -> u64 { u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) }
#[inline]
const fn ensure(ok: bool, err: BasisSlabAuthError) -> Result<(), BasisSlabAuthError> {
    if ok { Ok(()) } else { Err(err) }
}

impl P64BasisSlabHeader {
    pub fn read_le(b: &[u8]) -> Result<Self, BasisSlabAuthError> {
        ensure(b.len() >= 128, BasisSlabAuthError::TruncatedHeader)?;
        Ok(Self {
            magic: b[0..4].try_into().unwrap(),
            version: le16(b, 4),
            flags: le16(b, 6),
            layer_count: le32(b, 8),
            host_arch: b[12],
            max_tol_q16: b[13],
            reserved0: [b[14], b[15]],
            layer_table_offset: le64(b, 16),
            data_blob_offset: le64(b, 24),
            signature_offset: le64(b, 32),
            total_file_bytes: le64(b, 40),
            epoch: le64(b, 48),
            trunk_sha256: b[56..88].try_into().unwrap(),
            signer_pk_digest: b[88..120].try_into().unwrap(),
            payload_crc32c: le32(b, 120),
            signature_len: le32(b, 124),
        })
    }

    pub fn write_le(&self, out: &mut [u8]) {
        out[..128].fill(0);
        out[0..4].copy_from_slice(&self.magic);
        out[4..6].copy_from_slice(&self.version.to_le_bytes());
        out[6..8].copy_from_slice(&self.flags.to_le_bytes());
        out[8..12].copy_from_slice(&self.layer_count.to_le_bytes());
        out[12..16].copy_from_slice(&[self.host_arch, self.max_tol_q16, self.reserved0[0], self.reserved0[1]]);
        for (o, v) in [(16, self.layer_table_offset), (24, self.data_blob_offset), (32, self.signature_offset), (40, self.total_file_bytes), (48, self.epoch)] {
            out[o..o + 8].copy_from_slice(&v.to_le_bytes());
        }
        out[56..88].copy_from_slice(&self.trunk_sha256);
        out[88..120].copy_from_slice(&self.signer_pk_digest);
        out[120..124].copy_from_slice(&self.payload_crc32c.to_le_bytes());
        out[124..128].copy_from_slice(&self.signature_len.to_le_bytes());
    }
}

impl P64BasisLayerEntry {
    pub fn read_le(b: &[u8]) -> Result<Self, BasisSlabAuthError> {
        ensure(b.len() >= 64, BasisSlabAuthError::TruncatedHeader)?;
        Ok(Self {
            layer_index: le16(b, 0),
            projection_role: le16(b, 2),
            basis_rows: le16(b, 4),
            entry_flags: le16(b, 6),
            cols: le32(b, 8),
            entry_crc32c: le32(b, 12),
            fp32_offset: le64(b, 16),
            fp32_byte_len: le64(b, 24),
            q16_offset: le64(b, 32),
            q16_byte_len: le64(b, 40),
            fp32_crc32c: le32(b, 48),
            q16_crc32c: le32(b, 52),
            reserved: b[56..64].try_into().unwrap(),
        })
    }

    pub fn write_le(&self, out: &mut [u8]) {
        out[..64].fill(0);
        for (o, v) in [(0, self.layer_index), (2, self.projection_role), (4, self.basis_rows), (6, self.entry_flags)] {
            out[o..o + 2].copy_from_slice(&v.to_le_bytes());
        }
        for (o, v) in [(8, self.cols), (12, self.entry_crc32c), (48, self.fp32_crc32c), (52, self.q16_crc32c)] {
            out[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        for (o, v) in [(16, self.fp32_offset), (24, self.fp32_byte_len), (32, self.q16_offset), (40, self.q16_byte_len)] {
            out[o..o + 8].copy_from_slice(&v.to_le_bytes());
        }
        out[56..64].copy_from_slice(&self.reserved);
    }
}

#[derive(Copy, Clone, Debug)]
pub struct BasisLayerAuthInput<'a> {
    pub layer_index: u16,
    pub projection_role: u16,
    pub basis_rows: u16,
    pub cols: u32,
    pub fp32_rows: &'a [f32],
    pub q16_rows: &'a [i32],
}

pub fn compute_p64b_slab_byte_len(layers: &[BasisLayerAuthInput<'_>]) -> Result<usize, BasisSlabAuthError> {
    let mut cur = align64(128usize.checked_add(layers.len().checked_mul(64).ok_or(P64TrunkError::ArithmeticOverflow)?).ok_or(P64TrunkError::ArithmeticOverflow)?).ok_or(P64TrunkError::ArithmeticOverflow)?;
    for (idx, l) in layers.iter().enumerate() {
        if l.basis_rows == 0 || l.cols == 0 {
            return Err(BasisSlabAuthError::InvalidLayerDimensions(idx));
        }
        let mbytes = (l.basis_rows as usize).checked_mul(l.cols as usize).and_then(|e| e.checked_mul(4)).ok_or(P64TrunkError::ArithmeticOverflow)?;
        let q_off = align64(cur.checked_add(mbytes).ok_or(P64TrunkError::ArithmeticOverflow)?).ok_or(P64TrunkError::ArithmeticOverflow)?;
        cur = align64(q_off.checked_add(mbytes).ok_or(P64TrunkError::ArithmeticOverflow)?).ok_or(P64TrunkError::ArithmeticOverflow)?;
    }
    align64(cur.checked_add(ML_DSA_65_SIG_LEN).ok_or(P64TrunkError::ArithmeticOverflow)?).ok_or_else(|| P64TrunkError::ArithmeticOverflow.into())
}

#[allow(clippy::too_many_arguments)]
pub fn sign_and_write_p64b_slab_into(
    trunk_sha256: [u8; 32],
    host_arch: HostFamilyArch,
    max_tol_q16: u8,
    epoch: u64,
    layers: &[BasisLayerAuthInput<'_>],
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    out_buf: &mut [u8],
) -> Result<usize, BasisSlabAuthError> {
    ensure(trunk_sha256 != [0u8; 32], BasisSlabAuthError::ZeroDigest)?;
    ensure(max_tol_q16 > 0 && max_tol_q16 <= P64_BASIS_SLAB_MAX_TOL_Q16, BasisSlabAuthError::InvalidTolerance(max_tol_q16))?;
    let total_bytes = compute_p64b_slab_byte_len(layers)?;
    ensure(out_buf.len() >= total_bytes, BasisSlabAuthError::BufferTooSmall { required: total_bytes, actual: out_buf.len() })?;
    out_buf[..total_bytes].fill(0);

    let data_off = align64(128 + layers.len() * 64).unwrap();
    let mut cursor = data_off;
    for (idx, l) in layers.iter().enumerate() {
        ensure(idx == 0 || (l.layer_index, l.projection_role) > (layers[idx - 1].layer_index, layers[idx - 1].projection_role), BasisSlabAuthError::DuplicateOrUnsortedLayer(idx))?;
        let elems = (l.basis_rows as usize) * (l.cols as usize);
        ensure(l.fp32_rows.len() == elems && l.q16_rows.len() == elems && l.fp32_rows.iter().all(|v| v.is_finite()), BasisSlabAuthError::InvalidLayerDimensions(idx))?;
        check_lora_orthogonality(l.q16_rows, l.basis_rows as usize, l.cols as usize, max_tol_q16 as i32)?;

        let (fp32_off, mbytes) = (cursor, elems * 4);
        for (i, &v) in l.fp32_rows.iter().enumerate() {
            out_buf[fp32_off + i * 4..fp32_off + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        let q16_off = align64(fp32_off + mbytes).unwrap();
        for (i, &v) in l.q16_rows.iter().enumerate() {
            out_buf[q16_off + i * 4..q16_off + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        let (f_sl, q_sl) = (&out_buf[fp32_off..fp32_off + mbytes], &out_buf[q16_off..q16_off + mbytes]);
        P64BasisLayerEntry {
            layer_index: l.layer_index, projection_role: l.projection_role, basis_rows: l.basis_rows,
            entry_flags: 0, cols: l.cols, entry_crc32c: crc32c_two(f_sl, q_sl),
            fp32_offset: fp32_off as u64, fp32_byte_len: mbytes as u64,
            q16_offset: q16_off as u64, q16_byte_len: mbytes as u64,
            fp32_crc32c: crc32c_two(f_sl, &[]), q16_crc32c: crc32c_two(q_sl, &[]), reserved: [0u8; 8],
        }
        .write_le(&mut out_buf[128 + idx * 64..128 + (idx + 1) * 64]);
        cursor = align64(q16_off + mbytes).unwrap();
    }

    let sig_off = cursor;
    let pk_dig = *blake3::hash(&encode_mldsa65_vk(&issuer_sk.verifying_key())).as_bytes();
    let l_cnt = u32::try_from(layers.len()).map_err(|_| P64TrunkError::ArithmeticOverflow)?;
    let p_crc = crc32c_two(&out_buf[128..sig_off], &[]);
    let flags = P64B_FLAG_LITTLE_ENDIAN | P64B_FLAG_DUAL_FP32_Q16;
    P64BasisSlabHeader {
        magic: P64_BASIS_SLAB_MAGIC, version: P64_BASIS_SLAB_VERSION, flags, layer_count: l_cnt,
        host_arch: host_arch.as_u8(), max_tol_q16, reserved0: [0u8; 2], layer_table_offset: 128,
        data_blob_offset: data_off as u64, signature_offset: sig_off as u64, total_file_bytes: total_bytes as u64,
        epoch, trunk_sha256, signer_pk_digest: pk_dig, payload_crc32c: p_crc, signature_len: ML_DSA_65_SIG_LEN as u32,
    }
    .write_le(&mut out_buf[..128]);
    let sig = issuer_sk.sign_deterministic(&out_buf[..sig_off], P64_BASIS_SLAB_MLDSA_CTX).map_err(|_| BasisSlabAuthError::SignatureVerificationFailed)?;
    out_buf[sig_off..sig_off + ML_DSA_65_SIG_LEN].copy_from_slice(sig.encode().as_slice());
    Ok(total_bytes)
}

#[derive(Copy, Clone, Debug)]
pub struct MlDsa65BasisSlabVerifier<'a> {
    pub issuer_vk: &'a MlDsaVerifyingKey<MlDsa65>,
    pub pinned_issuer_pk_digests: &'a [[u8; 32]],
}

impl MlDsa65BasisSlabVerifier<'_> {
    pub fn verify_basis_signature(&self, signed_bytes: &[u8], signature_bytes: &[u8], signer_pk_digest: &[u8; 32]) -> Result<(), BasisSlabAuthError> {
        let actual = *blake3::hash(&encode_mldsa65_vk(self.issuer_vk)).as_bytes();
        let pinned = self.pinned_issuer_pk_digests.iter().any(|p| !ct_eq_32(p, &[0u8; 32]) && ct_eq_32(&actual, p));
        ensure(pinned && ct_eq_32(&actual, signer_pk_digest), BasisSlabAuthError::UntrustedSignerKey)?;
        let enc = EncodedSignature::<MlDsa65>::try_from(signature_bytes).map_err(|_| BasisSlabAuthError::SignatureVerificationFailed)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(BasisSlabAuthError::SignatureVerificationFailed)?;
        ensure(self.issuer_vk.verify_with_context(signed_bytes, P64_BASIS_SLAB_MLDSA_CTX, &sig), BasisSlabAuthError::SignatureVerificationFailed)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct VerifiedBasisSlab<'a> {
    bytes: &'a [u8],
    header: P64BasisSlabHeader,
}

fn check_wire_q16_orthonormality(q16: &[u8], rows: usize, cols: usize, tol_q16: i32) -> Result<(), P64TrunkError> {
    let (tol_q32, one_q32) = ((tol_q16 as u128) << 16, 1i128 << 32);
    for i in 0..rows {
        for j in i..rows {
            let mut dot = 0i128;
            for c in 0..cols {
                let a = le32(q16, (i * cols + c) * 4) as i32 as i128;
                let b = le32(q16, (j * cols + c) * 4) as i32 as i128;
                dot = dot.checked_add(a.checked_mul(b).ok_or(P64TrunkError::ArithmeticOverflow)?).ok_or(P64TrunkError::ArithmeticOverflow)?;
            }
            if dot.abs_diff(if i == j { one_q32 } else { 0 }) > tol_q32 {
                return Err(P64TrunkError::BasisNotOrthonormal { row_a: i, row_b: j });
            }
        }
    }
    Ok(())
}

impl<'a> VerifiedBasisSlab<'a> {
    pub fn verify_and_admit(
        bytes: &'a [u8],
        expected_trunk_sha256: &[u8; 32],
        verifier: &MlDsa65BasisSlabVerifier<'_>,
    ) -> Result<Self, BasisSlabAuthError> {
        ensure(bytes.len() >= 128, BasisSlabAuthError::TruncatedHeader)?;
        ensure(bytes.len().is_multiple_of(64), BasisSlabAuthError::UnalignedSlabSize)?;
        let h = P64BasisSlabHeader::read_le(bytes)?;
        ensure(h.magic == P64_BASIS_SLAB_MAGIC, BasisSlabAuthError::InvalidMagic)?;
        ensure(h.version == P64_BASIS_SLAB_VERSION, BasisSlabAuthError::UnsupportedVersion(h.version))?;
        let req = P64B_FLAG_LITTLE_ENDIAN | P64B_FLAG_DUAL_FP32_Q16;
        ensure((h.flags & req) == req && (h.flags & !P64B_KNOWN_FLAGS_MASK) == 0, BasisSlabAuthError::UnsupportedFlags(h.flags))?;
        ensure(h.reserved0 == [0u8; 2], BasisSlabAuthError::NonZeroReserved)?;
        ensure(h.trunk_sha256 != [0u8; 32] && h.signer_pk_digest != [0u8; 32], BasisSlabAuthError::ZeroDigest)?;
        ensure(ct_eq_32(&h.trunk_sha256, expected_trunk_sha256), BasisSlabAuthError::TrunkDigestMismatch)?;
        ensure(h.max_tol_q16 > 0 && h.max_tol_q16 <= P64_BASIS_SLAB_MAX_TOL_Q16, BasisSlabAuthError::InvalidTolerance(h.max_tol_q16))?;

        let data_off = usize::try_from(h.data_blob_offset).map_err(|_| BasisSlabAuthError::InvalidOffsets)?;
        let sig_off = usize::try_from(h.signature_offset).map_err(|_| BasisSlabAuthError::InvalidOffsets)?;
        let count = h.layer_count as usize;
        let table_end = count.checked_mul(64).and_then(|n| 128usize.checked_add(n)).ok_or(P64TrunkError::ArithmeticOverflow)?;
        let sig_end = sig_off.checked_add(h.signature_len as usize).ok_or(P64TrunkError::ArithmeticOverflow)?;
        let valid_offs = h.total_file_bytes == (bytes.len() as u64) && h.layer_table_offset == 128
            && data_off.is_multiple_of(64) && sig_off.is_multiple_of(64) && table_end <= data_off
            && data_off <= sig_off && sig_end <= bytes.len() && bytes.len() - sig_end < 64;
        ensure(valid_offs, BasisSlabAuthError::InvalidOffsets)?;
        ensure(bytes[table_end..data_off].iter().all(|&b| b == 0) && bytes[sig_end..].iter().all(|&b| b == 0), BasisSlabAuthError::NonZeroReserved)?;
        ensure(crc32c_two(&bytes[128..sig_off], &[]) == h.payload_crc32c, BasisSlabAuthError::PayloadChecksumMismatch)?;
        verifier.verify_basis_signature(&bytes[..sig_off], &bytes[sig_off..sig_end], &h.signer_pk_digest)?;

        let (mut cursor, mut prev_key) = (data_off, None::<(u16, u16)>);
        for idx in 0..count {
            let e = P64BasisLayerEntry::read_le(&bytes[128 + idx * 64..128 + (idx + 1) * 64])?;
            ensure(e.entry_flags == 0 && e.reserved == [0u8; 8], BasisSlabAuthError::NonZeroReserved)?;
            ensure(e.basis_rows > 0 && e.cols > 0, BasisSlabAuthError::InvalidLayerDimensions(idx))?;
            let key = (e.layer_index, e.projection_role);
            ensure(!prev_key.is_some_and(|p| key <= p), BasisSlabAuthError::DuplicateOrUnsortedLayer(idx))?;
            prev_key = Some(key);
            let exp = (e.basis_rows as u64).checked_mul(e.cols as u64).and_then(|n| n.checked_mul(4)).ok_or(P64TrunkError::ArithmeticOverflow)?;
            ensure(e.fp32_byte_len == exp && e.q16_byte_len == exp, BasisSlabAuthError::InvalidLayerDimensions(idx))?;
            let f_off = usize::try_from(e.fp32_offset).map_err(|_| BasisSlabAuthError::OverlappingOrOutOfBoundsBlob(idx))?;
            let q_off = usize::try_from(e.q16_offset).map_err(|_| BasisSlabAuthError::OverlappingOrOutOfBoundsBlob(idx))?;
            let blen = usize::try_from(exp).map_err(|_| BasisSlabAuthError::OverlappingOrOutOfBoundsBlob(idx))?;
            ensure(f_off.is_multiple_of(64) && q_off.is_multiple_of(64), BasisSlabAuthError::UnalignedLayerBlob(idx))?;
            let f_end = f_off.checked_add(blen).ok_or(P64TrunkError::ArithmeticOverflow)?;
            let q_end = q_off.checked_add(blen).ok_or(P64TrunkError::ArithmeticOverflow)?;
            ensure(f_off >= cursor && f_end <= q_off && q_end <= sig_off, BasisSlabAuthError::OverlappingOrOutOfBoundsBlob(idx))?;
            let (f_sl, q_sl) = (&bytes[f_off..f_end], &bytes[q_off..q_end]);
            let crc_ok = crc32c_two(f_sl, &[]) == e.fp32_crc32c && crc32c_two(q_sl, &[]) == e.q16_crc32c && crc32c_two(f_sl, q_sl) == e.entry_crc32c;
            ensure(crc_ok, BasisSlabAuthError::EntryChecksumMismatch(idx))?;
            check_wire_q16_orthonormality(q_sl, e.basis_rows as usize, e.cols as usize, h.max_tol_q16 as i32)?;
            cursor = q_end;
        }
        Ok(Self { bytes, header: h })
    }

    pub const fn header(&self) -> &P64BasisSlabHeader { &self.header }

    pub fn check_adapter_orthogonal_to_layer(
        &self,
        layer_index: u16,
        projection_role: u16,
        adapter_rows_q16: &[i32],
        adapter_rows: usize,
        tol_q16: i32,
    ) -> Result<(), BasisSlabAuthError> {
        ensure(adapter_rows > 0, P64TrunkError::InvalidDimensions.into())?;
        ensure(tol_q16 >= 0, P64TrunkError::ToleranceNegative.into())?;
        let (mut lo, mut hi, mut found) = (0usize, self.header.layer_count as usize, None);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let e = P64BasisLayerEntry::read_le(&self.bytes[128 + mid * 64..128 + (mid + 1) * 64])?;
            match (e.layer_index, e.projection_role).cmp(&(layer_index, projection_role)) {
                core::cmp::Ordering::Equal => { found = Some(e); break; }
                core::cmp::Ordering::Less => lo = mid + 1,
                core::cmp::Ordering::Greater => hi = mid,
            }
        }
        let entry = found.ok_or(BasisSlabAuthError::LayerRoleNotFound { layer_index, projection_role })?;
        let (b_rows, cols) = (entry.basis_rows as usize, entry.cols as usize);
        ensure(adapter_rows.checked_mul(cols) == Some(adapter_rows_q16.len()), P64TrunkError::InvalidDimensions.into())?;
        let q16_sl = &self.bytes[entry.q16_offset as usize..(entry.q16_offset + entry.q16_byte_len) as usize];
        let tol_q32 = (tol_q16 as u128) << 16;
        for a_idx in 0..adapter_rows {
            let ra = &adapter_rows_q16[a_idx * cols..(a_idx + 1) * cols];
            for b_idx in 0..b_rows {
                let mut dot = 0i128;
                for (c, &av) in ra.iter().enumerate() {
                    let bv = le32(q16_sl, (b_idx * cols + c) * 4) as i32 as i128;
                    dot = dot.checked_add((av as i128).checked_mul(bv).ok_or(P64TrunkError::ArithmeticOverflow)?).ok_or(P64TrunkError::ArithmeticOverflow)?;
                }
                ensure(dot.abs_diff(0) <= tol_q32, P64TrunkError::AdapterNotOrthogonal { adapter_row: a_idx, basis_row: b_idx }.into())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    #[test]
    fn mldsa65_p64b_sign_verify_and_i128_q16_adapter_orthogonality_admission() {
        let seed = VaultMasterSeed::from_bytes([0x42u8; 32]);
        let (iss_sk, iss_vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 9, b"p64b-auth");
        let iss_pin = *blake3::hash(&encode_mldsa65_vk(&iss_vk)).as_bytes();
        let (_, rogue_vk) = seed.derive_mldsa65_keypair(VaultBranch::MutualCredit, 9, b"rogue-p64b");

        let one = 1i32 << 16;
        let fp32_b = [1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let q16_b = [one, 0, 0, 0, 0, one, 0, 0];
        let layers = [BasisLayerAuthInput { layer_index: 0, projection_role: 2, basis_rows: 2, cols: 4, fp32_rows: &fp32_b, q16_rows: &q16_b }];
        let trunk_sha = [0x99u8; 32];
        let mut buf = [0u8; 4096];
        let n = sign_and_write_p64b_slab_into(trunk_sha, HostFamilyArch::Qwen4HybridGdnMoe, 8, 1_767_300_000, &layers, &iss_sk, &mut buf).unwrap();
        assert_eq!(n % 64, 0);

        let pins = [iss_pin];
        let verifier = MlDsa65BasisSlabVerifier { issuer_vk: &iss_vk, pinned_issuer_pk_digests: &pins };
        let verified = VerifiedBasisSlab::verify_and_admit(&buf[..n], &trunk_sha, &verifier).unwrap();
        verified.check_adapter_orthogonal_to_layer(0, 2, &[0, 0, one, 0, 0, 0, 0, one], 2, 8).unwrap();
        assert_eq!(
            verified.check_adapter_orthogonal_to_layer(0, 2, &[one / 4, 0, one, 0], 1, 8).unwrap_err(),
            BasisSlabAuthError::Trunk(P64TrunkError::AdapterNotOrthogonal { adapter_row: 0, basis_row: 0 })
        );

        let rogue = MlDsa65BasisSlabVerifier { issuer_vk: &rogue_vk, pinned_issuer_pk_digests: &pins };
        assert_eq!(VerifiedBasisSlab::verify_and_admit(&buf[..n], &trunk_sha, &rogue).unwrap_err(), BasisSlabAuthError::UntrustedSignerKey);
        buf[(verified.header().signature_offset as usize) + 17] ^= 0x40;
        assert_eq!(VerifiedBasisSlab::verify_and_admit(&buf[..n], &trunk_sha, &verifier).unwrap_err(), BasisSlabAuthError::SignatureVerificationFailed);
    }
}
