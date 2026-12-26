// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Qualia Decentralized Network Fabric (QDNF) routing, DID resolution,
//! big-endian `CB-USRI` locality tags, mutual-auth PQC sessions, hierarchical 256-bit
//! radix sync, canonical 128-byte carriage micro-ticks, and sans-IO QUIC pulse framing.

#![no_std]
#![forbid(unsafe_code)]

pub mod partition;
pub mod quic_pulse;
pub mod radix256;
pub mod radix_wire;
pub mod session;
pub mod tick;

use core::cmp::Ordering;
use core::mem::{align_of, offset_of, size_of};
use hmc_kit::HMC_PAGE_ALIGN;
use qualia_vault::q_hash;

#[cfg(all(feature = "quic-proto", not(target_arch = "wasm32")))]
pub use quic_pulse::quic_adapter::{
    build_qdnf_quic_endpoint, build_qdnf_quic_endpoint_config, build_qdnf_quic_transport_config,
    map_pulse_stream_id, Blake3ResetKey,
};
pub use quic_pulse::{
    decode_oblivious_4k_batch, decode_oblivious_4k_batch_checked, decode_pulse_frame,
    encode_oblivious_4k_batch, encode_pulse_frame, oblivious_batch_nonce, spender_vk_digest,
    split_envelope_into_islands, split_envelope_into_islands_pinned, AvaPollFrame, AvaReplyFrame,
    BlindedRfqFrame, HmcRangeSliceFrame, IslandLeaseAllocation, IslandSpendRecord,
    ObliviousBatchReplayGuard, PartitionLedger, PartitionMergeReport, PulseError, PulseFrame,
    QuicPulseStreamClass, HMC_SLICE_ALLOWED_FLAGS_MASK, MAX_BLINDED_RFQ_PAYLOAD,
    MAX_FRAMES_PER_BATCH, OBLIVIOUS_BATCH_BYTES, OBLIVIOUS_BATCH_HEADER_LEN,
    OBLIVIOUS_BATCH_MAGIC, QUIC_PULSE_MAGIC,
};
pub use radix256::{
    decode_digest_batch, decode_prefix_frame, encode_digest_batch, encode_prefix_frame,
    Radix256Tree, RadixError, RadixPrefixDigest, RADIX_BATCH_FRAME_MAGIC, RADIX_LZ4_FRAME_MAGIC,
    RADIX_MAX_LZ4_RAW_BYTES, RADIX_PREFIX_FRAME_LEN, RADIX_PREFIX_FRAME_MAGIC,
};
#[cfg(feature = "std")]
pub use radix256::{decode_digest_batch_lz4, encode_digest_batch_lz4};
pub use session::{
    client_finalize_mutual_session, client_initiate_mutual_session, peer_vk_fingerprint,
    server_accept_mutual_session, EstablishedSessionKeys, MlKemMutualClientHello,
    MlKemMutualServerAuth, PendingClientHandshake, SessionError, QDNF_HANDSHAKE_INIT_CTX,
    QDNF_HANDSHAKE_RESP_CTX, QDNF_SESSION_KDF_CTX,
};
pub use tick::{
    compute_tick_authenticator, compute_tick_rln_msg_digest, AttentionProof, CarriageTaxTreatment,
    CarriageUnitKind, QdnfCarriageMicroTick, QdnfTickError, CARRIAGE_IS_NON_ROYALTY,
    QDNF_CARRIAGE_UNIT_ATTENTION_CPM, QDNF_CARRIAGE_UNIT_PER_MIB, QDNF_CARRIAGE_UNIT_SPARQL_TICK,
    QDNF_RLN_MSG_CTX, QDNF_TICK_ALLOWED_FLAGS_MASK, QDNF_TICK_FLAG_FINAL_FLUSH,
    QDNF_TICK_FLAG_MULTI_HOP_SPLIT, QDNF_TICK_FLAG_SPONSOR_SUBSIDIZED, QDNF_TICK_MAC_CTX,
};

/// Maximum single UDP datagram payload size safe across standard internet paths.
pub const QDNF_MTU_DATAGRAM_MAX: usize = 1_200;
/// Alignment unit for `.hmc` range slice requests (4 KiB).
pub const QDNF_HMC_SLICE_ALIGN: usize = HMC_PAGE_ALIGN;

/// Routing, URI/DID parsing, and locality validation errors.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum QdnfError {
    UnknownScheme,
    EmptyAuthority,
    InvalidAuthority,
    InvalidDid,
    InvalidHealpixOrder(u8),
    Tick(QdnfTickError),
    Session(SessionError),
}

impl From<QdnfTickError> for QdnfError {
    #[inline]
    fn from(e: QdnfTickError) -> Self {
        Self::Tick(e)
    }
}

impl From<SessionError> for QdnfError {
    #[inline]
    fn from(e: SessionError) -> Self {
        Self::Session(e)
    }
}

/// The four normative QDNF URI realms.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum QdnfRealm {
    Q42 = 0x01,
    Webizen = 0x02,
    Solid = 0x03,
    HttpsOutbound = 0x04,
}

/// Supported decentralized identifier methods resolved natively by QDNF.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum QdnfDidMethod {
    Q42 = 0x01,
    Qi = 0x02,
}

/// Parsed normative QDNF URI route descriptor.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ParsedQdnfUri<'a> {
    pub realm: QdnfRealm,
    pub authority: &'a str,
    pub path: &'a str,
    pub requires_pqc_session: bool,
    pub isolated_outbound_worker: bool,
    pub route_qhash: u64,
}

/// Parsed `did:q42:` or `did:qi:` identifier bound to a deterministic routing `q_hash`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ResolvedQdnfDid<'a> {
    pub method: QdnfDidMethod,
    pub method_specific_id: &'a str,
    pub target_realm: QdnfRealm,
    pub identifier_qhash: u64,
}

/// Routes a URI strictly across the four normative realms (`q42://`, `webizen://`, `solid://`,
/// and isolated outbound-worker `https://`), rejecting all unknown or legacy schemes.
///
/// The secure `q42s://` scheme routes to `QdnfRealm::Q42` with `requires_pqc_session = true`.
pub fn route_qdnf_uri(uri: &str) -> Result<ParsedQdnfUri<'_>, QdnfError> {
    let (realm, rest, requires_pqc_session, isolated_outbound_worker) =
        if let Some(r) = uri.strip_prefix("q42s://") {
            (QdnfRealm::Q42, r, true, false)
        } else if let Some(r) = uri.strip_prefix("q42://") {
            (QdnfRealm::Q42, r, false, false)
        } else if let Some(r) = uri.strip_prefix("webizen://") {
            (QdnfRealm::Webizen, r, true, false)
        } else if let Some(r) = uri.strip_prefix("solid://") {
            (QdnfRealm::Solid, r, true, false)
        } else if let Some(r) = uri.strip_prefix("https://") {
            (QdnfRealm::HttpsOutbound, r, false, true)
        } else {
            return Err(QdnfError::UnknownScheme);
        };
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    if authority.is_empty() {
        return Err(QdnfError::EmptyAuthority);
    }
    if authority.bytes().any(|b| b <= 0x20 || b == 0x7F || matches!(b, b'@' | b'\\' | b'?' | b'#')) {
        return Err(QdnfError::InvalidAuthority);
    }
    Ok(ParsedQdnfUri {
        realm,
        authority,
        path,
        requires_pqc_session,
        isolated_outbound_worker,
        route_qhash: q_hash(uri),
    })
}

/// Validates and resolves `did:q42:<id>` or `did:qi:<id>` decentralized identifiers.
pub fn resolve_qdnf_did(did: &str) -> Result<ResolvedQdnfDid<'_>, QdnfError> {
    let (method, id, target_realm) = if let Some(rest) = did.strip_prefix("did:q42:") {
        (QdnfDidMethod::Q42, rest, QdnfRealm::Q42)
    } else if let Some(rest) = did.strip_prefix("did:qi:") {
        (QdnfDidMethod::Qi, rest, QdnfRealm::Webizen)
    } else {
        return Err(QdnfError::InvalidDid);
    };
    if id.is_empty() || id.starts_with(':') || id.ends_with(':') || id.contains("::") {
        return Err(QdnfError::InvalidDid);
    }
    if !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':')) {
        return Err(QdnfError::InvalidDid);
    }
    Ok(ResolvedQdnfDid { method, method_specific_id: id, target_realm, identifier_qhash: q_hash(did) })
}

/// Canonical 16-byte big-endian `CB-USRI` / HEALPix cell tag ordered by bioregion, order, then pixel.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct CbUsriCellTag {
    pub cell_bytes: [u8; 16],
}

impl Ord for CbUsriCellTag {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.cell_bytes.cmp(&other.cell_bytes)
    }
}

impl PartialOrd for CbUsriCellTag {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl CbUsriCellTag {
    #[inline]
    pub const fn from_bytes(cell_bytes: [u8; 16]) -> Self {
        Self { cell_bytes }
    }

    /// Encodes `(coarse_bioregion, healpix_order, healpix_pixel)` in canonical big-endian prefix order.
    pub const fn derive_bioregion(coarse_bioregion: u32, healpix_order: u8, healpix_pixel: u64) -> Self {
        let bio = coarse_bioregion.to_be_bytes();
        let pix = healpix_pixel.to_be_bytes();
        Self {
            cell_bytes: [
                bio[0], bio[1], bio[2], bio[3], healpix_order, 0, 0, 0,
                pix[0], pix[1], pix[2], pix[3], pix[4], pix[5], pix[6], pix[7],
            ],
        }
    }

    /// Checked constructor enforcing standard 64-bit HEALPix order bounds (`<= 29`).
    pub const fn try_derive_bioregion(
        coarse_bioregion: u32,
        healpix_order: u8,
        healpix_pixel: u64,
    ) -> Result<Self, QdnfError> {
        if healpix_order > 29 {
            return Err(QdnfError::InvalidHealpixOrder(healpix_order));
        }
        Ok(Self::derive_bioregion(coarse_bioregion, healpix_order, healpix_pixel))
    }

    #[inline]
    pub const fn coarse_bioregion_u32(&self) -> u32 {
        u32::from_be_bytes([self.cell_bytes[0], self.cell_bytes[1], self.cell_bytes[2], self.cell_bytes[3]])
    }

    #[inline]
    pub const fn healpix_order(&self) -> u8 {
        self.cell_bytes[4]
    }

    #[inline]
    pub const fn healpix_pixel(&self) -> u64 {
        u64::from_be_bytes([
            self.cell_bytes[8], self.cell_bytes[9], self.cell_bytes[10], self.cell_bytes[11],
            self.cell_bytes[12], self.cell_bytes[13], self.cell_bytes[14], self.cell_bytes[15],
        ])
    }

    #[inline]
    pub const fn is_same_bioregion(&self, other: &Self) -> bool {
        self.coarse_bioregion_u32() == other.coarse_bioregion_u32()
    }

    /// Computes canonical big-endian prefix distance across all 128 bits (`0` iff exact cell match).
    ///
    /// Same bioregion & order with distinct `healpix_pixel` yields `1..=64`; same bioregion with
    /// distinct order yields `65..=96`; distinct bioregion yields `97..=128`.
    pub fn locality_bucket(&self, peer: &Self) -> u8 {
        let mut prefix_bits = 0u8;
        for (a, b) in self.cell_bytes.iter().zip(peer.cell_bytes.iter()) {
            let x = a ^ b;
            if x == 0 {
                prefix_bits = prefix_bits.saturating_add(8);
            } else {
                prefix_bits = prefix_bits.saturating_add(x.leading_zeros() as u8);
                break;
            }
        }
        128u8.saturating_sub(prefix_bits)
    }
}

const _: () = {
    assert!(size_of::<CbUsriCellTag>() == 16 && align_of::<CbUsriCellTag>() == 8);
    assert!(offset_of!(CbUsriCellTag, cell_bytes) == 0);
};

/// Validates 4 KiB alignment and checked bounds for `.hmc` range slice requests.
#[inline]
pub const fn is_valid_hmc_range_slice(offset: u64, slice_len: u64, container_total_len: u64) -> bool {
    if slice_len == 0 || (offset % (QDNF_HMC_SLICE_ALIGN as u64)) != 0 {
        return false;
    }
    match offset.checked_add(slice_len) {
        Some(end) => end <= container_total_len,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{
        ct_eq_32, encode_mldsa65_vk, encode_mlkem768_ek, LeU128, ScopedVelocityEnvelope,
        VaultBranch, VaultMasterSeed, DOMAIN_MASK_CARRIAGE,
    };

    #[test]
    fn four_realm_uris_did_resolution_and_be_cb_usri() {
        let r1 = route_qdnf_uri("q42://vol_abc123/nquin/0x42").unwrap();
        assert_eq!((r1.realm, r1.requires_pqc_session, r1.isolated_outbound_worker), (QdnfRealm::Q42, false, false));
        let r1s = route_qdnf_uri("q42s://fiduciary9/aura").unwrap();
        assert_eq!((r1s.realm, r1s.requires_pqc_session), (QdnfRealm::Q42, true));
        let r2 = route_qdnf_uri("webizen://chora/universe").unwrap();
        assert_eq!((r2.realm, r2.requires_pqc_session), (QdnfRealm::Webizen, true));
        let r3 = route_qdnf_uri("solid://pod.example/profile/card").unwrap();
        assert_eq!((r3.realm, r3.requires_pqc_session), (QdnfRealm::Solid, true));
        let r4 = route_qdnf_uri("https://legacy.example/doc").unwrap();
        assert_eq!((r4.realm, r4.requires_pqc_session, r4.isolated_outbound_worker), (QdnfRealm::HttpsOutbound, false, true));
        assert_eq!(route_qdnf_uri("http://insecure.example"), Err(QdnfError::UnknownScheme));
        assert_eq!(route_qdnf_uri("hmc://old"), Err(QdnfError::UnknownScheme));
        assert_eq!(route_qdnf_uri("qualia://old"), Err(QdnfError::UnknownScheme));
        assert_eq!(route_qdnf_uri("https://user@evil.example/"), Err(QdnfError::InvalidAuthority));
        assert_eq!(route_qdnf_uri("https://a\\b.example/"), Err(QdnfError::InvalidAuthority));
        assert_eq!(route_qdnf_uri("https://evil.example?q=1"), Err(QdnfError::InvalidAuthority));
        assert_eq!(route_qdnf_uri("https://evil.example#frag"), Err(QdnfError::InvalidAuthority));

        let d1 = resolve_qdnf_did("did:q42:bioregion.au:0x42").unwrap();
        assert_eq!((d1.method, d1.target_realm), (QdnfDidMethod::Q42, QdnfRealm::Q42));
        let d2 = resolve_qdnf_did("did:qi:natural_person_1").unwrap();
        assert_eq!((d2.method, d2.target_realm), (QdnfDidMethod::Qi, QdnfRealm::Webizen));
        assert_eq!(resolve_qdnf_did("did:web:evil.example"), Err(QdnfError::InvalidDid));
        assert_eq!(resolve_qdnf_did("did:q42::empty"), Err(QdnfError::InvalidDid));

        let a = CbUsriCellTag::try_derive_bioregion(0x0E01, 4, 99).unwrap();
        let b = CbUsriCellTag::try_derive_bioregion(0x0E01, 4, 100).unwrap();
        let c = CbUsriCellTag::try_derive_bioregion(0x0E02, 4, 99).unwrap();
        assert_eq!(a.coarse_bioregion_u32(), 0x0E01);
        assert_eq!(a.healpix_pixel(), 99);
        assert!(a < b && b < c);
        assert_eq!(a.locality_bucket(&a), 0);
        assert!((1..=64).contains(&a.locality_bucket(&b)));
        assert!(a.locality_bucket(&b) < a.locality_bucket(&c));
        assert_eq!(CbUsriCellTag::try_derive_bioregion(1, 30, 0), Err(QdnfError::InvalidHealpixOrder(30)));
    }

    #[test]
    fn mutual_auth_session_rejects_impersonator_and_unpinned_client() {
        let srv_seed = VaultMasterSeed::from_bytes([0x66u8; 32]);
        let cli_seed = VaultMasterSeed::from_bytes([0x77u8; 32]);
        let eve_seed = VaultMasterSeed::from_bytes([0x88u8; 32]);
        let (srv_dk, srv_ek) = srv_seed.derive_mlkem768_keypair(VaultBranch::CarriageAndMedia, 1, b"kem");
        let (srv_sk, srv_vk) = srv_seed.derive_mldsa65_keypair(VaultBranch::CarriageAndMedia, 1, b"id");
        let (cli_sk, cli_vk) = cli_seed.derive_mldsa65_keypair(VaultBranch::CarriageAndMedia, 2, b"id");
        let (eve_sk, eve_vk) = eve_seed.derive_mldsa65_keypair(VaultBranch::CarriageAndMedia, 3, b"id");
        let srv_vk_b = encode_mldsa65_vk(&srv_vk);
        let cli_vk_b = encode_mldsa65_vk(&cli_vk);
        let eve_vk_b = encode_mldsa65_vk(&eve_vk);
        let ek_b = encode_mlkem768_ek(&srv_ek);

        let (hello, pending) = client_initiate_mutual_session(&ek_b, &srv_vk_b, &cli_sk, [0x11; 32], &[0x22; 32], b"q42s://p").unwrap();
        let (auth, s_keys) = server_accept_mutual_session(&srv_dk, &srv_sk, &[cli_vk_b], &hello, [0x33; 32], b"q42s://p").unwrap();
        let c_keys = client_finalize_mutual_session(pending, &auth).unwrap();
        assert!(ct_eq_32(&c_keys.session_key, &s_keys.session_key));
        assert!(ct_eq_32(&c_keys.tx_key, &s_keys.rx_key) && ct_eq_32(&c_keys.rx_key, &s_keys.tx_key));

        let (eve_hello, _) = client_initiate_mutual_session(&ek_b, &srv_vk_b, &eve_sk, [0x12; 32], &[0x23; 32], b"q42s://p").unwrap();
        assert_eq!(
            server_accept_mutual_session(&srv_dk, &srv_sk, &[cli_vk_b], &eve_hello, [0x34; 32], b"q42s://p").err(),
            Some(SessionError::UnpinnedPeer)
        );
        let (_, pending2) = client_initiate_mutual_session(&ek_b, &srv_vk_b, &cli_sk, [0x11; 32], &[0x22; 32], b"q42s://p").unwrap();
        let mut fake_auth = auth;
        fake_auth.server_mldsa_vk = eve_vk_b;
        assert_eq!(client_finalize_mutual_session(pending2, &fake_auth), Err(SessionError::UnpinnedPeer));
    }

    #[test]
    fn canonical_microtick_progression_and_radix256_sync() {
        let key = [0x4Au8; 32];
        let env = ScopedVelocityEnvelope {
            envelope_id: [0x11; 32], entity_class_commitment: [0x22; 32],
            allowed_domain_mask: DOMAIN_MASK_CARRIAGE, max_units_per_24h: LeU128::from_u64(1_000),
            expiry_epoch: 5_000, authority_tree_proof_root: [0x33; 32],
        };
        let p1 = AttentionProof { rln_epoch_slot: 1, rln_y_m31: 10, rln_x_m31: 20, dwell_duration_secs: 0, artifact_digest: [0xAA; 32], issued_epoch: 100, expiry_epoch: 200 };
        let mut t1 = QdnfCarriageMicroTick { envelope_session_id: [0x11; 32], cumulative_micro_units: 400, sequence_nonce: 1, unit_kind: QDNF_CARRIAGE_UNIT_PER_MIB, flags: 0, reserved_pad: [0u8; 14], compact_authenticator: [0u8; 64] };
        t1.seal_mac(&key, &p1);
        let mut bad_p = p1; bad_p.dwell_duration_secs = 9;
        assert!(!t1.verify_mac(&key, &bad_p));
        let mut t_zero = t1; t_zero.sequence_nonce = 2; t_zero.seal_mac(&key, &p1);
        assert_eq!(QdnfCarriageMicroTick::verify_progression(&t1, &p1, &t_zero, &p1, &key, &env, 150), Err(QdnfTickError::ZeroDeltaNonFinal));
        let mut t2 = t1; t2.sequence_nonce = 2; t2.cumulative_micro_units = 900; t2.seal_mac(&key, &p1);
        assert_eq!(QdnfCarriageMicroTick::verify_progression(&t1, &p1, &t2, &p1, &key, &env, 150), Ok(500));

        let (mut a, mut b) = (Radix256Tree::<64>::new(), Radix256Tree::<64>::new());
        let (d0, mut d1, d2) = ([0x01u8; 32], [0x01u8; 32], [0xF3u8; 32]);
        d1[31] ^= 0x01; // single-bit difference at bit 255!
        for k in [d0, d1, d2] { a.insert(k).unwrap(); }
        for k in [d0, d2] { b.insert(k).unwrap(); }
        let mut missing = [[0u8; 32]; 4];
        assert_eq!(a.diff_missing_for(&b, &mut missing), 1);
        assert_eq!(missing[0], d1);
        let mut fbuf = [0u8; RADIX_PREFIX_FRAME_LEN];
        let s = a.prefix_summary(&d0, 255).unwrap();
        assert_eq!(encode_prefix_frame(&s, &mut fbuf).unwrap(), RADIX_PREFIX_FRAME_LEN);
        assert_eq!(decode_prefix_frame(&fbuf).unwrap(), s);
    }

    #[test]
    fn oblivious_4k_batch_and_partition_split_merge_double_spend() {
        let key = [0x55u8; 32];
        let bad_flag_frame = PulseFrame::HmcRangeSlice(HmcRangeSliceFrame {
            container_digest: [2; 32], offset: 4_096, slice_len: 4_096,
            container_total_len: 65_536, flags: HMC_SLICE_ALLOWED_FLAGS_MASK | 0x04,
        });
        let mut fbuf = [0u8; 128];
        assert_eq!(encode_pulse_frame(&bad_flag_frame, &mut fbuf), Err(PulseError::InvalidFlags));
        let ok_slice = PulseFrame::HmcRangeSlice(HmcRangeSliceFrame {
            container_digest: [2; 32], offset: 4_096, slice_len: 4_096,
            container_total_len: 65_536, flags: HMC_SLICE_ALLOWED_FLAGS_MASK,
        });
        let n = encode_pulse_frame(&ok_slice, &mut fbuf).unwrap();
        let mut raw_bad = fbuf; raw_bad[60] |= 0x04;
        assert_eq!(decode_pulse_frame(&raw_bad[..n]), Err(PulseError::InvalidFlags));
        let frames = [
            PulseFrame::AvaPoll(AvaPollFrame { vertex_id: [1; 32], round: 7, sample_k: 20, flags: 0, cell_tag: CbUsriCellTag::derive_bioregion(0x0E01, 4, 12) }),
            ok_slice,
        ];
        let (mut wire, mut wire2) = ([0u8; OBLIVIOUS_BATCH_BYTES], [0u8; OBLIVIOUS_BATCH_BYTES]);
        encode_oblivious_4k_batch(&frames, &key, 99, &mut wire).unwrap();
        encode_oblivious_4k_batch(&frames, &key, 100, &mut wire2).unwrap();
        assert_eq!(oblivious_batch_nonce(&wire), Some(99));
        assert!(!wire[OBLIVIOUS_BATCH_HEADER_LEN..].windows(4).any(|w| w == QUIC_PULSE_MAGIC));
        assert_ne!(&wire[OBLIVIOUS_BATCH_HEADER_LEN..], &wire2[OBLIVIOUS_BATCH_HEADER_LEN..]);
        let mut decoded = [frames[0].clone(), frames[0].clone()];
        let mut guard = ObliviousBatchReplayGuard::new();
        assert_eq!(decode_oblivious_4k_batch_checked(&wire2, &key, &mut guard, &mut decoded).unwrap(), 2);
        assert_eq!(decode_oblivious_4k_batch_checked(&wire, &key, &mut guard, &mut decoded).unwrap(), 2);
        assert_eq!(&decoded, &frames);
        assert_eq!(decode_oblivious_4k_batch_checked(&wire, &key, &mut guard, &mut decoded), Err(PulseError::ReplayedBatchNonce));
        let mut forged_hi = wire; forged_hi[4..12].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(decode_oblivious_4k_batch_checked(&forged_hi, &key, &mut guard, &mut decoded), Err(PulseError::BatchIntegrityFailed));
        assert_eq!(guard.max_nonce(), Some(100));
        assert_eq!(decode_oblivious_4k_batch(&wire, &[0x56u8; 32], &mut decoded), Err(PulseError::BatchIntegrityFailed));
        wire[200] ^= 0xFF;
        assert_eq!(decode_oblivious_4k_batch(&wire, &key, &mut decoded), Err(PulseError::BatchIntegrityFailed));

        let parent = ScopedVelocityEnvelope {
            envelope_id: [0xA0; 32], entity_class_commitment: [0xA1; 32],
            allowed_domain_mask: DOMAIN_MASK_CARRIAGE, max_units_per_24h: LeU128::from_u64(1_000),
            expiry_epoch: 500, authority_tree_proof_root: [0xA2; 32],
        };
        let seed = VaultMasterSeed::from_bytes([0x33u8; 32]);
        let s_sk = seed.derive_schnorr_key(VaultBranch::CarriageAndMedia, 5, b"island");
        let eve_sk = seed.derive_schnorr_key(VaultBranch::CarriageAndMedia, 6, b"eve");
        let mut s_vk = [0u8; 32]; s_vk.copy_from_slice(s_sk.verifying_key().to_bytes().as_slice());
        let s_dig = spender_vk_digest(&s_vk);
        assert_eq!(split_envelope_into_islands_pinned(&parent, [1; 32], 1, LeU128::ZERO, s_dig, [2; 32], 2, LeU128::from_u64(10), s_dig, 400), Err(PulseError::ZeroSpendAmount));
        assert_eq!(split_envelope_into_islands_pinned(&parent, [1; 32], 1, LeU128::from_u64(10), [0; 32], [2; 32], 2, LeU128::from_u64(10), s_dig, 400), Err(PulseError::InvalidConfig));
        let (mut la, mut lb) = split_envelope_into_islands(&parent, [1; 32], 0x0E01, LeU128::from_u64(600), s_dig, [2; 32], 0x0E02, LeU128::from_u64(400), s_dig, 400).unwrap();
        let slash = 0x1234_5678u32;
        let sa = qualia_vault::evaluate_rln_share(slash, 42, &[0x11; 32]);
        let sb_ok = qualia_vault::evaluate_rln_share(slash, 43, &[0x22; 32]);
        let sb_dup_n = qualia_vault::evaluate_rln_share(slash, 44, &[0x44; 32]);
        let sb_fork = qualia_vault::evaluate_rln_share(slash, 42, &[0x33; 32]);
        let (mut wan, mut island_ok, mut island_bad) = (PartitionLedger::<8>::new(), PartitionLedger::<8>::new(), PartitionLedger::<8>::new());
        let ra = IslandSpendRecord::sign(parent.envelope_id, la.lease.lease_id, sa, LeU128::from_u64(200), 1, &s_sk).unwrap();
        let rb = IslandSpendRecord::sign(parent.envelope_id, lb.lease.lease_id, sb_ok, LeU128::from_u64(150), 2, &s_sk).unwrap();
        let rb_eve = IslandSpendRecord::sign(parent.envelope_id, lb.lease.lease_id, sb_dup_n, LeU128::from_u64(10), 3, &eve_sk).unwrap();
        assert_eq!(island_ok.apply_island_spend(&mut lb, rb_eve, 100), Err(PulseError::InvalidSpendSignature));
        assert_eq!(IslandSpendRecord::sign(parent.envelope_id, la.lease.lease_id, sa, LeU128::ZERO, 1, &s_sk), Err(PulseError::ZeroSpendAmount));
        let mut rb_bad = rb; rb_bad.sig_64[0] ^= 1;
        assert_eq!(island_ok.apply_island_spend(&mut lb, rb_bad, 100), Err(PulseError::InvalidSpendSignature));
        wan.apply_island_spend(&mut la, ra, 100).unwrap();
        island_ok.apply_island_spend(&mut lb, rb, 100).unwrap();
        let rb_dup = IslandSpendRecord::sign(parent.envelope_id, lb.lease.lease_id, sb_dup_n, LeU128::from_u64(10), 2, &s_sk).unwrap();
        assert_eq!(island_ok.apply_island_spend(&mut lb, rb_dup, 100), Err(PulseError::DuplicateSpendRecord));
        let rb_low = IslandSpendRecord::sign(parent.envelope_id, lb.lease.lease_id, sb_dup_n, LeU128::from_u64(10), 1, &s_sk).unwrap();
        assert_eq!(island_ok.apply_island_spend(&mut lb, rb_low, 100), Err(PulseError::InvalidStreamSequence));
        assert_eq!(wan.merge_from(&island_ok, &mut lb, &parent).unwrap().total_spent_units, LeU128::from_u64(350));
        assert_eq!(wan.merge_from(&island_ok, &mut lb, &parent), Err(PulseError::LeaseAlreadyReconciledOrInactive));
        let mut lb2 = split_envelope_into_islands(&parent, [3; 32], 0x0E03, LeU128::from_u64(200), s_dig, [4; 32], 0x0E04, LeU128::from_u64(200), s_dig, 400).unwrap().1;
        let rb_fork = IslandSpendRecord::sign(parent.envelope_id, lb2.lease.lease_id, sb_fork, LeU128::from_u64(50), 3, &s_sk).unwrap();
        island_bad.apply_island_spend(&mut lb2, rb_fork, 100).unwrap();
        assert_eq!(wan.merge_from(&island_bad, &mut lb2, &parent), Err(PulseError::ConflictingIslandDoubleSpend { recovered_slash_key: Some(slash) }));
        let mut lb_mismatch = lb2; lb_mismatch.expected_spender_vk_digest = spender_vk_digest(&[0x77; 32]);
        assert_eq!(wan.merge_from(&island_bad, &mut lb_mismatch, &parent), Err(PulseError::InvalidSpendSignature));
    }
}
