// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Core cascade types, root `ACEScg` + `AgX` contract, specificity ladder, and
//! domain-separated signed W3C PROV timestamp verification (`§8.7`).

use crate::crypto::sha256_bytes;
use crate::spatial_styling::constant_time_eq;
use crate::spatial_styling::shadow_membrane::{
    MembraneChannel, MembraneError, ShadowMembranePortContract,
};
use crate::value::TimeScale;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// SMPTE ST 2084 PQ maximum luminance ceiling (cd/m^2).
pub const MAX_PEAK_NITS: f32 = 10_000.0;
/// Iterative traversal depth cap (non-recursive execution).
pub const MAX_CASCADE_DEPTH: usize = 64;

/// Scene-referred linear working color space locked at the root `.hmc` scope.
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkingColorSpace {
    ACEScg,
}

/// Display-referred tone-mapping transform locked at the root `.hmc` scope.
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DisplayTransform {
    AgX,
}

/// Root colorimetric contract inherited across all nested `.hmc` scopes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorimetricContract {
    pub working_space: WorkingColorSpace,
    pub display_transform: DisplayTransform,
    pub peak_nits: f32,
}

impl ColorimetricContract {
    /// Construct and validate a root `ACEScg` + `AgX` contract.
    pub fn new(peak_nits: f32) -> Result<Self, CascadeError> {
        let c = Self {
            working_space: WorkingColorSpace::ACEScg,
            display_transform: DisplayTransform::AgX,
            peak_nits,
        };
        c.validate()?;
        Ok(c)
    }

    /// Reject non-finite, non-positive, or above-PQ luminance ceilings.
    pub fn validate(&self) -> Result<(), CascadeError> {
        if !self.peak_nits.is_finite() || self.peak_nits <= 0.0 || self.peak_nits > MAX_PEAK_NITS {
            return Err(CascadeError::InvalidPeakNits(self.peak_nits));
        }
        Ok(())
    }

    /// Reject child attempts to alter working space, tone-mapper, or exceed enclosing peak nits.
    pub fn verify_child_override(&self, child: &Self, scope_id: &str) -> Result<(), CascadeError> {
        child.validate()?;
        if child.working_space != self.working_space
            || child.display_transform != self.display_transform
        {
            return Err(CascadeError::ColorimetricOverrideRejected {
                scope_id: scope_id.to_string(),
            });
        }
        if child.peak_nits > self.peak_nits {
            return Err(CascadeError::PeakNitsExceeded {
                scope_id: scope_id.to_string(),
                requested: child.peak_nits,
                ceiling: self.peak_nits,
            });
        }
        Ok(())
    }
}

/// Nesting tier in the top-down `.hmc` spatial cascade.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HmcStyleScope {
    RootWorld = 0,
    RegionRoom = 1,
    NestedObject = 2,
}

impl HmcStyleScope {
    pub const fn depth(self) -> u8 {
        self as u8
    }

    /// Prevent child scopes from escalating back to `RootWorld` or any broader ancestor tier.
    pub const fn can_be_parent_of(self, child: Self) -> bool {
        !matches!(child, Self::RootWorld) && (child as u8) >= (self as u8)
    }
}

/// Signature algorithms supported for W3C PROV tie-break timestamps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProvSignatureAlgorithm {
    Ed25519,
    MlDsa65,
    MlDsa87,
    QecpHybridEd25519MlDsa87,
}

impl ProvSignatureAlgorithm {
    pub const fn tag(self) -> u8 {
        match self {
            Self::Ed25519 => 1,
            Self::MlDsa65 => 2,
            Self::MlDsa87 => 3,
            Self::QecpHybridEd25519MlDsa87 => 4,
        }
    }

    pub const fn expected_key_and_sig_len(self) -> (usize, usize) {
        match self {
            Self::Ed25519 => (32, 64),
            Self::MlDsa65 => (1952, 3309),
            Self::MlDsa87 => (2592, 4627),
            Self::QecpHybridEd25519MlDsa87 => (2624, 4691),
        }
    }
}

/// Host-supplied cryptographic verifier for signed W3C PROV timestamps.
pub trait ProvSignatureVerifier {
    fn verify(
        &self,
        algorithm: ProvSignatureAlgorithm,
        public_key: &[u8],
        message_digest: &[u8; 32],
        signature: &[u8],
    ) -> bool;
}

/// Default fail-closed verifier rejecting all signatures when no backend is attached.
#[derive(Debug, Default, Clone, Copy)]
pub struct RejectAllProvVerifier;

impl ProvSignatureVerifier for RejectAllProvVerifier {
    fn verify(&self, _: ProvSignatureAlgorithm, _: &[u8], _: &[u8; 32], _: &[u8]) -> bool {
        false
    }
}

fn time_scale_tag(scale: &TimeScale) -> u8 {
    match scale {
        TimeScale::Unix => 1,
        TimeScale::Tai => 2,
        TimeScale::Gps => 3,
        TimeScale::Monotonic => 4,
        TimeScale::Proper => 5,
    }
}

fn encode_channel(buf: &mut Vec<u8>, ch: Option<MembraneChannel>) {
    match ch {
        None => buf.push(0),
        Some(MembraneChannel::AmbientAcoustics) => buf.push(1),
        Some(MembraneChannel::Precipitation) => buf.push(2),
        Some(MembraneChannel::WindField) => buf.push(3),
        Some(MembraneChannel::SolarRadiance) => buf.push(4),
        Some(MembraneChannel::ThermalFlux) => buf.push(5),
        Some(MembraneChannel::DepthBuffer) => buf.push(6),
        Some(MembraneChannel::ForeignBufferRead) => buf.push(7),
        Some(MembraneChannel::PostBloom) => buf.push(8),
        Some(MembraneChannel::Custom(h)) => {
            buf.push(9);
            buf.extend_from_slice(&h.to_be_bytes());
        }
    }
}

/// Cryptographically signed W3C PROV timestamp for deterministic specificity tie-breaking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedProvTimestamp {
    pub secs: i64,
    pub nanos: u32,
    pub scale: TimeScale,
    pub signer_did: String,
    pub algorithm: ProvSignatureAlgorithm,
    pub public_key: Vec<u8>,
    pub statement_digest: [u8; 32],
    pub signature: Vec<u8>,
}

impl SignedProvTimestamp {
    /// Canonical domain-separated bytes signed by the authoring principal (binds `public_key`).
    pub fn canonical_signing_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(100 + self.signer_did.len() + self.public_key.len());
        buf.extend_from_slice(b"qualia:ns-wp5:prov-ts:v2\0");
        buf.push(time_scale_tag(&self.scale));
        buf.extend_from_slice(&self.secs.to_be_bytes());
        buf.extend_from_slice(&self.nanos.to_be_bytes());
        buf.extend_from_slice(&(self.signer_did.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.signer_did.as_bytes());
        buf.push(self.algorithm.tag());
        buf.extend_from_slice(&(self.public_key.len() as u32).to_be_bytes());
        buf.extend_from_slice(&self.public_key);
        buf.extend_from_slice(&self.statement_digest);
        buf
    }

    /// SHA-256 digest of [`Self::canonical_signing_bytes`].
    pub fn message_digest(&self) -> [u8; 32] {
        sha256_bytes(&self.canonical_signing_bytes())
    }

    /// Fail-closed check of structure, digest binding, and cryptographic signature.
    pub fn verify(
        &self,
        verifier: &dyn ProvSignatureVerifier,
        expected_statement_digest: &[u8; 32],
    ) -> Result<(), CascadeError> {
        if self.nanos >= 1_000_000_000 {
            return Err(CascadeError::InvalidProvTimestamp("nanoseconds >= 1e9"));
        }
        if !self.signer_did.starts_with("did:") || self.signer_did.len() <= 4 {
            return Err(CascadeError::InvalidProvTimestamp("invalid signer DID"));
        }
        let (pk_len, sig_len) = self.algorithm.expected_key_and_sig_len();
        if self.public_key.len() != pk_len || self.signature.len() != sig_len {
            return Err(CascadeError::UnsignedOrInvalidProvSignature);
        }
        if !constant_time_eq(&self.statement_digest, expected_statement_digest) {
            return Err(CascadeError::ProvDigestMismatch);
        }
        let msg = self.message_digest();
        if !verifier.verify(self.algorithm, &self.public_key, &msg, &self.signature) {
            return Err(CascadeError::UnsignedOrInvalidProvSignature);
        }
        Ok(())
    }
}

/// Deterministic specificity ladder: `explicit_id > cohort_class > inherited_cascade > prov_timestamp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecificityKey {
    pub explicit_id: u32,
    pub cohort_class: u32,
    pub inherited_cascade: u32,
    pub prov_timestamp: SignedProvTimestamp,
}

impl SpecificityKey {
    /// Compare specificity; verifies signed PROV timestamps on ties and rejects equal collisions.
    pub fn compare_with_tiebreak(
        &self,
        other: &Self,
        verifier: &dyn ProvSignatureVerifier,
        self_digest: &[u8; 32],
        other_digest: &[u8; 32],
    ) -> Result<Ordering, CascadeError> {
        let lhs = (self.explicit_id, self.cohort_class, self.inherited_cascade);
        let rhs = (other.explicit_id, other.cohort_class, other.inherited_cascade);
        match lhs.cmp(&rhs) {
            Ordering::Equal => {
                self.prov_timestamp.verify(verifier, self_digest)?;
                other.prov_timestamp.verify(verifier, other_digest)?;
                if self.prov_timestamp.scale != other.prov_timestamp.scale {
                    return Err(CascadeError::IncompatibleTimeScale);
                }
                match (self.prov_timestamp.secs, self.prov_timestamp.nanos)
                    .cmp(&(other.prov_timestamp.secs, other.prov_timestamp.nanos))
                {
                    Ordering::Equal => Err(CascadeError::TimestampTieCollision),
                    ord => Ok(ord),
                }
            }
            ord => Ok(ord),
        }
    }
}

/// Typed style property value in the spatial cascade.
#[derive(Debug, Clone, PartialEq)]
pub enum StyleValue {
    Scalar(f32),
    Vec3([f32; 3]),
    Token(String),
}

/// Named property targeting an entity with optional membrane channel binding.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StyleProperty {
    pub target_entity: String,
    pub name: String,
    pub channel: Option<MembraneChannel>,
}

/// Single style declaration emitted inside an `.hmc` scope.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleDeclaration {
    pub property: StyleProperty,
    pub value: StyleValue,
    pub specificity: SpecificityKey,
    pub is_outbound_export: bool,
}

impl StyleDeclaration {
    /// Deterministic SHA-256 digest binding a signed PROV timestamp to every semantic field.
    pub fn statement_digest(&self) -> [u8; 32] {
        let mut buf = Vec::with_capacity(
            128 + self.property.target_entity.len() + self.property.name.len(),
        );
        buf.extend_from_slice(b"qualia:ns-wp5:style-decl:v2\0");
        buf.extend_from_slice(&(self.property.target_entity.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.property.target_entity.as_bytes());
        buf.extend_from_slice(&(self.property.name.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.property.name.as_bytes());
        encode_channel(&mut buf, self.property.channel);
        buf.push(u8::from(self.is_outbound_export));
        buf.extend_from_slice(&self.specificity.explicit_id.to_be_bytes());
        buf.extend_from_slice(&self.specificity.cohort_class.to_be_bytes());
        buf.extend_from_slice(&self.specificity.inherited_cascade.to_be_bytes());
        match &self.value {
            StyleValue::Scalar(v) => {
                buf.push(1);
                buf.extend_from_slice(&v.to_bits().to_be_bytes());
            }
            StyleValue::Vec3(vs) => {
                buf.push(2);
                for v in vs {
                    buf.extend_from_slice(&v.to_bits().to_be_bytes());
                }
            }
            StyleValue::Token(s) => {
                buf.push(3);
                buf.extend_from_slice(&(s.len() as u32).to_be_bytes());
                buf.extend_from_slice(s.as_bytes());
            }
        }
        sha256_bytes(&buf)
    }
}

/// Node in the nested `.hmc` cascade tree.
#[derive(Debug, Clone, PartialEq)]
pub struct CascadeNode {
    pub id: String,
    pub scope: HmcStyleScope,
    pub contract_override: Option<ColorimetricContract>,
    pub membrane: Option<ShadowMembranePortContract>,
    pub declarations: Vec<StyleDeclaration>,
    pub children: Vec<CascadeNode>,
}

/// Winning property after specificity resolution and membrane gating.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedProperty {
    pub value: StyleValue,
    pub source_scope: String,
    pub specificity: SpecificityKey,
    pub statement_digest: [u8; 32],
}

/// Deterministic resolved output across the entire `.hmc` hierarchy.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCascade {
    pub root_contract: ColorimetricContract,
    pub properties: BTreeMap<(String, String), ResolvedProperty>,
    pub scope_environment: BTreeMap<String, BTreeMap<MembraneChannel, f32>>,
    pub blocked_inherited_channels: BTreeMap<String, BTreeSet<MembraneChannel>>,
}

/// Fail-closed cascade resolution errors.
#[derive(Debug, Clone, PartialEq)]
pub enum CascadeError {
    InvalidRootScope(HmcStyleScope),
    InvalidScopeTransition { parent: HmcStyleScope, child: HmcStyleScope },
    MaxDepthExceeded(usize),
    InvalidPeakNits(f32),
    ColorimetricOverrideRejected { scope_id: String },
    PeakNitsExceeded { scope_id: String, requested: f32, ceiling: f32 },
    InvalidChannelValue { scope_id: String, property: String },
    InvalidProvTimestamp(&'static str),
    UnsignedOrInvalidProvSignature,
    ProvDigestMismatch,
    IncompatibleTimeScale,
    TimestampTieCollision,
    NonFiniteStyleValue { scope_id: String, property: String },
    MembraneViolation(MembraneError),
}

impl From<MembraneError> for CascadeError {
    fn from(err: MembraneError) -> Self {
        Self::MembraneViolation(err)
    }
}
