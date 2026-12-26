// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Cross-target zero-copy ABI types, cryptographic lengths, domain masks, and split math.

use core::mem::{align_of, offset_of, size_of};

/// Mersenne prime field modulus `M31 = 2^31 - 1`.
pub const M31_PRIME: u32 = 0x7FFF_FFFFu32;

/// Byte stride of a single 48-byte `NQuin` record.
pub const NQUIN_STRIDE_BYTES: usize = 48;

/// Hard 42 MiB zero-heap arena ceiling for `SLG-VM`, SHACL, and crest verification.
pub const SLG_ARENA_MAX_BYTES: usize = 42 * 1024 * 1024;

/// Fixed-point denominator representing 100.00% (`1 bp = 0.01%`).
pub const BASIS_POINTS_ONE_HUNDRED_PCT: u32 = 10_000;

/// NIST FIPS 204 `ML-DSA-65` encoded verifying key length in bytes.
pub const ML_DSA_65_PK_LEN: usize = 1_952;
/// NIST FIPS 204 `ML-DSA-65` encoded signing key length in bytes.
pub const ML_DSA_65_SK_LEN: usize = 4_032;
/// NIST FIPS 204 `ML-DSA-65` encoded signature length in bytes.
pub const ML_DSA_65_SIG_LEN: usize = 3_309;

/// NIST FIPS 203 `ML-KEM-768` encoded encapsulation key length in bytes.
pub const ML_KEM_768_EK_LEN: usize = 1_184;
/// NIST FIPS 203 `ML-KEM-768` encoded decapsulation key length in bytes.
pub const ML_KEM_768_DK_LEN: usize = 2_400;
/// NIST FIPS 203 `ML-KEM-768` ciphertext length in bytes.
pub const ML_KEM_768_CT_LEN: usize = 1_088;
/// NIST FIPS 203 `ML-KEM-768` shared secret length in bytes.
pub const ML_KEM_768_SS_LEN: usize = 32;

/// `ScopedVelocityEnvelope` domain flag for software license metering.
pub const DOMAIN_MASK_SOFTWARE_METERING: u64 = 1 << 0;
/// `ScopedVelocityEnvelope` domain flag for regional mutual credit clearing.
pub const DOMAIN_MASK_MUTUAL_CREDIT: u64 = 1 << 1;
/// `ScopedVelocityEnvelope` domain flag for QDNF packet carriage ticks.
pub const DOMAIN_MASK_CARRIAGE: u64 = 1 << 2;
/// `ScopedVelocityEnvelope` domain flag for CPC/CPM media settlement.
pub const DOMAIN_MASK_CPC_CPM_MEDIA: u64 = 1 << 3;
/// `ScopedVelocityEnvelope` domain flag for non-custodial brokered RFQs.
pub const DOMAIN_MASK_BROKERED_RFQ: u64 = 1 << 4;
/// `ScopedVelocityEnvelope` domain flag for statutory fiscal escrow.
pub const DOMAIN_MASK_FISCAL_ESCROW: u64 = 1 << 5;

/// `PartitionEpochLease` flag marking an active disconnected island sub-quota.
pub const LEASE_FLAG_ISLAND_ACTIVE: u32 = 1 << 0;
/// `PartitionEpochLease` flag marking a lease reconciled back onto WAN consensus.
pub const LEASE_FLAG_RECONCILED_WAN: u32 = 1 << 1;

/// Explicit 8-byte aligned little-endian 128-bit unsigned integer wrapper.
///
/// Guarantees byte-exact `#[repr(C)]` layout parity across `x86_64`, `aarch64`, and `wasm32`.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct LeU128(pub [u8; 16]);

impl LeU128 {
    /// Zero constant.
    pub const ZERO: Self = Self([0u8; 16]);

    /// Constructs a `LeU128` from a `u64` value.
    #[inline]
    pub const fn from_u64(v: u64) -> Self {
        let lo = v.to_le_bytes();
        Self([
            lo[0], lo[1], lo[2], lo[3], lo[4], lo[5], lo[6], lo[7], 0, 0, 0, 0, 0, 0, 0, 0,
        ])
    }

    /// Constructs a `LeU128` from a `u128` value in little-endian byte order.
    #[inline]
    pub const fn from_u128(v: u128) -> Self {
        Self(v.to_le_bytes())
    }

    /// Decodes the little-endian bytes into a native `u128` value.
    #[inline]
    pub const fn to_u128(self) -> u128 {
        u128::from_le_bytes(self.0)
    }

    /// Checked addition returning `None` on overflow.
    #[inline]
    pub const fn checked_add(self, rhs: Self) -> Option<Self> {
        match self.to_u128().checked_add(rhs.to_u128()) {
            Some(v) => Some(Self::from_u128(v)),
            None => None,
        }
    }

    /// Checked subtraction returning `None` on underflow.
    #[inline]
    pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
        match self.to_u128().checked_sub(rhs.to_u128()) {
            Some(v) => Some(Self::from_u128(v)),
            None => None,
        }
    }

    /// Saturating subtraction clamping at `LeU128::ZERO`.
    #[inline]
    pub const fn saturating_sub(self, rhs: Self) -> Self {
        Self::from_u128(self.to_u128().saturating_sub(rhs.to_u128()))
    }

    /// Returns `true` when `self >= rhs`.
    #[inline]
    pub const fn ge(self, rhs: Self) -> bool {
        self.to_u128() >= rhs.to_u128()
    }

    /// Returns `true` when `self > rhs`.
    #[inline]
    pub const fn gt(self, rhs: Self) -> bool {
        self.to_u128() > rhs.to_u128()
    }

    /// Computes `round_half_up(self * bps / 10_000)` using exact integer arithmetic.
    ///
    /// Splits quotient and remainder before multiplication to avoid premature overflow on large inputs.
    #[inline]
    pub const fn mul_bps_round_half_up(self, bps: u32) -> Option<Self> {
        let x = self.to_u128();
        let b = bps as u128;
        let d = BASIS_POINTS_ONE_HUNDRED_PCT as u128;
        let q = x / d;
        let r = x % d;
        let main = match q.checked_mul(b) {
            Some(v) => v,
            None => return None,
        };
        let rem_num = match r.checked_mul(b) {
            Some(v) => v,
            None => return None,
        };
        let rem_rounded = match rem_num.checked_add(d / 2) {
            Some(v) => v / d,
            None => return None,
        };
        match main.checked_add(rem_rounded) {
            Some(v) => Some(Self::from_u128(v)),
            None => None,
        }
    }
}

/// Computes the canonical 70/20/10 split `(primary, core, coop)` using round-half-up basis points.
///
/// `primary` receives `7_000` bps, `core` receives `2_000` bps, and `coop` receives the exact
/// conservation residual `gross - primary - core`.
#[inline]
pub fn compute_70_20_10_split_u128(gross: LeU128) -> Option<(LeU128, LeU128, LeU128)> {
    let primary = gross.mul_bps_round_half_up(7_000)?;
    let core = gross.mul_bps_round_half_up(2_000)?;
    let coop = gross.checked_sub(primary)?.checked_sub(core)?;
    Some((primary, core, coop))
}

/// 48-byte aligned `NQuin` primitive representing a vault, logic-tree, or ledger assertion.
#[repr(C, align(16))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct NQuin {
    /// Interned `.q42` dictionary identifier for the subject node.
    pub subject_id: u64,
    /// Interned ontology predicate IRI identifier.
    pub predicate_id: u64,
    /// Target entity, receipt digest, or currency ontology vector pointer.
    pub object_id: u64,
    /// Named graph, fiduciary scope, or authority policy graph hash.
    pub graph_context_id: u64,
    /// TAI64N timestamp or canonical PoUW epoch height.
    pub temporal_epoch: u64,
    /// Bitpacked `[0..15]` SHACL/SLG flags, `[16..31]` Anvil trust tier, `[32..63]` tag/CRC32C.
    pub flags_and_tier: u64,
}

/// Computes a deterministic domain-separated 64-bit `Q42LEX` identifier using BLAKE3.
#[inline]
pub fn q_hash(term: &str) -> u64 {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-vault/q42lex/v1\0");
    hasher.update(term.as_bytes());
    let digest = hasher.finalize();
    let bytes = digest.as_bytes();
    u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ])
}

/// Chain-agnostic external settlement rail mode.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SettlementRailMode {
    /// Native L1 covenant escrow (e.g., BCH CashVM + CashTokens).
    NativeCovenantEscrow = 0,
    /// Threshold quorum clearing via `FROST` / `MuSig2` (e.g., BTC, DOGE).
    ThresholdQuorumClearing = 1,
    /// Cooperative fiat reserve ledger settlement with CBOR-LD receipt.
    CooperativeFiatReserve = 2,
    /// Atomic DvP against bank deposit tokens or wholesale CBDC rails.
    AtomicDvpDepositTokenOrCbdc = 3,
    /// Non-custodial multi-party brokered DvP pass-through split.
    NonCustodialBrokeredDvp = 4,
}

impl SettlementRailMode {
    /// Returns the wire discriminant byte (`0..=4`).
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Parses a wire discriminant byte (`0..=4`) into a `SettlementRailMode`.
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::NativeCovenantEscrow),
            1 => Some(Self::ThresholdQuorumClearing),
            2 => Some(Self::CooperativeFiatReserve),
            3 => Some(Self::AtomicDvpDepositTokenOrCbdc),
            4 => Some(Self::NonCustodialBrokeredDvp),
            _ => None,
        }
    }
}

/// 128-byte pre-authorized ephemeral session sub-tree envelope minted by `SLG-VM`.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ScopedVelocityEnvelope {
    /// BLAKE3 digest of parent authority proof plus branch KDF salt.
    pub envelope_id: [u8; 32],
    /// Blinded commitment to the well-founded `NaturalPerson` or `PersonaFicta` root.
    pub entity_class_commitment: [u8; 32],
    /// Bitmask of permitted `DOMAIN_MASK_*` clearing scopes.
    pub allowed_domain_mask: u64,
    /// Rolling 24-hour purchasing-power micro-unit ceiling (offset 72).
    pub max_units_per_24h: LeU128,
    /// Auto-revocation canonical epoch height.
    pub expiry_epoch: u64,
    /// `.q42` `SLG-VM` / `ML-DSA-65` authority satisfaction witness digest.
    pub authority_tree_proof_root: [u8; 32],
}

impl ScopedVelocityEnvelope {
    /// Returns `true` when `mask` is non-zero and every requested domain bit is permitted.
    #[inline]
    pub const fn is_domain_allowed(&self, mask: u64) -> bool {
        mask != 0 && (self.allowed_domain_mask & mask) == mask
    }

    /// Returns `true` when `epoch` does not exceed `expiry_epoch`.
    #[inline]
    pub const fn is_active_at(&self, epoch: u64) -> bool {
        epoch <= self.expiry_epoch
    }
}

/// 80-byte non-overlapping partition sub-quota lease preventing split-island double-spends.
///
/// ABI note: this 80-byte wire header carries no embedded `sub_quota_units: LeU128` field or
/// reserved padding (preserving cross-crate `size_of` compatibility). Callers enforcing offline
/// island spend budgets must pair it with `qualia_snow::IslandLeaseAccount` (which carries
/// `allocated_quota_units: LeU128` and `spent_units: LeU128`) or an equivalent authenticated
/// companion quota record.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PartitionEpochLease {
    /// BLAKE3 digest uniquely identifying this lease allocation.
    pub lease_id: [u8; 32],
    /// Parent `ScopedVelocityEnvelope` identifier.
    pub envelope_id: [u8; 32],
    /// Canonical epoch at which this partition lease expires.
    pub lease_expiry_epoch: u64,
    /// Bitpacked `LEASE_FLAG_*` flags.
    pub lease_flags: u32,
    /// Coarse `CB-USRI` / HEALPix bioregional cell identifier.
    pub coarse_bioregion_cb_usri: u32,
}

impl PartitionEpochLease {
    /// Returns `true` when `LEASE_FLAG_ISLAND_ACTIVE` is set.
    #[inline]
    pub const fn is_island_active(&self) -> bool {
        (self.lease_flags & LEASE_FLAG_ISLAND_ACTIVE) != 0
    }

    /// Returns `true` when `LEASE_FLAG_RECONCILED_WAN` is set.
    #[inline]
    pub const fn is_reconciled_wan(&self) -> bool {
        (self.lease_flags & LEASE_FLAG_RECONCILED_WAN) != 0
    }

    /// Returns `true` when `epoch` does not exceed `lease_expiry_epoch`.
    #[inline]
    pub const fn is_active_at(&self, epoch: u64) -> bool {
        epoch <= self.lease_expiry_epoch
    }
}

/// 3,504-byte hybrid post-quantum (`ML-DSA-65`) and `secp256k1` Schnorr state channel voucher.
///
/// Vol I §3.4 errata: `rln_slot_and_nullifier_y` is at byte offset `88` (after `sequence_nonce`
/// at `80`), shifting `epoch_anchor` to `96`, `schnorr_sig_64` to `128`, `ml_dsa_65_sig` to `192`,
/// and `_trailing_padding` to `3_501` for an exact 8-byte aligned total size of `3_504` bytes.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HybridChannelVoucher {
    /// BLAKE3 digest of L1 escrow outpoint plus governing graph root.
    pub channel_id: [u8; 32],
    /// Governing `ScopedVelocityEnvelope` or RDF/SHACL instrument digest.
    pub envelope_or_policy_hash: [u8; 32],
    /// Monotonically non-decreasing cumulative micro-unit counter.
    pub cumulative_units: LeU128,
    /// Strictly monotonic sequence counter.
    pub sequence_nonce: u64,
    /// Packed `[32..64]` RLN velocity epoch slot and `[0..32]` `M31` nullifier `y` (Vol I §3.4 errata: offset `88`).
    pub rln_slot_and_nullifier_y: u64,
    /// Latest finalized `qualia-snow` / PoUW checkpoint digest.
    pub epoch_anchor: [u8; 32],
    /// 64-byte `secp256k1` / `FROST` BIP-340 Schnorr signature (offset 128).
    pub schnorr_sig_64: [u8; 64],
    /// 3,309-byte FIPS 204 `ML-DSA-65` signature (offset 192).
    pub ml_dsa_65_sig: [u8; ML_DSA_65_SIG_LEN],
    /// Explicit zero padding ensuring `size_of` is a multiple of 8 (3,504 bytes).
    pub _trailing_padding: [u8; 3],
}

impl HybridChannelVoucher {
    /// Packs an RLN `(epoch_slot, y_m31)` pair into the 64-bit wire field.
    #[inline]
    pub const fn pack_rln_slot_and_y(epoch_slot: u32, y_m31: u32) -> u64 {
        ((epoch_slot as u64) << 32) | (y_m31 as u64)
    }

    /// Extracts the upper 32-bit RLN velocity epoch slot.
    #[inline]
    pub const fn rln_slot(&self) -> u32 {
        (self.rln_slot_and_nullifier_y >> 32) as u32
    }

    /// Extracts the lower 32-bit RLN `M31` nullifier evaluation `y`.
    #[inline]
    pub const fn rln_y_m31(&self) -> u32 {
        self.rln_slot_and_nullifier_y as u32
    }

    /// Computes the canonical BLAKE3 signing digest over all non-signature voucher fields.
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"qualia-vault/hybrid-channel-voucher/v1\0");
        hasher.update(&self.channel_id);
        hasher.update(&self.envelope_or_policy_hash);
        hasher.update(&self.cumulative_units.0);
        hasher.update(&self.sequence_nonce.to_le_bytes());
        hasher.update(&self.rln_slot_and_nullifier_y.to_le_bytes());
        hasher.update(&self.epoch_anchor);
        *hasher.finalize().as_bytes()
    }
}

const _: () = {
    assert!(size_of::<LeU128>() == 16 && align_of::<LeU128>() == 8);
    assert!(size_of::<NQuin>() == NQUIN_STRIDE_BYTES && align_of::<NQuin>() == 16);
    assert!(offset_of!(NQuin, subject_id) == 0);
    assert!(offset_of!(NQuin, predicate_id) == 8);
    assert!(offset_of!(NQuin, object_id) == 16);
    assert!(offset_of!(NQuin, graph_context_id) == 24);
    assert!(offset_of!(NQuin, temporal_epoch) == 32);
    assert!(offset_of!(NQuin, flags_and_tier) == 40);

    assert!(size_of::<ScopedVelocityEnvelope>() == 128);
    assert!(align_of::<ScopedVelocityEnvelope>() == 8);
    assert!(offset_of!(ScopedVelocityEnvelope, envelope_id) == 0);
    assert!(offset_of!(ScopedVelocityEnvelope, entity_class_commitment) == 32);
    assert!(offset_of!(ScopedVelocityEnvelope, allowed_domain_mask) == 64);
    assert!(offset_of!(ScopedVelocityEnvelope, max_units_per_24h) == 72);
    assert!(offset_of!(ScopedVelocityEnvelope, expiry_epoch) == 88);
    assert!(offset_of!(ScopedVelocityEnvelope, authority_tree_proof_root) == 96);

    assert!(size_of::<PartitionEpochLease>() == 80);
    assert!(align_of::<PartitionEpochLease>() == 8);
    assert!(offset_of!(PartitionEpochLease, lease_id) == 0);
    assert!(offset_of!(PartitionEpochLease, envelope_id) == 32);
    assert!(offset_of!(PartitionEpochLease, lease_expiry_epoch) == 64);
    assert!(offset_of!(PartitionEpochLease, lease_flags) == 72);
    assert!(offset_of!(PartitionEpochLease, coarse_bioregion_cb_usri) == 76);

    assert!(size_of::<HybridChannelVoucher>() == 3_504);
    assert!(align_of::<HybridChannelVoucher>() == 8);
    assert!(offset_of!(HybridChannelVoucher, channel_id) == 0);
    assert!(offset_of!(HybridChannelVoucher, envelope_or_policy_hash) == 32);
    assert!(offset_of!(HybridChannelVoucher, cumulative_units) == 64);
    assert!(offset_of!(HybridChannelVoucher, sequence_nonce) == 80);
    assert!(offset_of!(HybridChannelVoucher, rln_slot_and_nullifier_y) == 88);
    assert!(offset_of!(HybridChannelVoucher, epoch_anchor) == 96);
    assert!(offset_of!(HybridChannelVoucher, schnorr_sig_64) == 128);
    assert!(offset_of!(HybridChannelVoucher, ml_dsa_65_sig) == 192);
    assert!(offset_of!(HybridChannelVoucher, _trailing_padding) == 3_501);
};
