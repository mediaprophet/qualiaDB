// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Sans-IO QUIC pulse framing, 4 KiB oblivious batching with replay guard, and partition reconciliation.

use crate::{is_valid_hmc_range_slice, CbUsriCellTag, QDNF_HMC_SLICE_ALIGN};
use qualia_vault::ct_eq_32;
use zeroize::Zeroize;

/// Wire magic for individual pulse stream frames (`QPL1`).
pub const QUIC_PULSE_MAGIC: [u8; 4] = *b"QPL1";
/// Wire magic for exact 4 KiB oblivious prefix batches (`QPLB`).
pub const OBLIVIOUS_BATCH_MAGIC: [u8; 4] = *b"QPLB";
/// Exact oblivious wire batch size aligning to `.hmc` 4 KiB pages.
pub const OBLIVIOUS_BATCH_BYTES: usize = QDNF_HMC_SLICE_ALIGN;
/// Header size for a 4 KiB oblivious batch: magic(4) + batch_nonce(8) + tag(32).
pub const OBLIVIOUS_BATCH_HEADER_LEN: usize = 44;
/// Maximum payload bytes inside a single `BlindedRfq` frame.
pub const MAX_BLINDED_RFQ_PAYLOAD: usize = 1_024;
/// Maximum queued frames tracked per oblivious batch decode call.
pub const MAX_FRAMES_PER_BATCH: usize = 32;
/// Bitmask of allowed `HmcRangeSliceFrame.flags` bits (bit 0: prefetch, bit 1: final slice).
pub const HMC_SLICE_ALLOWED_FLAGS_MASK: u32 = 0x0003;

/// Logical QUIC pulse stream classes carried over QDNF connections.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum QuicPulseStreamClass {
    AvaPoll = 0x01,
    AvaReply = 0x02,
    BlindedRfq = 0x03,
    HmcRangeSlice = 0x04,
}

impl QuicPulseStreamClass {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::AvaPoll), 0x02 => Some(Self::AvaReply),
            0x03 => Some(Self::BlindedRfq), 0x04 => Some(Self::HmcRangeSlice),
            _ => None,
        }
    }
}

/// Errors produced by pulse framing, 4 KiB batching, QUIC config, or partition reconciliation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PulseError {
    BufferTooSmall, InvalidMagic, UnknownFrameKind(u8), NonZeroPadding, PayloadTooLarge,
    TruncatedFrame, UnalignedRangeSlice, RangeOverflow, InvalidBatchLength, BatchIntegrityFailed,
    ReplayedBatchNonce, InvalidFlags, TooManyFrames, InvalidStreamSequence, InvalidConfig,
    LeaseExpired, LeaseAlreadyReconciledOrInactive, LeaseQuotaExceeded, LeaseMismatch,
    OverlappingLeaseAllocation, ZeroSpendAmount, InvalidRlnShare, InvalidSpendSignature,
    ConflictingIslandDoubleSpend { recovered_slash_key: Option<u32> },
    DuplicateSpendRecord, LedgerFull,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AvaPollFrame {
    pub vertex_id: [u8; 32], pub round: u32, pub sample_k: u8, pub flags: u8, pub cell_tag: CbUsriCellTag,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AvaReplyFrame {
    pub vertex_id: [u8; 32], pub round: u32, pub color: u8, pub confidence_hits: u8, pub responder_id: [u8; 32],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BlindedRfqFrame {
    pub rfq_id: [u8; 32], pub blind_commitment: [u8; 32], pub kem_ct_digest: [u8; 32],
    pub expiry_epoch: u64, pub payload_len: u16, pub payload: [u8; MAX_BLINDED_RFQ_PAYLOAD],
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HmcRangeSliceFrame {
    pub container_digest: [u8; 32], pub offset: u64, pub slice_len: u32,
    pub container_total_len: u64, pub flags: u32,
}

/// Typed sans-IO QUIC pulse frame covering consensus polls, replies, blinded RFQs, and `.hmc` slices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PulseFrame {
    AvaPoll(AvaPollFrame), AvaReply(AvaReplyFrame),
    BlindedRfq(BlindedRfqFrame), HmcRangeSlice(HmcRangeSliceFrame),
}

#[inline]
fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}
#[inline]
fn read_u64(b: &[u8], off: usize) -> u64 {
    u64::from_le_bytes([
        b[off], b[off + 1], b[off + 2], b[off + 3],
        b[off + 4], b[off + 5], b[off + 6], b[off + 7],
    ])
}

/// Encodes a single `PulseFrame` into canonical little-endian wire bytes (`QPL1` header).
pub fn encode_pulse_frame(frame: &PulseFrame, out: &mut [u8]) -> Result<usize, PulseError> {
    let needed = match frame {
        PulseFrame::AvaPoll(_) => 8 + 56,
        PulseFrame::AvaReply(_) => 8 + 72,
        PulseFrame::BlindedRfq(r) => {
            if (r.payload_len as usize) > MAX_BLINDED_RFQ_PAYLOAD { return Err(PulseError::PayloadTooLarge); }
            8 + 112 + (r.payload_len as usize)
        }
        PulseFrame::HmcRangeSlice(s) => {
            if (s.flags & !HMC_SLICE_ALLOWED_FLAGS_MASK) != 0 { return Err(PulseError::InvalidFlags); }
            if (s.slice_len as usize) > OBLIVIOUS_BATCH_BYTES { return Err(PulseError::PayloadTooLarge); }
            if !is_valid_hmc_range_slice(s.offset, s.slice_len as u64, s.container_total_len) {
                return Err(PulseError::UnalignedRangeSlice);
            }
            8 + 56
        }
    };
    if out.len() < needed { return Err(PulseError::BufferTooSmall); }
    out[0..4].copy_from_slice(&QUIC_PULSE_MAGIC);
    out[5] = 0;
    out[6..8].copy_from_slice(&((needed - 8) as u16).to_le_bytes());
    match frame {
        PulseFrame::AvaPoll(p) => {
            out[4] = QuicPulseStreamClass::AvaPoll.as_u8();
            out[8..40].copy_from_slice(&p.vertex_id);
            out[40..44].copy_from_slice(&p.round.to_le_bytes());
            out[44] = p.sample_k; out[45] = p.flags;
            out[46..48].copy_from_slice(&0u16.to_le_bytes());
            out[48..64].copy_from_slice(&p.cell_tag.cell_bytes);
        }
        PulseFrame::AvaReply(r) => {
            out[4] = QuicPulseStreamClass::AvaReply.as_u8();
            out[8..40].copy_from_slice(&r.vertex_id);
            out[40..44].copy_from_slice(&r.round.to_le_bytes());
            out[44] = r.color; out[45] = r.confidence_hits;
            out[46..48].copy_from_slice(&0u16.to_le_bytes());
            out[48..80].copy_from_slice(&r.responder_id);
        }
        PulseFrame::BlindedRfq(q) => {
            out[4] = QuicPulseStreamClass::BlindedRfq.as_u8();
            out[8..40].copy_from_slice(&q.rfq_id);
            out[40..72].copy_from_slice(&q.blind_commitment);
            out[72..104].copy_from_slice(&q.kem_ct_digest);
            out[104..112].copy_from_slice(&q.expiry_epoch.to_le_bytes());
            out[112..114].copy_from_slice(&q.payload_len.to_le_bytes());
            out[114..120].fill(0);
            out[120..120 + q.payload_len as usize].copy_from_slice(&q.payload[..q.payload_len as usize]);
        }
        PulseFrame::HmcRangeSlice(s) => {
            out[4] = QuicPulseStreamClass::HmcRangeSlice.as_u8();
            out[8..40].copy_from_slice(&s.container_digest);
            out[40..48].copy_from_slice(&s.offset.to_le_bytes());
            out[48..52].copy_from_slice(&s.slice_len.to_le_bytes());
            out[52..60].copy_from_slice(&s.container_total_len.to_le_bytes());
            out[60..64].copy_from_slice(&s.flags.to_le_bytes());
        }
    }
    Ok(needed)
}

/// Decodes a single canonical `QPL1` pulse frame and validates padding, flags, and alignment rules.
pub fn decode_pulse_frame(bytes: &[u8]) -> Result<(PulseFrame, usize), PulseError> {
    if bytes.len() < 8 { return Err(PulseError::TruncatedFrame); }
    if bytes[0..4] != QUIC_PULSE_MAGIC { return Err(PulseError::InvalidMagic); }
    if bytes[5] != 0 { return Err(PulseError::NonZeroPadding); }
    let kind = QuicPulseStreamClass::from_u8(bytes[4]).ok_or(PulseError::UnknownFrameKind(bytes[4]))?;
    let body_len = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    let total = 8usize.checked_add(body_len).ok_or(PulseError::TruncatedFrame)?;
    if bytes.len() < total { return Err(PulseError::TruncatedFrame); }
    let b = &bytes[8..total];
    let frame = match kind {
        QuicPulseStreamClass::AvaPoll => {
            if body_len != 56 { return Err(PulseError::TruncatedFrame); }
            if b[38..40] != [0, 0] { return Err(PulseError::NonZeroPadding); }
            let mut vertex_id = [0u8; 32]; vertex_id.copy_from_slice(&b[0..32]);
            let mut cell_bytes = [0u8; 16]; cell_bytes.copy_from_slice(&b[40..56]);
            PulseFrame::AvaPoll(AvaPollFrame {
                vertex_id, round: read_u32(b, 32), sample_k: b[36], flags: b[37],
                cell_tag: CbUsriCellTag::from_bytes(cell_bytes),
            })
        }
        QuicPulseStreamClass::AvaReply => {
            if body_len != 72 { return Err(PulseError::TruncatedFrame); }
            if b[38..40] != [0, 0] { return Err(PulseError::NonZeroPadding); }
            let mut vertex_id = [0u8; 32]; vertex_id.copy_from_slice(&b[0..32]);
            let mut responder_id = [0u8; 32]; responder_id.copy_from_slice(&b[40..72]);
            PulseFrame::AvaReply(AvaReplyFrame {
                vertex_id, round: read_u32(b, 32), color: b[36], confidence_hits: b[37], responder_id,
            })
        }
        QuicPulseStreamClass::BlindedRfq => {
            if body_len < 112 { return Err(PulseError::TruncatedFrame); }
            let payload_len = u16::from_le_bytes([b[104], b[105]]) as usize;
            if payload_len > MAX_BLINDED_RFQ_PAYLOAD || body_len != 112 + payload_len {
                return Err(PulseError::InvalidBatchLength);
            }
            if b[106..112] != [0u8; 6] { return Err(PulseError::NonZeroPadding); }
            let (mut rfq_id, mut blind_commitment, mut kem_ct_digest) = ([0u8; 32], [0u8; 32], [0u8; 32]);
            rfq_id.copy_from_slice(&b[0..32]); blind_commitment.copy_from_slice(&b[32..64]);
            kem_ct_digest.copy_from_slice(&b[64..96]);
            let mut payload = [0u8; MAX_BLINDED_RFQ_PAYLOAD];
            payload[..payload_len].copy_from_slice(&b[112..112 + payload_len]);
            PulseFrame::BlindedRfq(BlindedRfqFrame {
                rfq_id, blind_commitment, kem_ct_digest, expiry_epoch: read_u64(b, 96),
                payload_len: payload_len as u16, payload,
            })
        }
        QuicPulseStreamClass::HmcRangeSlice => {
            if body_len != 56 { return Err(PulseError::TruncatedFrame); }
            let mut container_digest = [0u8; 32]; container_digest.copy_from_slice(&b[0..32]);
            let (offset, slice_len) = (read_u64(b, 32), read_u32(b, 40));
            let (container_total_len, flags) = (read_u64(b, 44), read_u32(b, 52));
            if (flags & !HMC_SLICE_ALLOWED_FLAGS_MASK) != 0 { return Err(PulseError::InvalidFlags); }
            if (slice_len as usize) > OBLIVIOUS_BATCH_BYTES { return Err(PulseError::PayloadTooLarge); }
            if !is_valid_hmc_range_slice(offset, slice_len as u64, container_total_len) {
                return Err(PulseError::UnalignedRangeSlice);
            }
            PulseFrame::HmcRangeSlice(HmcRangeSliceFrame {
                container_digest, offset, slice_len, container_total_len, flags,
            })
        }
    };
    Ok((frame, total))
}

fn xor_oblivious_keystream(channel_key: &[u8; 32], magic_and_nonce_12: &[u8], buf: &mut [u8]) {
    let mut h = blake3::Hasher::new_keyed(channel_key);
    h.update(b"qualia-qdnf/oblivious-stream/v2\0");
    h.update(magic_and_nonce_12);
    let mut reader = h.finalize_xof();
    let mut ks = [0u8; 64];
    for chunk in buf.chunks_mut(64) {
        let n = chunk.len();
        reader.fill(&mut ks[..n]);
        for (b, k) in chunk.iter_mut().zip(ks[..n].iter()) { *b ^= *k; }
    }
    ks.zeroize();
}

fn batch_tag(channel_key: &[u8; 32], magic_and_nonce_12: &[u8], ciphertext_body: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new_keyed(channel_key);
    h.update(b"qualia-qdnf/oblivious-batch-4k/v2\0");
    h.update(magic_and_nonce_12);
    h.update(ciphertext_body);
    *h.finalize().as_bytes()
}

/// Extracts the header `batch_nonce` from a `QPLB` 4 KiB oblivious wire block.
pub fn oblivious_batch_nonce(batch: &[u8; OBLIVIOUS_BATCH_BYTES]) -> Option<u64> {
    if batch[0..4] != OBLIVIOUS_BATCH_MAGIC { return None; }
    Some(read_u64(batch, 4))
}

/// Zero-heap 64-nonce sliding-window replay guard for `QPLB` 4 KiB oblivious batches.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ObliviousBatchReplayGuard {
    max_nonce: u64,
    seen_bitmap: u64,
    initialized: u8,
}

impl ObliviousBatchReplayGuard {
    pub const fn new() -> Self { Self { max_nonce: 0, seen_bitmap: 0, initialized: 0 } }
    #[inline]
    pub const fn max_nonce(&self) -> Option<u64> {
        if self.initialized != 0 { Some(self.max_nonce) } else { None }
    }
    /// Returns `true` when `nonce` is unseen and within the active 64-nonce window.
    pub const fn is_fresh(&self, nonce: u64) -> bool {
        if self.initialized == 0 || nonce > self.max_nonce { return true; }
        let diff = self.max_nonce - nonce;
        diff < 64 && ((self.seen_bitmap >> diff) & 1) == 0
    }
    /// Records an authenticated `nonce`, rejecting replays or nonces older than 64 entries.
    pub fn check_and_record(&mut self, nonce: u64) -> Result<(), PulseError> {
        if self.initialized == 0 {
            self.max_nonce = nonce; self.seen_bitmap = 1; self.initialized = 1;
            return Ok(());
        }
        if nonce > self.max_nonce {
            let shift = nonce - self.max_nonce;
            self.seen_bitmap = if shift >= 64 { 1 } else { (self.seen_bitmap << shift) | 1 };
            self.max_nonce = nonce;
            return Ok(());
        }
        let diff = self.max_nonce - nonce;
        if diff >= 64 || ((self.seen_bitmap >> diff) & 1) != 0 {
            return Err(PulseError::ReplayedBatchNonce);
        }
        self.seen_bitmap |= 1u64 << diff;
        Ok(())
    }
}

/// Encrypts frames and trailing zero padding into an exact 4,096-byte oblivious wire block.
pub fn encode_oblivious_4k_batch(
    frames: &[PulseFrame], channel_key: &[u8; 32], batch_nonce: u64,
    out: &mut [u8; OBLIVIOUS_BATCH_BYTES],
) -> Result<(), PulseError> {
    if frames.len() > MAX_FRAMES_PER_BATCH { return Err(PulseError::TooManyFrames); }
    out.fill(0);
    out[0..4].copy_from_slice(&OBLIVIOUS_BATCH_MAGIC);
    out[4..12].copy_from_slice(&batch_nonce.to_le_bytes());
    let mut cursor = OBLIVIOUS_BATCH_HEADER_LEN + 4;
    for f in frames {
        match encode_pulse_frame(f, &mut out[cursor..]) {
            Ok(written) => match cursor.checked_add(written) {
                Some(next) => cursor = next,
                None => { out.fill(0); return Err(PulseError::BufferTooSmall); }
            },
            Err(e) => { out.fill(0); return Err(e); }
        }
    }
    let used = (cursor - (OBLIVIOUS_BATCH_HEADER_LEN + 4)) as u16;
    out[OBLIVIOUS_BATCH_HEADER_LEN..OBLIVIOUS_BATCH_HEADER_LEN + 2].copy_from_slice(&(frames.len() as u16).to_le_bytes());
    out[OBLIVIOUS_BATCH_HEADER_LEN + 2..OBLIVIOUS_BATCH_HEADER_LEN + 4].copy_from_slice(&used.to_le_bytes());
    let (header, body) = out.split_at_mut(OBLIVIOUS_BATCH_HEADER_LEN);
    xor_oblivious_keystream(channel_key, &header[0..12], body);
    let tag = batch_tag(channel_key, &header[0..12], body);
    header[12..44].copy_from_slice(&tag);
    Ok(())
}

fn verify_batch_mac(
    batch: &[u8; OBLIVIOUS_BATCH_BYTES], channel_key: &[u8; 32],
) -> Result<u64, PulseError> {
    if batch[0..4] != OBLIVIOUS_BATCH_MAGIC { return Err(PulseError::InvalidMagic); }
    let mut expected_tag = [0u8; 32];
    expected_tag.copy_from_slice(&batch[12..44]);
    let actual_tag = batch_tag(channel_key, &batch[0..12], &batch[OBLIVIOUS_BATCH_HEADER_LEN..]);
    if !ct_eq_32(&expected_tag, &actual_tag) { return Err(PulseError::BatchIntegrityFailed); }
    Ok(read_u64(batch, 4))
}

fn decrypt_and_decode_batch_body(
    batch: &[u8; OBLIVIOUS_BATCH_BYTES], channel_key: &[u8; 32], out: &mut [PulseFrame],
) -> Result<usize, PulseError> {
    let mut plain = [0u8; OBLIVIOUS_BATCH_BYTES - OBLIVIOUS_BATCH_HEADER_LEN];
    plain.copy_from_slice(&batch[OBLIVIOUS_BATCH_HEADER_LEN..]);
    xor_oblivious_keystream(channel_key, &batch[0..12], &mut plain);
    let res = (|| {
        let count = u16::from_le_bytes([plain[0], plain[1]]) as usize;
        let used = u16::from_le_bytes([plain[2], plain[3]]) as usize;
        if count > MAX_FRAMES_PER_BATCH || used > plain.len() - 4 { return Err(PulseError::InvalidBatchLength); }
        if out.len() < count { return Err(PulseError::BufferTooSmall); }
        if plain[4 + used..].iter().any(|&b| b != 0) { return Err(PulseError::NonZeroPadding); }
        let (mut pos, end) = (4usize, 4 + used);
        for slot in &mut out[..count] {
            let (frame, consumed) = decode_pulse_frame(&plain[pos..end])?;
            *slot = frame;
            pos += consumed;
        }
        if pos != end { return Err(PulseError::InvalidBatchLength); }
        Ok(count)
    })();
    plain.zeroize();
    res
}

/// Low-level stateless MAC verification and decryption for a 4 KiB oblivious batch.
///
/// Network receivers MUST prefer [`decode_oblivious_4k_batch_checked`] with an
/// [`ObliviousBatchReplayGuard`] to reject replayed or reused `batch_nonce` values fail-closed.
pub fn decode_oblivious_4k_batch(
    batch: &[u8; OBLIVIOUS_BATCH_BYTES], channel_key: &[u8; 32], out: &mut [PulseFrame],
) -> Result<usize, PulseError> {
    let _nonce = verify_batch_mac(batch, channel_key)?;
    decrypt_and_decode_batch_body(batch, channel_key, out)
}

/// Verifies the batch MAC, rejects replayed or stale `batch_nonce` values fail-closed without
/// poisoning `guard` on invalid packets, decrypts, and decodes all packed frames.
pub fn decode_oblivious_4k_batch_checked(
    batch: &[u8; OBLIVIOUS_BATCH_BYTES], channel_key: &[u8; 32],
    guard: &mut ObliviousBatchReplayGuard, out: &mut [PulseFrame],
) -> Result<usize, PulseError> {
    let nonce = verify_batch_mac(batch, channel_key)?;
    if !guard.is_fresh(nonce) { return Err(PulseError::ReplayedBatchNonce); }
    let count = decrypt_and_decode_batch_body(batch, channel_key, out)?;
    guard.check_and_record(nonce)?;
    Ok(count)
}

pub use crate::partition::{
    spender_vk_digest, split_envelope_into_islands, split_envelope_into_islands_pinned,
    IslandLeaseAllocation, IslandSpendRecord, PartitionLedger, PartitionMergeReport,
};

/// Sans-IO `quinn-proto` transport config, `BLAKE3` stateless reset key, and stream-ID mapper.
#[cfg(all(feature = "quic-proto", not(target_arch = "wasm32")))]
pub mod quic_adapter {
    extern crate alloc;
    use super::{PulseError, QuicPulseStreamClass};
    use alloc::sync::Arc;
    use qualia_vault::ct_eq_slice;

    /// Keyed `BLAKE3` implementation of `quinn_proto::crypto::HmacKey` (zero `ring` dependency).
    #[derive(Clone)]
    pub struct Blake3ResetKey([u8; 32]);
    impl Blake3ResetKey { pub const fn new(key: [u8; 32]) -> Self { Self(key) } }
    impl quinn_proto::crypto::HmacKey for Blake3ResetKey {
        fn sign(&self, data: &[u8], signature_out: &mut [u8]) {
            let mut h = blake3::Hasher::new_keyed(&self.0);
            h.update(b"qualia-qdnf/quic-reset-token/v1\0"); h.update(data);
            h.finalize_xof().fill(signature_out);
        }
        fn signature_len(&self) -> usize { 32 }
        fn verify(&self, data: &[u8], signature: &[u8]) -> Result<(), quinn_proto::crypto::CryptoError> {
            if signature.len() != 32 { return Err(quinn_proto::crypto::CryptoError); }
            let mut expected = [0u8; 32]; self.sign(data, &mut expected);
            if ct_eq_slice(&expected, signature) { Ok(()) } else { Err(quinn_proto::crypto::CryptoError) }
        }
    }
    /// Builds the tuned sans-IO `quinn_proto::TransportConfig` for QDNF pulse traffic.
    pub fn build_qdnf_quic_transport_config() -> quinn_proto::TransportConfig {
        let mut cfg = quinn_proto::TransportConfig::default();
        cfg.datagram_receive_buffer_size(Some(65_536)); cfg.datagram_send_buffer_size(65_536);
        cfg.initial_rtt(core::time::Duration::from_millis(120));
        cfg.keep_alive_interval(Some(core::time::Duration::from_secs(15)));
        cfg.max_concurrent_bidi_streams(quinn_proto::VarInt::from_u32(64));
        cfg.max_concurrent_uni_streams(quinn_proto::VarInt::from_u32(64));
        cfg.pad_to_mtu(true); cfg.allow_spin(false); cfg
    }
    /// Builds a `quinn_proto::EndpointConfig` backed by `Blake3ResetKey`.
    pub fn build_qdnf_quic_endpoint_config(reset_key: [u8; 32]) -> Result<quinn_proto::EndpointConfig, PulseError> {
        let mut cfg = quinn_proto::EndpointConfig::new(Arc::new(Blake3ResetKey::new(reset_key)));
        cfg.max_udp_payload_size(1_200).map_err(|_| PulseError::InvalidConfig)?; Ok(cfg)
    }
    /// Constructs a sans-IO `quinn_proto::Endpoint` with deterministic seeding and zero socket I/O.
    pub fn build_qdnf_quic_endpoint(reset_key: [u8; 32], rng_seed: [u8; 32]) -> Result<quinn_proto::Endpoint, PulseError> {
        Ok(quinn_proto::Endpoint::new(Arc::new(build_qdnf_quic_endpoint_config(reset_key)?), None, false, Some(rng_seed)))
    }
    /// Maps a logical `QuicPulseStreamClass` and sequence onto a typed `quinn_proto::StreamId`.
    pub fn map_pulse_stream_id(class: QuicPulseStreamClass, initiator: quinn_proto::Side, seq: u64) -> Result<quinn_proto::StreamId, PulseError> {
        if seq >= (1u64 << 58) { return Err(PulseError::InvalidStreamSequence); }
        let (dir, tag) = match class {
            QuicPulseStreamClass::AvaPoll => (quinn_proto::Dir::Uni, 0u64),
            QuicPulseStreamClass::AvaReply => (quinn_proto::Dir::Uni, 1u64),
            QuicPulseStreamClass::BlindedRfq => (quinn_proto::Dir::Bi, 2u64),
            QuicPulseStreamClass::HmcRangeSlice => (quinn_proto::Dir::Bi, 3u64),
        };
        Ok(quinn_proto::StreamId::new(initiator, dir, (seq << 2) | tag))
    }
}
