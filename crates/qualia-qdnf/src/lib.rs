// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Qualia Decentralized Network Fabric (QDNF) routing, sync, KEM sessions, and carriage ticks.

#![no_std]
#![forbid(unsafe_code)]

use core::mem::{align_of, offset_of, size_of};
use hmc_kit::HMC_PAGE_ALIGN;
use ml_kem::{
    kem::Decapsulate, ml_kem_768::Ciphertext as MlKem768Ciphertext, DecapsulationKey768,
    EncapsulationKey768, Key as KemKey,
};
use qualia_vault::{ct_eq_32, q_hash, ML_KEM_768_CT_LEN, ML_KEM_768_EK_LEN};

pub const QDNF_MTU_DATAGRAM_MAX: usize = 1_200;
pub const QDNF_HMC_SLICE_ALIGN: usize = HMC_PAGE_ALIGN;
pub const QDNF_CARRIAGE_UNIT_PER_MIB: u8 = 0x01;
pub const QDNF_CARRIAGE_UNIT_ATTENTION_CPM: u8 = 0x02;
pub const QDNF_CARRIAGE_UNIT_SPARQL_TICK: u8 = 0x03;
pub const QDNF_TICK_FLAG_FINAL_FLUSH: u8 = 1 << 0;
pub const QDNF_TICK_FLAG_SPONSOR_SUBSIDIZED: u8 = 1 << 1;
pub const QDNF_TICK_FLAG_MULTI_HOP_SPLIT: u8 = 1 << 2;
pub const QDNF_RADIX_BUCKETS: usize = 16;
pub const QDNF_TICK_MAC_CTX: &[u8] = b"qualia-qdnf/carriage-micro-tick/v1\0";
pub const QDNF_SESSION_KDF_CTX: &[u8] = b"qualia-qdnf/mlkem768-session/v1\0";

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum QdnfError {
    UnknownScheme, EmptyAuthority, InvalidAuthority, NonZeroPadding, InvalidUnitKind(u8),
    InvalidMac, SessionMismatch, NonMonotonicTick, InvalidEncapsulationKey, InvalidCiphertext,
}

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct QdnfCarriageMicroTick {
    pub envelope_session_id: [u8; 32], pub cumulative_micro_units: u64, pub sequence_nonce: u64,
    pub unit_kind: u8, pub flags: u8, pub reserved_pad: [u8; 14], pub compact_authenticator: [u8; 64],
}

impl QdnfCarriageMicroTick {
    pub fn compute_mac(&self, session_key: &[u8; 32]) -> [u8; 32] {
        let mut h = blake3::Hasher::new_keyed(session_key);
        h.update(QDNF_TICK_MAC_CTX);
        h.update(&self.envelope_session_id);
        h.update(&self.cumulative_micro_units.to_le_bytes());
        h.update(&self.sequence_nonce.to_le_bytes());
        h.update(&[self.unit_kind, self.flags]);
        h.update(&self.reserved_pad);
        *h.finalize().as_bytes()
    }

    pub fn seal_mac(&mut self, session_key: &[u8; 32]) {
        let mac = self.compute_mac(session_key);
        self.compact_authenticator[..32].copy_from_slice(&mac);
        self.compact_authenticator[32..].fill(0);
    }

    pub fn verify_mac(&self, session_key: &[u8; 32]) -> bool {
        let expected = self.compute_mac(session_key);
        let mut tag_lo = [0u8; 32];
        let mut tag_hi = [0u8; 32];
        tag_lo.copy_from_slice(&self.compact_authenticator[..32]);
        tag_hi.copy_from_slice(&self.compact_authenticator[32..]);
        ct_eq_32(&tag_lo, &expected) & ct_eq_32(&tag_hi, &[0u8; 32])
    }

    pub fn verify_progression(prev: &Self, next: &Self, session_key: &[u8; 32]) -> Result<(), QdnfError> {
        if !next.verify_mac(session_key) { return Err(QdnfError::InvalidMac); }
        if next.reserved_pad != [0u8; 14] { return Err(QdnfError::NonZeroPadding); }
        if !matches!(next.unit_kind, 0x01..=0x03) { return Err(QdnfError::InvalidUnitKind(next.unit_kind)); }
        if !ct_eq_32(&prev.envelope_session_id, &next.envelope_session_id) { return Err(QdnfError::SessionMismatch); }
        if next.sequence_nonce <= prev.sequence_nonce || next.cumulative_micro_units < prev.cumulative_micro_units {
            return Err(QdnfError::NonMonotonicTick);
        }
        Ok(())
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum QdnfRealm { Q42 = 0x01, Q42Secure = 0x02, Hmc = 0x03, Qualia = 0x04 }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ParsedQdnfUri<'a> {
    pub realm: QdnfRealm, pub authority: &'a str, pub path: &'a str,
    pub requires_pqc_session: bool, pub route_qhash: u64,
}

pub fn route_qdnf_uri(uri: &str) -> Result<ParsedQdnfUri<'_>, QdnfError> {
    let (realm, rest, requires_pqc_session) = if let Some(r) = uri.strip_prefix("q42s://") { (QdnfRealm::Q42Secure, r, true) }
    else if let Some(r) = uri.strip_prefix("q42://") { (QdnfRealm::Q42, r, false) }
    else if let Some(r) = uri.strip_prefix("hmc://") { (QdnfRealm::Hmc, r, false) }
    else if let Some(r) = uri.strip_prefix("qualia://") { (QdnfRealm::Qualia, r, true) }
    else { return Err(QdnfError::UnknownScheme); };
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if authority.is_empty() { return Err(QdnfError::EmptyAuthority); }
    if authority.bytes().any(|b| b <= 0x20 || b == 0x7F) { return Err(QdnfError::InvalidAuthority); }
    Ok(ParsedQdnfUri { realm, authority, path, requires_pqc_session, route_qhash: q_hash(uri) })
}

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct CbUsriCellTag { pub cell_bytes: [u8; 16] }

impl CbUsriCellTag {
    #[inline] pub const fn from_bytes(cell_bytes: [u8; 16]) -> Self { Self { cell_bytes } }

    pub fn derive_bioregion(coarse_bioregion: u32, healpix_order: u8, healpix_pixel: u64) -> Self {
        let mut cell_bytes = [0u8; 16];
        cell_bytes[0..4].copy_from_slice(&coarse_bioregion.to_le_bytes());
        cell_bytes[4] = healpix_order;
        cell_bytes[8..16].copy_from_slice(&healpix_pixel.to_le_bytes());
        Self { cell_bytes }
    }

    #[inline] pub const fn coarse_bioregion_u32(&self) -> u32 {
        u32::from_le_bytes([self.cell_bytes[0], self.cell_bytes[1], self.cell_bytes[2], self.cell_bytes[3]])
    }
    #[inline] pub const fn healpix_order(&self) -> u8 { self.cell_bytes[4] }
    #[inline] pub const fn is_same_bioregion(&self, other: &Self) -> bool {
        self.coarse_bioregion_u32() == other.coarse_bioregion_u32()
    }

    pub fn locality_bucket(&self, peer: &Self) -> u8 {
        if self.is_same_bioregion(peer) { return 0; }
        let mut prefix_zeros = 0u8;
        for (a, b) in self.cell_bytes.iter().zip(peer.cell_bytes.iter()) {
            let x = a ^ b;
            if x == 0 { prefix_zeros = prefix_zeros.saturating_add(8); }
            else { prefix_zeros = prefix_zeros.saturating_add(x.leading_zeros() as u8); break; }
        }
        129u8.saturating_sub(prefix_zeros)
    }
}

const _: () = {
    assert!(size_of::<QdnfCarriageMicroTick>() == 128 && align_of::<QdnfCarriageMicroTick>() == 8);
    assert!(offset_of!(QdnfCarriageMicroTick, envelope_session_id) == 0 && offset_of!(QdnfCarriageMicroTick, cumulative_micro_units) == 32);
    assert!(offset_of!(QdnfCarriageMicroTick, sequence_nonce) == 40 && offset_of!(QdnfCarriageMicroTick, unit_kind) == 48);
    assert!(offset_of!(QdnfCarriageMicroTick, flags) == 49 && offset_of!(QdnfCarriageMicroTick, reserved_pad) == 50);
    assert!(offset_of!(QdnfCarriageMicroTick, compact_authenticator) == 64);
    assert!(size_of::<CbUsriCellTag>() == 16 && align_of::<CbUsriCellTag>() == 8);
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RadixBucketSummary {
    pub bucket_xor: [[u8; 32]; QDNF_RADIX_BUCKETS],
    pub bucket_counts: [u32; QDNF_RADIX_BUCKETS],
}

impl RadixBucketSummary {
    pub fn from_digests(digests: &[[u8; 32]]) -> Self {
        let mut s = Self { bucket_xor: [[0u8; 32]; QDNF_RADIX_BUCKETS], bucket_counts: [0u32; QDNF_RADIX_BUCKETS] };
        for d in digests {
            let idx = usize::from(d[0] >> 4);
            s.bucket_counts[idx] = s.bucket_counts[idx].saturating_add(1);
            for (dst, src) in s.bucket_xor[idx].iter_mut().zip(d.iter()) { *dst ^= *src; }
        }
        s
    }
}

pub fn diff_radix_buckets(local: &RadixBucketSummary, remote: &RadixBucketSummary) -> u16 {
    let mut mask = 0u16;
    for i in 0..QDNF_RADIX_BUCKETS {
        if local.bucket_counts[i] != remote.bucket_counts[i] || !ct_eq_32(&local.bucket_xor[i], &remote.bucket_xor[i]) {
            mask |= 1u16 << i;
        }
    }
    mask
}

pub fn collect_radix_delta(digests: &[[u8; 32]], diff_mask: u16, out: &mut [[u8; 32]]) -> usize {
    let mut written = 0usize;
    for d in digests {
        if written >= out.len() { break; }
        if (diff_mask & (1u16 << (d[0] >> 4))) != 0 { out[written] = *d; written += 1; }
    }
    written
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MlKem768SessionFrame { pub ciphertext: [u8; ML_KEM_768_CT_LEN], pub session_key: [u8; 32] }

fn derive_mlkem_session_key(shared_secret: &[u8], ct_bytes: &[u8], context: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(QDNF_SESSION_KDF_CTX);
    h.update(shared_secret);
    h.update(ct_bytes);
    h.update(context);
    *h.finalize().as_bytes()
}

pub fn initiate_mlkem768_session(ek_bytes: &[u8; ML_KEM_768_EK_LEN], entropy_32: &[u8; 32], ctx: &[u8]) -> Result<MlKem768SessionFrame, QdnfError> {
    let ek_arr = KemKey::<EncapsulationKey768>::try_from(ek_bytes.as_slice()).map_err(|_| QdnfError::InvalidEncapsulationKey)?;
    let ek = EncapsulationKey768::new(&ek_arr).map_err(|_| QdnfError::InvalidEncapsulationKey)?;
    let (ct, ss) = ek.encapsulate_deterministic(&(*entropy_32).into());
    let mut ciphertext = [0u8; ML_KEM_768_CT_LEN];
    ciphertext.copy_from_slice(ct.as_slice());
    Ok(MlKem768SessionFrame { session_key: derive_mlkem_session_key(ss.as_slice(), &ciphertext, ctx), ciphertext })
}

pub fn accept_mlkem768_session(dk: &DecapsulationKey768, ciphertext: &[u8; ML_KEM_768_CT_LEN], ctx: &[u8]) -> Result<[u8; 32], QdnfError> {
    let ct = MlKem768Ciphertext::try_from(ciphertext.as_slice()).map_err(|_| QdnfError::InvalidCiphertext)?;
    Ok(derive_mlkem_session_key(dk.decapsulate(&ct).as_slice(), ciphertext, ctx))
}

#[inline]
pub const fn is_valid_hmc_range_slice(offset: u64, slice_len: u64, container_total_len: u64) -> bool {
    if slice_len == 0 || (offset % (QDNF_HMC_SLICE_ALIGN as u64)) != 0 { return false; }
    match offset.checked_add(slice_len) { Some(end) => end <= container_total_len, None => false }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StarlinkLinkParams {
    pub rtt_ms: u32, pub jitter_ms: u32, pub loss_bps: u32, pub max_retries: u8, pub seed: u64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StarlinkSimReport {
    pub packets_sent: u32, pub packets_delivered: u32, pub packets_dropped: u32,
    pub retransmissions: u32, pub failed_permanently: u32, pub total_elapsed_ms: u32, pub quorum_reached: bool,
}

#[inline]
const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub fn simulate_starlink_pulse_link(packet_count: u32, params: &StarlinkLinkParams) -> StarlinkSimReport {
    let (mut sent, mut delivered, mut dropped, mut retries, mut failed, mut max_ms) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    let max_attempts = u32::from(params.max_retries).saturating_add(1);
    for pkt in 0..packet_count {
        for attempt in 0..max_attempts {
            sent = sent.saturating_add(1);
            if attempt > 0 { retries = retries.saturating_add(1); }
            let h = splitmix64(params.seed ^ ((pkt as u64) << 16) ^ (attempt as u64));
            let roll_bps = (h % 10_000) as u32;
            let jitter = ((h >> 16) as u32) % params.jitter_ms.saturating_add(1);
            if roll_bps < params.loss_bps {
                dropped = dropped.saturating_add(1);
                if attempt + 1 == max_attempts { failed = failed.saturating_add(1); }
            } else {
                delivered = delivered.saturating_add(1);
                let elapsed = attempt.saturating_mul(params.rtt_ms).saturating_add(params.rtt_ms).saturating_add(jitter);
                if elapsed > max_ms { max_ms = elapsed; }
                break;
            }
        }
    }
    let quorum_reached = packet_count > 0 && u64::from(delivered) * 20 >= u64::from(packet_count) * 14 && max_ms <= 2_000;
    StarlinkSimReport {
        packets_sent: sent, packets_delivered: delivered, packets_dropped: dropped,
        retransmissions: retries, failed_permanently: failed, total_elapsed_ms: max_ms, quorum_reached,
    }
}

#[cfg(all(feature = "quic-proto", not(target_arch = "wasm32")))]
pub fn build_qdnf_quic_transport_config() -> quinn_proto::TransportConfig {
    let mut cfg = quinn_proto::TransportConfig::default();
    cfg.datagram_receive_buffer_size(Some(65_536));
    cfg.datagram_send_buffer_size(65_536);
    cfg.initial_rtt(core::time::Duration::from_millis(120));
    cfg.keep_alive_interval(Some(core::time::Duration::from_secs(15)));
    cfg.max_concurrent_bidi_streams(quinn_proto::VarInt::from_u32(64));
    cfg.max_concurrent_uni_streams(quinn_proto::VarInt::from_u32(64));
    cfg
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{encode_mlkem768_ek, VaultBranch, VaultMasterSeed};

    #[test]
    fn four_realm_uri_routing_and_cb_usri() {
        let r1 = route_qdnf_uri("q42://vol_abc123/nquin/0x42").unwrap();
        assert_eq!((r1.realm, r1.authority, r1.path, r1.requires_pqc_session), (QdnfRealm::Q42, "vol_abc123", "nquin/0x42", false));
        let r2 = route_qdnf_uri("q42s://fiduciary9/aura").unwrap();
        assert_eq!((r2.realm, r2.requires_pqc_session), (QdnfRealm::Q42Secure, true));
        let r3 = route_qdnf_uri("hmc://mirror-east/crest.hmc").unwrap();
        assert_eq!((r3.realm, r3.requires_pqc_session), (QdnfRealm::Hmc, false));
        let r4 = route_qdnf_uri("qualia://chora/universe").unwrap();
        assert_eq!((r4.realm, r4.requires_pqc_session), (QdnfRealm::Qualia, true));
        assert_eq!(route_qdnf_uri("https://legacy.example"), Err(QdnfError::UnknownScheme));
        assert_eq!(route_qdnf_uri("q42:///missing-auth"), Err(QdnfError::EmptyAuthority));

        let gipps_a = CbUsriCellTag::derive_bioregion(0x0E01, 4, 99);
        let gipps_b = CbUsriCellTag::derive_bioregion(0x0E01, 4, 100);
        let cbr = CbUsriCellTag::derive_bioregion(0x0E02, 4, 99);
        assert!(gipps_a.is_same_bioregion(&gipps_b) && gipps_a.locality_bucket(&gipps_b) == 0);
        assert!(!gipps_a.is_same_bioregion(&cbr) && gipps_a.locality_bucket(&cbr) > 0);
    }

    #[test]
    fn microtick_mac_and_tamper_rejection() {
        let key = [0x4Au8; 32];
        let mut t1 = QdnfCarriageMicroTick {
            envelope_session_id: [0x11; 32], cumulative_micro_units: 500, sequence_nonce: 1,
            unit_kind: QDNF_CARRIAGE_UNIT_PER_MIB, flags: QDNF_TICK_FLAG_MULTI_HOP_SPLIT,
            reserved_pad: [0u8; 14], compact_authenticator: [0u8; 64],
        };
        t1.seal_mac(&key);
        assert!(t1.verify_mac(&key));
        let (mut bad_pad, mut bad_tail) = (t1, t1);
        bad_pad.reserved_pad[13] ^= 0x01;
        bad_tail.compact_authenticator[63] ^= 0x80;
        assert!(!bad_pad.verify_mac(&key) && !bad_tail.verify_mac(&key));
        let mut t2 = t1;
        t2.cumulative_micro_units = 900;
        t2.sequence_nonce = 2;
        t2.seal_mac(&key);
        assert!(QdnfCarriageMicroTick::verify_progression(&t1, &t2, &key).is_ok());
        assert_eq!(QdnfCarriageMicroTick::verify_progression(&t2, &t1, &key), Err(QdnfError::NonMonotonicTick));
    }

    #[test]
    fn mlkem768_session_key_agreement_and_radix_sync() {
        let master = VaultMasterSeed::from_bytes([0x66u8; 32]);
        let (dk, ek) = master.derive_mlkem768_keypair(VaultBranch::CarriageAndMedia, 3, b"qdnf-link");
        let (wrong_dk, _) = master.derive_mlkem768_keypair(VaultBranch::MutualCredit, 3, b"qdnf-link");
        let frame = initiate_mlkem768_session(&encode_mlkem768_ek(&ek), &[0x7Bu8; 32], b"q42s://peer").unwrap();
        let rx_key = accept_mlkem768_session(&dk, &frame.ciphertext, b"q42s://peer").unwrap();
        let wrong_key = accept_mlkem768_session(&wrong_dk, &frame.ciphertext, b"q42s://peer").unwrap();
        assert!(ct_eq_32(&frame.session_key, &rx_key) && !ct_eq_32(&frame.session_key, &wrong_key));

        let (d0, d1, d2) = ([0x01u8; 32], [0x12u8; 32], [0xF3u8; 32]);
        let diff = diff_radix_buckets(&RadixBucketSummary::from_digests(&[d0, d1, d2]), &RadixBucketSummary::from_digests(&[d0, d1]));
        assert_eq!(diff, 1u16 << 0xF);
        let mut delta = [[0u8; 32]; 4];
        assert_eq!(collect_radix_delta(&[d0, d1, d2], diff, &mut delta), 1);
        assert_eq!(delta[0], d2);
    }

    #[test]
    fn range_slice_overflow_and_starlink_pulse_link() {
        assert!(is_valid_hmc_range_slice(0, 4_096, 65_536) && is_valid_hmc_range_slice(4_096, 128, 8_192));
        assert!(!is_valid_hmc_range_slice(512, 4_096, 65_536) && !is_valid_hmc_range_slice(0, 0, 65_536));
        assert!(!is_valid_hmc_range_slice(u64::MAX - 4_095, 8_192, u64::MAX));
        assert!(!is_valid_hmc_range_slice(65_536, 4_096, 65_536));

        let starlink = StarlinkLinkParams { rtt_ms: 120, jitter_ms: 35, loss_bps: 200, max_retries: 3, seed: 42 };
        let r_ok = simulate_starlink_pulse_link(200, &starlink);
        assert_eq!(r_ok.packets_sent, 200 + r_ok.retransmissions);
        assert_eq!(r_ok.packets_sent, r_ok.packets_delivered + r_ok.packets_dropped);
        assert_eq!(r_ok.packets_delivered + r_ok.failed_permanently, 200);
        assert!(r_ok.packets_dropped > 0 && r_ok.retransmissions > 0 && r_ok.quorum_reached);

        let r_fail = simulate_starlink_pulse_link(20, &StarlinkLinkParams { loss_bps: 10_000, ..starlink });
        assert_eq!((r_fail.packets_delivered, r_fail.failed_permanently, r_fail.quorum_reached), (0, 20, false));
    }
}
