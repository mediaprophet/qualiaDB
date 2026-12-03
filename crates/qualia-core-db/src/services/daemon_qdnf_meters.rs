//! Native `:4242` QDNF Peer/Session Runtime, 5 Orthogonal Usage Meters,
//! `.q42j` ResourceAccount Persistence, and Permissive Commons `WebizenSentinel` Gate.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#![cfg(not(target_arch = "wasm32"))]

use axum::{extract::State, http::{HeaderMap, StatusCode}, response::{IntoResponse, Response}, routing::{get, post}, Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::net::{IpAddr, Ipv4Addr};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::crypto::network::digest::sha384;
use crate::identity::anvil_policy::{facts_from_profile, load_node_profile, node_profile_path_in_storage};
use crate::identity::key_vault::{KeyRole, KeyVault, SubgraphLayer};
use crate::net::nym_adapter::NymConfig;
use crate::net::qdnf::{
    authority::{ContactState, ObservationQuality, PolicyOutcome},
    bearer::nym::{NYM_ENVELOPE_VERSION, NYM_SPHINX_MTU},
    economics::{classify::{employment_bills_personal, recovery_for_class, ActingClass}, meters::{meter_admits_service, MeterKind, MeterReading}},
    errors::QdnfError,
    session::policy::gate_channel,
    types::{ObservedLocator, ScopeEpoch},
};
use crate::p2p::{social_qdnf::{carrier_is_wireguard, native_independent, uses_libp2p, SOCIAL_QDNF_MTU}, social_webnet::SocialWebNet, wireguard_userspace::{generate_keypair, WgKeypair}};
use crate::q42::journal::{JournalApplicationProfile, JournalHeader, JournalTransaction, Q42Journal, Q42J_HEADER_SIZE};
use crate::services::webtorrent_seeder;
use crate::{evaluate_permissive_runtime_gate, q_hash, NQuin, PermissiveRoutingLane, MASK_AUTHENTICATED_NATURAL_PERSON, MASK_BILATERAL_IDENTITY_LOCKED, MASK_COMMERCIAL_BILLABLE_GATE, MASK_WORK_OBLIGATION_SATISFIED};

pub const OP_RESOURCE_METER: u8 = 0x59;
pub const OP_COMMONS_SENTINEL_RECEIPT: u8 = 0x5A;
const INLINE_TAG_INTEGER: u64 = 0b001u64 << 60;
const SLG_ARENA_BYTES: usize = 42 * 1024 * 1024;
pub const RESOURCE_METERS_REL_PATH: &str = "commons/resource_meters.q42j";
pub const DEFAULT_PAIR_TTL_SECS: u64 = 3600;
pub const MAX_PAIR_TTL_SECS: u64 = 86_400;

const ALLOWED_PROD_ORIGINS: &[&str] = &[
    "https://webizen.au", "https://www.webizen.au", "https://poet.webizen.au",
    "https://galaxy.webizen.au", "https://civics.au", "https://dev.civics.au", "https://mediaprophet.github.io",
];
const ALLOWED_DEV_ORIGINS: &[&str] = &[
    "http://127.0.0.1:8800", "http://localhost:8800", "http://127.0.0.1:8787", "http://localhost:8787",
    "http://127.0.0.1:8080", "http://localhost:8080", "http://127.0.0.1:5173", "http://localhost:5173",
];
const ALLOWED_QAP_PREFIXES: &[&str] = &["qap://", "webizen-os-shell://", "app://qualia/"];
pub const ALL_METER_KINDS: [MeterKind; 5] = [MeterKind::EnergyJoules, MeterKind::TimeSeconds, MeterKind::TypedCompute, MeterKind::ByteTime, MeterKind::NetBytes];
const METER_NAMES: [&str; 5] = ["energy_joules", "time_seconds", "typed_compute", "byte_time", "net_bytes"];
const METER_IRIS: [&str; 5] = [
    "https://ns.webcivics.net/economics#EnergyJoules", "https://ns.webcivics.net/economics#TimeSeconds",
    "https://ns.webcivics.net/economics#TypedCompute", "https://ns.webcivics.net/economics#ByteTime", "https://ns.webcivics.net/economics#NetBytes",
];
const QUALITIES: [ObservationQuality; 3] = [ObservationQuality::Measured, ObservationQuality::Estimated, ObservationQuality::Unknown];
const QUALITY_NAMES: [&str; 3] = ["measured", "estimated", "unknown"];

#[inline] pub const fn meter_kind_index(k: MeterKind) -> usize { (k as usize).saturating_sub(1) }
#[inline] pub const fn meter_kind_name(k: MeterKind) -> &'static str { METER_NAMES[meter_kind_index(k)] }
#[inline] pub const fn meter_kind_iri(k: MeterKind) -> &'static str { METER_IRIS[meter_kind_index(k)] }
#[inline] pub const fn quality_name(q: ObservationQuality) -> &'static str { QUALITY_NAMES[(q as usize).saturating_sub(1)] }
fn unix_now_secs() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

pub fn parse_meter_kind(s: &str) -> Option<MeterKind> {
    match s.trim().to_ascii_lowercase().as_str() {
        "energy_joules" | "energyjoules" | "joules" => Some(MeterKind::EnergyJoules), "time_seconds" | "timeseconds" | "seconds" => Some(MeterKind::TimeSeconds),
        "typed_compute" | "typedcompute" | "compute" => Some(MeterKind::TypedCompute), "byte_time" | "bytetime" => Some(MeterKind::ByteTime), "net_bytes" | "netbytes" => Some(MeterKind::NetBytes), _ => None,
    }
}
pub fn parse_quality(s: &str) -> Option<ObservationQuality> { match s.trim().to_ascii_lowercase().as_str() { "measured" => Some(ObservationQuality::Measured), "estimated" => Some(ObservationQuality::Estimated), "unknown" => Some(ObservationQuality::Unknown), _ => None } }
pub fn parse_acting_class(s: &str) -> Option<ActingClass> { match s.trim().to_ascii_lowercase().as_str() { "personal" | "natural_person" => Some(ActingClass::Personal), "corporate" | "legal_person" => Some(ActingClass::Corporate), "humanitarian" => Some(ActingClass::Humanitarian), _ => None } }
pub fn parse_routing_lane(s: &str) -> Option<PermissiveRoutingLane> {
    match s.trim().to_ascii_lowercase().as_str() {
        "passthrough" | "passthrough_standard" => Some(PermissiveRoutingLane::PassthroughStandard), "permissive_commons" | "enforce_permissive_commons" => Some(PermissiveRoutingLane::EnforcePermissiveCommons),
        "bilateral" | "bilateral_micro_commons" | "enforce_bilateral_micro_commons" => Some(PermissiveRoutingLane::EnforceBilateralMicroCommons), "spatiotemporal" | "spatiotemporal_ambiguous" => Some(PermissiveRoutingLane::SpatiotemporalAmbiguous), _ => None,
    }
}

#[inline]
const fn div_round_bankers_u128(n: u128, d: u128) -> u128 {
    let (q, twice_r) = (n / d, (n % d) * 2);
    if twice_r > d || (twice_r == d && (q & 1) == 1) { q + 1 } else { q }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeterSlot { pub reading: MeterReading, pub observed: bool, pub session_milli_units: u64 }

#[derive(Debug, Clone)]
pub struct OrthogonalMeterLedger {
    pub slots: [MeterSlot; 5],
    pub unknown_rejected_count: u64,
    pub lamport_clock: u32,
    pub checkpoint_count: u64,
    pub local_did_hash: u64,
}

impl OrthogonalMeterLedger {
    pub fn new_unobserved(local_did_hash: u64) -> Self {
        let slots = ALL_METER_KINDS.map(|kind| MeterSlot { reading: MeterReading { kind, milli_units: 0, quality: ObservationQuality::Unknown }, observed: false, session_milli_units: 0 });
        Self { slots, unknown_rejected_count: 0, lamport_clock: 1, checkpoint_count: 0, local_did_hash }
    }

    pub fn new_boot(local_did_hash: u64) -> Self {
        let mut ledger = Self::new_unobserved(local_did_hash);
        for (kind, val) in [(MeterKind::TimeSeconds, 1), (MeterKind::TypedCompute, 1), (MeterKind::ByteTime, 0), (MeterKind::NetBytes, 0)] {
            let _ = ledger.record(MeterReading { kind, milli_units: val, quality: ObservationQuality::Measured });
        }
        ledger
    }

    pub fn slot(&self, kind: MeterKind) -> MeterSlot { self.slots[meter_kind_index(kind)] }

    /// Records one meter observation without collapsing kinds. `Unknown` fails closed (`Incomplete`).
    pub fn record(&mut self, reading: MeterReading) -> Result<MeterSlot, QdnfError> {
        if let Err(err) = meter_admits_service(reading) {
            self.unknown_rejected_count = self.unknown_rejected_count.saturating_add(1);
            return Err(err);
        }
        let slot = &mut self.slots[meter_kind_index(reading.kind)];
        slot.reading = if slot.observed { slot.reading.add(reading)? } else { slot.observed = true; reading };
        slot.session_milli_units = slot.session_milli_units.checked_add(reading.milli_units).ok_or(QdnfError::Range)?;
        self.lamport_clock = self.lamport_clock.wrapping_add(1).max(1);
        Ok(*slot)
    }

    pub fn encode_meter_quin(&self, kind: MeterKind, context_hash: u64, lane: PermissiveRoutingLane) -> NQuin {
        let slot = self.slot(kind);
        let subject = q_hash("urn:qualia:resource-account:local");
        let predicate = ((q_hash(meter_kind_iri(kind)) << 8) & !(1u64 << 63)) | (OP_RESOURCE_METER as u64);
        let object = INLINE_TAG_INTEGER | (slot.reading.milli_units & 0x0FFF_FFFF_FFFF_FFFF);
        let context = context_hash & 0x00FF_FFFF_FFFF_FFFF;
        let flags = ((slot.reading.quality as u64 & 0x0F) << 52) | ((kind as u64 & 0x0F) << 48) | ((slot.observed as u64) << 47);
        let metadata = ((lane as u64) << 61) | flags | (self.lamport_clock as u64);
        NQuin { subject, predicate, object, context, metadata, parity: NQuin::calculate_parity(subject, predicate, object, context, metadata) }
    }

    pub fn decode_meter_quin(q: &NQuin) -> Option<(MeterKind, MeterReading, bool, u32)> {
        if !q.verify_ecc_parity() || (q.predicate & 0xFF) as u8 != OP_RESOURCE_METER { return None; }
        let kind = ALL_METER_KINDS.get((((q.metadata >> 48) & 0x0F) as usize).checked_sub(1)?).copied()?;
        let quality = QUALITIES.get((((q.metadata >> 52) & 0x0F) as usize).checked_sub(1)?).copied()?;
        Some((kind, MeterReading { kind, milli_units: q.object & 0x0FFF_FFFF_FFFF_FFFF, quality }, ((q.metadata >> 47) & 1) != 0, q.extract_lamport_clock()))
    }

    pub fn flush_checkpoint_q42j(&mut self, storage_path: &str) -> Result<String, String> {
        let path = Path::new(storage_path).join(RESOURCE_METERS_REL_PATH);
        if let Some(p) = path.parent() { std::fs::create_dir_all(p).map_err(|e| format!("create commons dir: {e}"))?; }
        let mut journal = if path.metadata().map(|m| m.len() >= Q42J_HEADER_SIZE as u64).unwrap_or(false) {
            Q42Journal::open_any(std::fs::OpenOptions::new().read(true).write(true).open(&path).map_err(|e| format!("open q42j: {e}"))?)
        } else {
            let mut base32 = [0u8; 32];
            base32.copy_from_slice(&sha384(b"qualia:commons:resource-meters:v1").0[..32]);
            let hdr = JournalHeader::new(JournalApplicationProfile::CivicCommons, q_hash("urn:qualia:commons:resource-meters"), base32, 0);
            Q42Journal::create(std::fs::OpenOptions::new().create(true).truncate(true).read(true).write(true).open(&path).map_err(|e| format!("create q42j: {e}"))?, hdr)
        }.map_err(|e| format!("init q42j: {e}"))?;
        let tx_id = (self.checkpoint_count as u32).saturating_add(1);
        let mut tx = JournalTransaction::new(tx_id, self.lamport_clock as u64, q_hash("qdnf:meter-checkpoint"), self.local_did_hash);
        if self.checkpoint_count == 0 {
            for k in ALL_METER_KINDS { tx.bind_lexicon(q_hash(meter_kind_iri(k)), meter_kind_iri(k).to_string()); }
        }
        let ctx = q_hash("urn:qualia:commons:resource-meters");
        for k in ALL_METER_KINDS { tx.add_quin(self.encode_meter_quin(k, ctx, PermissiveRoutingLane::EnforcePermissiveCommons)); }
        let snap: Vec<(&str, u64, &str, bool)> = ALL_METER_KINDS.iter().map(|&k| { let s = self.slot(k); (meter_kind_name(k), s.reading.milli_units, quality_name(s.reading.quality), s.observed) }).collect();
        let mut cbor_buf = Vec::new();
        ciborium::into_writer(&snap, &mut cbor_buf).map_err(|e| format!("cbor encode: {e}"))?;
        let digest = sha384(&cbor_buf);
        tx.receipt_digest.copy_from_slice(&digest.0[..32]);
        journal.append_transaction(&tx).map_err(|e| format!("append q42j: {e}"))?;
        self.checkpoint_count = self.checkpoint_count.saturating_add(1);
        Ok(hex::encode(digest.0))
    }

    pub fn load_from_q42j(storage_path: &str, local_did_hash: u64) -> Result<Self, String> {
        let path = Path::new(storage_path).join(RESOURCE_METERS_REL_PATH);
        let file = std::fs::OpenOptions::new().read(true).write(true).open(&path).map_err(|e| format!("open q42j: {e}"))?;
        let mut journal = Q42Journal::open_any(file).map_err(|e| format!("open q42j: {e}"))?;
        let mut ledger = Self::new_unobserved(local_did_hash);
        for tx in journal.recover_transactions().map_err(|e| format!("recover q42j: {e}"))? {
            ledger.checkpoint_count = ledger.checkpoint_count.saturating_add(1);
            for q in &tx.adds {
                if let Some((kind, reading, observed, clk)) = Self::decode_meter_quin(q) {
                    ledger.slots[meter_kind_index(kind)] = MeterSlot { reading, observed, session_milli_units: 0 };
                    ledger.lamport_clock = ledger.lamport_clock.max(clk);
                }
            }
        }
        Ok(ledger)
    }

    pub fn to_json(&self) -> serde_json::Value {
        let meters: Vec<serde_json::Value> = ALL_METER_KINDS.iter().map(|&kind| {
            let s = self.slot(kind);
            json!({ "kind": meter_kind_name(kind), "iri": meter_kind_iri(kind), "milli_units": s.reading.milli_units, "session_milli_units": s.session_milli_units, "quality": quality_name(s.reading.quality), "observed": s.observed, "admits_service": meter_admits_service(s.reading).is_ok() })
        }).collect();
        json!({ "orthogonal_meters": meters, "unknown_rejected_count": self.unknown_rejected_count, "lamport_clock": self.lamport_clock, "checkpoint_count": self.checkpoint_count, "q42j_rel_path": RESOURCE_METERS_REL_PATH })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CommonsQuoteInput {
    pub lane: PermissiveRoutingLane, pub acting_class: ActingClass, pub authenticated_natural_person: bool,
    pub bilateral_locked: bool, pub work_obligation_fulfilled: bool, pub remaining_pool_units: u64,
    pub quote_units: u64, pub operating_bps: u32, pub fee_bps: u32, pub contact_state: ContactState,
}
impl Default for CommonsQuoteInput {
    fn default() -> Self { Self { lane: PermissiveRoutingLane::EnforcePermissiveCommons, acting_class: ActingClass::Personal, authenticated_natural_person: true, bilateral_locked: false, work_obligation_fulfilled: false, remaining_pool_units: 0, quote_units: 0, operating_bps: 1000, fee_bps: 500, contact_state: ContactState::Active } }
}

#[derive(Clone, Copy, Debug)]
pub struct CommonsQuoteResult {
    pub admitted: bool, pub lane_code: u8, pub acting_class: &'static str, pub recovery_due_units: u64,
    pub operating_units: u64, pub fee_units: u64, pub remaining_after_quote_units: u64, pub receipt_quin: NQuin,
}

pub fn evaluate_commons_sentinel(input: &CommonsQuoteInput, lamport: u32) -> Result<CommonsQuoteResult, QdnfError> {
    if input.operating_bps.saturating_add(input.fee_bps) > 10_000 { return Err(QdnfError::Range); }
    gate_channel(PolicyOutcome::Allow, true, input.contact_state)?;
    let mut entry_mask = if input.bilateral_locked || matches!(input.lane, PermissiveRoutingLane::EnforceBilateralMicroCommons) { MASK_BILATERAL_IDENTITY_LOCKED } else { 0 };
    let mut agent_flags = if input.authenticated_natural_person { MASK_AUTHENTICATED_NATURAL_PERSON } else { 0 };
    if input.work_obligation_fulfilled { entry_mask |= MASK_WORK_OBLIGATION_SATISFIED; }
    let recoverable = recovery_for_class(input.acting_class, input.work_obligation_fulfilled, input.remaining_pool_units);
    let recovery_due = input.quote_units.min(recoverable);
    if matches!(input.acting_class, ActingClass::Corporate) && !input.work_obligation_fulfilled && recovery_due == 0 && input.quote_units > 0 {
        entry_mask |= MASK_COMMERCIAL_BILLABLE_GATE;
        agent_flags |= MASK_COMMERCIAL_BILLABLE_GATE;
    }
    let admitted = evaluate_permissive_runtime_gate(entry_mask, agent_flags);
    let _ = employment_bills_personal();
    let operating_units = div_round_bankers_u128((recovery_due as u128) * (input.operating_bps as u128), 10_000) as u64;
    let fee_units = div_round_bankers_u128((recovery_due as u128) * (input.fee_bps as u128), 10_000) as u64;
    let subj = q_hash("urn:qualia:sentinel:permissive-commons");
    let pred = ((q_hash("https://ns.webcivics.net/permissive-commons/recoveryQuote") << 8) & !(1u64 << 63)) | (OP_COMMONS_SENTINEL_RECEIPT as u64);
    let obj = INLINE_TAG_INTEGER | (recovery_due & 0x0FFF_FFFF_FFFF_FFFF);
    let ctx = q_hash("urn:qualia:commons:sentinel");
    let meta = ((input.lane as u64) << 61) | ((admitted as u64) << 40) | (lamport as u64);
    Ok(CommonsQuoteResult {
        admitted, lane_code: input.lane as u8,
        acting_class: match input.acting_class { ActingClass::Personal => "personal", ActingClass::Corporate => "corporate", ActingClass::Humanitarian => "humanitarian" },
        recovery_due_units: recovery_due, operating_units, fee_units,
        remaining_after_quote_units: input.remaining_pool_units.saturating_sub(recovery_due),
        receipt_quin: NQuin { subject: subj, predicate: pred, object: obj, context: ctx, metadata: meta, parity: NQuin::calculate_parity(subj, pred, obj, ctx, meta) },
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairingOriginGrant { pub origin_class: &'static str, pub audience: String }

pub fn validate_pairing_caller(origin: Option<&str>, caller_kind: Option<&str>, qap_id: Option<&str>, dev: bool) -> Result<PairingOriginGrant, &'static str> {
    if let Some(raw) = origin.map(str::trim).filter(|s| !s.is_empty()) {
        let norm = raw.trim_end_matches('/').to_ascii_lowercase();
        if ALLOWED_PROD_ORIGINS.contains(&norm.as_str()) { return Ok(PairingOriginGrant { origin_class: "official_web_hub", audience: norm }); }
        if dev && ALLOWED_DEV_ORIGINS.contains(&norm.as_str()) { return Ok(PairingOriginGrant { origin_class: "dev_loopback", audience: norm }); }
        if ALLOWED_QAP_PREFIXES.iter().any(|p| norm.starts_with(p)) && !norm.contains("..") { return Ok(PairingOriginGrant { origin_class: "native_qap", audience: norm }); }
        return Err("untrusted origin denied for :4242 pairing");
    }
    if caller_kind.is_some_and(|k| k.eq_ignore_ascii_case("native_qap")) {
        if let Some(id) = qap_id.map(str::trim).filter(|s| !s.is_empty() && !s.contains("..")) {
            if ALLOWED_QAP_PREFIXES.iter().any(|p| id.starts_with(p)) || id.starts_with("did:q42:") || id.starts_with("did:qi:") || id.ends_with(".qap") {
                return Ok(PairingOriginGrant { origin_class: "native_qap", audience: id.to_string() });
            }
        }
    }
    Err("pairing requires trusted Origin or verified native .qap caller")
}

pub struct NativeQdnfMeterRuntime {
    pub mesh: Mutex<SocialWebNet>, pub wg_public_key_hex: String, pub locator: ObservedLocator, pub scope_epoch: ScopeEpoch,
    pub nym_cfg: NymConfig, pub nym_role: &'static str, pub ledger: Mutex<OrthogonalMeterLedger>,
    pub storage_path: String, pub vault: Arc<Mutex<KeyVault>>, pub dev: bool,
}
static GLOBAL_RUNTIME: OnceLock<Arc<NativeQdnfMeterRuntime>> = OnceLock::new();

impl NativeQdnfMeterRuntime {
    pub fn init(storage_path: String, vault: Arc<Mutex<KeyVault>>, dev: bool) -> Arc<Self> {
        let (wg_keys, did_hash, nym_role) = match vault.lock() {
            Ok(v) => {
                let keys = if v.is_locked() { generate_keypair() } else { WgKeypair::from_secret_bytes(v.derive_key("qdnf:social_webnet:wg_v1").to_bytes()) };
                let did = if v.is_locked() { q_hash("did:q42:local-node") } else { q_hash(&hex::encode(v.public_key_bytes_for_context("qdnf:node"))) };
                let role = KeyRole::parse(&v.agent_request_role(KeyRole::Mixnet).role).map(|r| r.as_str()).unwrap_or("mixnet");
                (keys, did, role)
            }
            Err(_) => (generate_keypair(), q_hash("did:q42:local-node"), KeyRole::Mixnet.as_str()),
        };
        let wg_public_key_hex = wg_keys.public_hex();
        let locator = ObservedLocator::from_slice(&wg_keys.public_bytes()).unwrap_or(ObservedLocator::EMPTY);
        let mesh = SocialWebNet::new(wg_keys, IpAddr::V4(Ipv4Addr::LOCALHOST), Some(Duration::from_millis(25)));
        let ledger = OrthogonalMeterLedger::load_from_q42j(&storage_path, did_hash).unwrap_or_else(|_| OrthogonalMeterLedger::new_boot(did_hash));
        Arc::new(Self { mesh: Mutex::new(mesh), wg_public_key_hex, locator, scope_epoch: ScopeEpoch { scope: q_hash("urn:qualia:qdnf:local-scope"), epoch: 1 }, nym_cfg: NymConfig::default(), nym_role, ledger: Mutex::new(ledger), storage_path, vault, dev })
    }

    pub fn status_json(&self) -> serde_json::Value {
        let peers = self.mesh.lock().map(|m| m.peers().len()).unwrap_or(0);
        let qcdn = webtorrent_seeder::telemetry();
        let meters = self.ledger.lock().map(|l| l.to_json()).unwrap_or_else(|_| json!({}));
        let anvil = match load_node_profile(&node_profile_path_in_storage(Path::new(&self.storage_path))) {
            Ok(p) => { let f = facts_from_profile(&p, false); json!({ "runtime_tier": "native-host", "wasm_bypassed": true, "anvil_profile_present": true, "iommu_present": f.iommu_present, "attestation_tier": f.attestation_tier, "supports_attested_vault": f.profile_supports_attestation() }) }
            Err(_) => json!({ "runtime_tier": "native-host", "wasm_bypassed": true, "anvil_profile_present": false }),
        };
        json!({
            "qdnf_active": true, "meters_active": true, "permissive_commons_sentinel_active": true, "wasm_bypassed": true,
            "social_webnet": { "wg_public_key_hex": self.wg_public_key_hex, "locator_hex": hex::encode(self.locator.as_slice()), "carrier_wireguard": carrier_is_wireguard(), "libp2p_used": uses_libp2p(), "native_independent": native_independent(), "mtu": SOCIAL_QDNF_MTU, "active_peers": peers, "scope": self.scope_epoch.scope, "epoch": self.scope_epoch.epoch },
            "nym_readiness": { "profile": "nym-mixnet-transition-v1", "status": "configured_standby", "network": self.nym_cfg.active_network, "proxy_port": self.nym_cfg.mixnet_proxy_port, "key_role": self.nym_role, "sphinx_mtu": NYM_SPHINX_MTU, "envelope_version": NYM_ENVELOPE_VERSION },
            "qcdn_readiness": { "active_seeds": qcdn.seeders, "metered_mode": qcdn.metered_mode, "global_bandwidth_kbps": qcdn.global_bandwidth_kbps, "uploaded_session_kb": qcdn.uploaded_session_kb },
            "sentinel": { "active": true, "slg_arena_bytes": SLG_ARENA_BYTES, "lanes": ["PassthroughStandard", "EnforcePermissiveCommons", "EnforceBilateralMicroCommons", "SpatiotemporalAmbiguous"] },
            "anvil": anvil, "meters": meters,
        })
    }
}

pub fn boot_native_qdnf_runtime(storage_path: &str, vault: &Arc<Mutex<KeyVault>>, dev: bool) -> Arc<NativeQdnfMeterRuntime> {
    let rt = GLOBAL_RUNTIME.get_or_init(|| NativeQdnfMeterRuntime::init(storage_path.to_string(), vault.clone(), dev)).clone();
    println!("[QDNF] SocialWebNet WG {}.. (MTU={}, epoch={}, Nym={}/standby, Q-CDN seeds={})", &rt.wg_public_key_hex[..12.min(rt.wg_public_key_hex.len())], SOCIAL_QDNF_MTU, rt.scope_epoch.epoch, rt.nym_cfg.active_network, webtorrent_seeder::telemetry().seeders);
    rt
}
pub fn spawn_meter_checkpoint_loop(runtime: Arc<NativeQdnfMeterRuntime>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        interval.tick().await;
        loop {
            interval.tick().await;
            let bytes = Path::new(&runtime.storage_path).join(RESOURCE_METERS_REL_PATH).metadata().map(|m| m.len()).unwrap_or(0);
            if let Ok(mut ledger) = runtime.ledger.lock() {
                let _ = ledger.record(MeterReading { kind: MeterKind::TimeSeconds, milli_units: 60_000, quality: ObservationQuality::Measured });
                if bytes > 0 { let _ = ledger.record(MeterReading { kind: MeterKind::ByteTime, milli_units: bytes.saturating_mul(60), quality: ObservationQuality::Estimated }); }
                let _ = ledger.flush_checkpoint_q42j(&runtime.storage_path);
            }
        }
    });
}
pub fn health_summary_json() -> serde_json::Value {
    let mut base = json!({ "qdnf_active": true, "meters_active": true, "permissive_commons_sentinel_active": true, "wasm_bypassed": true });
    if let Some(rt) = GLOBAL_RUNTIME.get() { base["wg_public_key_hex"] = json!(rt.wg_public_key_hex); base["scope_epoch"] = json!(rt.scope_epoch.epoch); }
    base
}
pub fn record_global_request_meters(compute_milli: u64, net_bytes: u64) {
    if let Some(rt) = GLOBAL_RUNTIME.get() {
        if let Ok(mut l) = rt.ledger.lock() {
            if compute_milli > 0 { let _ = l.record(MeterReading { kind: MeterKind::TypedCompute, milli_units: compute_milli, quality: ObservationQuality::Measured }); }
            if net_bytes > 0 { let _ = l.record(MeterReading { kind: MeterKind::NetBytes, milli_units: net_bytes, quality: ObservationQuality::Measured }); }
        }
    }
}

#[derive(Deserialize, Default)] #[serde(default)]
pub struct PairSessionRequest { pub origin: Option<String>, pub caller_kind: Option<String>, pub qap_id: Option<String>, pub ttl_secs: Option<u64> }
#[derive(Deserialize, Default)] #[serde(default)]
pub struct MeterEventRequest {
    pub kind: String, pub milli_units: u64, pub quality: String, pub acting_class: Option<String>, pub lane: Option<String>,
    pub authenticated_natural_person: bool, pub bilateral_locked: bool, pub work_obligation_fulfilled: bool,
    pub remaining_pool_units: u64, pub quote_units: u64, pub persist: bool,
}

fn err_resp(status: StatusCode, code: &str, msg: &str) -> Response { (status, Json(json!({ "error": code, "message": msg }))).into_response() }
async fn qdnf_status_handler(State(rt): State<Arc<NativeQdnfMeterRuntime>>) -> impl IntoResponse { (StatusCode::OK, Json(rt.status_json())) }
async fn qdnf_meters_handler(State(rt): State<Arc<NativeQdnfMeterRuntime>>) -> impl IntoResponse { (StatusCode::OK, Json(rt.ledger.lock().map(|l| l.to_json()).unwrap_or_else(|_| json!({ "error": "ledger_locked" })))) }

async fn qdnf_pair_session_handler(State(rt): State<Arc<NativeQdnfMeterRuntime>>, headers: HeaderMap, Json(req): Json<PairSessionRequest>) -> Response {
    let hdr_origin = headers.get("origin").and_then(|v| v.to_str().ok()).map(str::to_string);
    let Ok(grant) = validate_pairing_caller(hdr_origin.as_deref().or(req.origin.as_deref()), req.caller_kind.as_deref(), req.qap_id.as_deref(), rt.dev) else {
        return err_resp(StatusCode::FORBIDDEN, "pairing_denied", "untrusted origin or unverified .qap caller");
    };
    let expires = unix_now_secs().saturating_add(req.ttl_secs.unwrap_or(DEFAULT_PAIR_TTL_SECS).clamp(60, MAX_PAIR_TTL_SECS));
    let nonce = hex::encode(&sha384(format!("{}:{}", grant.audience, expires).as_bytes()).0[..12]);
    let token = {
        let Ok(vault) = rt.vault.lock() else { return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "vault_unavailable", "KeyVault lock poisoned"); };
        if vault.is_locked() { return err_resp(StatusCode::LOCKED, "vault_locked", "KeyVault is locked"); }
        let caps = vec!["qdnf:status".into(), "qdnf:meters".into(), "qdnf:meter-event".into()];
        match vault.issue_qapp_token("did:q42:pair-client", &grant.audience, expires, &nonce, caps, SubgraphLayer::Public) {
            Ok(t) => t, Err(e) => return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "token_issue_failed", &e),
        }
    };
    if let Ok(mut ledger) = rt.ledger.lock() { let _ = ledger.record(MeterReading { kind: MeterKind::TypedCompute, milli_units: 1, quality: ObservationQuality::Measured }); }
    (StatusCode::OK, Json(json!({ "paired": true, "origin_class": grant.origin_class, "audience": grant.audience, "expires_unix": expires, "token": token, "wg_public_key_hex": rt.wg_public_key_hex, "wasm_bypassed": true }))).into_response()
}

async fn qdnf_meter_event_handler(State(rt): State<Arc<NativeQdnfMeterRuntime>>, headers: HeaderMap, Json(req): Json<MeterEventRequest>) -> Response {
    let hdr_origin = headers.get("origin").and_then(|v| v.to_str().ok());
    if hdr_origin.is_some_and(|o| validate_pairing_caller(Some(o), None, None, rt.dev).is_err()) { return err_resp(StatusCode::FORBIDDEN, "origin_denied", "untrusted origin"); }
    if !rt.dev {
        let tok = headers.get("x-qualia-token").and_then(|v| v.to_str().ok()).unwrap_or("");
        let caller = validate_pairing_caller(hdr_origin, Some("native_qap"), headers.get("x-qualia-qap-id").and_then(|v| v.to_str().ok()), false);
        let ok = !tok.is_empty() && rt.vault.lock().ok().is_some_and(|v| !v.is_locked() && (caller.as_ref().is_ok_and(|g| v.verify_qapp_token(tok, &g.audience).is_ok()) || v.verify_qapp_token(tok, "localhost").is_ok()));
        if !ok { return err_resp(StatusCode::UNAUTHORIZED, "unauthorized", "missing or invalid scoped pairing token"); }
    }
    let (Some(kind), Some(quality), Some(acting_class), Some(lane)) = (parse_meter_kind(&req.kind), parse_quality(&req.quality), parse_acting_class(req.acting_class.as_deref().unwrap_or("personal")), parse_routing_lane(req.lane.as_deref().unwrap_or("permissive_commons"))) else {
        return err_resp(StatusCode::BAD_REQUEST, "invalid_meter_request", "invalid kind, quality, acting_class, or lane");
    };
    let (slot, clock, ckpt) = {
        let Ok(mut ledger) = rt.ledger.lock() else { return err_resp(StatusCode::INTERNAL_SERVER_ERROR, "ledger_locked", "meter ledger unavailable"); };
        if let Err(e) = ledger.record(MeterReading { kind, milli_units: req.milli_units, quality }) { return err_resp(StatusCode::UNPROCESSABLE_ENTITY, "incomplete_observation", &format!("{e}: Unknown quality is not zero")); }
        (ledger.slot(kind), ledger.lamport_clock, if req.persist { ledger.flush_checkpoint_q42j(&rt.storage_path).ok() } else { None })
    };
    let quote = match evaluate_commons_sentinel(&CommonsQuoteInput {
        lane, acting_class, authenticated_natural_person: req.authenticated_natural_person, bilateral_locked: req.bilateral_locked,
        work_obligation_fulfilled: req.work_obligation_fulfilled, remaining_pool_units: req.remaining_pool_units, quote_units: req.quote_units, operating_bps: 1000, fee_bps: 500, contact_state: ContactState::Active,
    }, clock) { Ok(q) => q, Err(e) => return err_resp(StatusCode::FORBIDDEN, "sentinel_denied", &e.to_string()) };
    let q = quote.receipt_quin;
    (StatusCode::OK, Json(json!({
        "kind": meter_kind_name(kind), "milli_units": slot.reading.milli_units, "session_milli_units": slot.session_milli_units, "quality": quality_name(slot.reading.quality), "checkpoint_digest": ckpt,
        "sentinel_quote": { "admitted": quote.admitted, "lane": quote.lane_code, "acting_class": quote.acting_class, "recovery_due_units": quote.recovery_due_units, "operating_units": quote.operating_units, "fee_units": quote.fee_units, "remaining_after_quote_units": quote.remaining_after_quote_units },
        "receipt_quin": { "subject": q.subject, "predicate": q.predicate, "object": q.object, "context": q.context, "metadata": q.metadata, "parity": q.parity, "parity_valid": q.verify_ecc_parity() }
    }))).into_response()
}

/// Axum sub-router mounted on `:4242` exposing `/qdnf/status`, `/qdnf/pair-session`, `/qdnf/meters`, and `/qdnf/meter-event`.
pub fn qdnf_meters_router(storage_path: String, vault: Arc<Mutex<KeyVault>>, dev: bool) -> Router {
    let rt = match GLOBAL_RUNTIME.get() { Some(e) if e.storage_path == storage_path && e.dev == dev => e.clone(), _ => NativeQdnfMeterRuntime::init(storage_path, vault, dev) };
    Router::new().route("/qdnf/status", get(qdnf_status_handler)).route("/qdnf/pair-session", post(qdnf_pair_session_handler)).route("/qdnf/meters", get(qdnf_meters_handler)).route("/qdnf/meter-event", post(qdnf_meter_event_handler)).with_state(rt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_meters_are_independent_and_unknown_is_rejected() {
        let mut ledger = OrthogonalMeterLedger::new_unobserved(q_hash("did:q42:test"));
        assert_eq!(ledger.record(MeterReading { kind: MeterKind::EnergyJoules, milli_units: 0, quality: ObservationQuality::Unknown }), Err(QdnfError::Incomplete));
        assert_eq!(ledger.unknown_rejected_count, 1);
        assert!(!ledger.slot(MeterKind::EnergyJoules).observed);
        ledger.record(MeterReading { kind: MeterKind::EnergyJoules, milli_units: 500, quality: ObservationQuality::Measured }).unwrap();
        ledger.record(MeterReading { kind: MeterKind::NetBytes, milli_units: 4096, quality: ObservationQuality::Estimated }).unwrap();
        assert_eq!((ledger.slot(MeterKind::EnergyJoules).reading.milli_units, ledger.slot(MeterKind::NetBytes).reading.milli_units), (500, 4096));
        assert!(!ledger.slot(MeterKind::TimeSeconds).observed && !ledger.slot(MeterKind::TypedCompute).observed && !ledger.slot(MeterKind::ByteTime).observed);
        assert_eq!(ledger.slot(MeterKind::EnergyJoules).reading.add(ledger.slot(MeterKind::NetBytes).reading), Err(QdnfError::Malformed));
    }

    #[test]
    fn q42j_meter_checkpoint_persists_and_roundtrips_in_tempdir() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let root = dir.path().to_string_lossy().to_string();
        let did = q_hash("did:q42:roundtrip");
        let mut ledger = OrthogonalMeterLedger::new_unobserved(did);
        for (i, &kind) in ALL_METER_KINDS.iter().enumerate() { ledger.record(MeterReading { kind, milli_units: (i as u64 + 1) * 100, quality: ObservationQuality::Measured }).unwrap(); }
        assert_eq!(ledger.flush_checkpoint_q42j(&root).expect("flush").len(), 96);
        let reloaded = OrthogonalMeterLedger::load_from_q42j(&root, did).expect("reload");
        for (i, &kind) in ALL_METER_KINDS.iter().enumerate() {
            let s = reloaded.slot(kind);
            assert!(s.observed && s.reading.milli_units == (i as u64 + 1) * 100 && s.reading.quality == ObservationQuality::Measured);
            assert!(reloaded.encode_meter_quin(kind, 1, PermissiveRoutingLane::EnforcePermissiveCommons).verify_ecc_parity());
        }
    }

    #[test]
    fn personal_and_humanitarian_owe_zero_while_corporate_clamps_to_pool() {
        for class in [ActingClass::Personal, ActingClass::Humanitarian] {
            let res = evaluate_commons_sentinel(&CommonsQuoteInput { acting_class: class, remaining_pool_units: 50_000, quote_units: 1_200, ..Default::default() }, 10).unwrap();
            assert!(res.admitted && res.recovery_due_units == 0 && res.operating_units == 0 && res.receipt_quin.verify_ecc_parity());
        }
        let corp = evaluate_commons_sentinel(&CommonsQuoteInput { acting_class: ActingClass::Corporate, authenticated_natural_person: false, remaining_pool_units: 300, quote_units: 1_000, ..Default::default() }, 11).unwrap();
        assert_eq!((corp.recovery_due_units, corp.operating_units, corp.fee_units, corp.remaining_after_quote_units), (300, 30, 15, 0));
        let denied = evaluate_commons_sentinel(&CommonsQuoteInput { lane: PermissiveRoutingLane::EnforceBilateralMicroCommons, acting_class: ActingClass::Corporate, authenticated_natural_person: false, bilateral_locked: true, work_obligation_fulfilled: true, ..Default::default() }, 12).unwrap();
        assert!(!denied.admitted);
    }

    #[tokio::test]
    async fn scoped_origin_pairing_allows_trusted_and_denies_untrusted() {
        assert!(validate_pairing_caller(Some("https://webizen.au"), None, None, false).is_ok());
        assert!(validate_pairing_caller(Some("http://127.0.0.1:8800"), None, None, true).is_ok());
        assert!(validate_pairing_caller(Some("http://127.0.0.1:8800"), None, None, false).is_err());
        assert!(validate_pairing_caller(None, Some("native_qap"), Some("qap://poet.qap"), false).is_ok());
        assert!(validate_pairing_caller(Some("https://evil.example"), None, None, true).is_err());
        assert!(validate_pairing_caller(None, None, None, true).is_err());

        let dir = tempfile::TempDir::new().unwrap();
        let vault = Arc::new(Mutex::new(KeyVault::new()));
        let rt = NativeQdnfMeterRuntime::init(dir.path().to_string_lossy().to_string(), vault.clone(), true);
        let status = rt.status_json();
        assert_eq!((status["wasm_bypassed"].as_bool(), status["qdnf_active"].as_bool()), (Some(true), Some(true)));
        assert_eq!(status["social_webnet"]["wg_public_key_hex"].as_str().unwrap().len(), 64);
        let deny = qdnf_pair_session_handler(State(rt.clone()), HeaderMap::new(), Json(PairSessionRequest { origin: Some("https://evil.example".into()), ..Default::default() })).await;
        assert_eq!(deny.status(), StatusCode::FORBIDDEN);
        let allow = qdnf_pair_session_handler(State(rt.clone()), HeaderMap::new(), Json(PairSessionRequest { origin: Some("https://webizen.au".into()), ttl_secs: Some(600), ..Default::default() })).await;
        assert_eq!(allow.status(), StatusCode::OK);
        let unknown_res = qdnf_meter_event_handler(State(rt.clone()), HeaderMap::new(), Json(MeterEventRequest { kind: "energy_joules".into(), milli_units: 0, quality: "unknown".into(), ..Default::default() })).await;
        assert_eq!(unknown_res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let ok_res = qdnf_meter_event_handler(State(rt), HeaderMap::new(), Json(MeterEventRequest { kind: "typed_compute".into(), milli_units: 25, quality: "measured".into(), acting_class: Some("corporate".into()), remaining_pool_units: 100, quote_units: 250, persist: true, ..Default::default() })).await;
        assert_eq!(ok_res.status(), StatusCode::OK);
        let rt_prod = NativeQdnfMeterRuntime::init(dir.path().to_string_lossy().to_string(), vault, false);
        let unauth = qdnf_meter_event_handler(State(rt_prod), HeaderMap::new(), Json(MeterEventRequest { kind: "net_bytes".into(), milli_units: 64, quality: "measured".into(), ..Default::default() })).await;
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);
    }
}
