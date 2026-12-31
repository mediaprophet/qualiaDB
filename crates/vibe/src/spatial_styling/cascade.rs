// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Top-down `.hmc` environmental cascade (`RootWorld -> RegionRoom -> NestedObject`)
//! locking a root `ACEScg` + `AgX` colorimetric contract and peak-nit ceiling, gated by
//! SHACL Shadow-Boundary Membranes, with signed W3C PROV tie-breaking (`§8.7`).

use crate::crypto::sha256_bytes;
use crate::spatial_styling::constant_time_eq;
use crate::spatial_styling::shadow_membrane::{
    compose_membranes, evaluate_crossing, filter_inherited_intensity, CrossingPayload,
    MembraneChannel, MembraneDecision, MembraneError, PortDirection, ShadowMembranePortContract,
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
        let c = Self { working_space: WorkingColorSpace::ACEScg, display_transform: DisplayTransform::AgX, peak_nits };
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

    /// Reject child attempts to alter working space, tone-mapper, or exceed peak nits.
    pub fn verify_child_override(&self, child: &Self, scope_id: &str) -> Result<(), CascadeError> {
        child.validate()?;
        if child.working_space != self.working_space || child.display_transform != self.display_transform {
            return Err(CascadeError::ColorimetricOverrideRejected { scope_id: scope_id.to_string() });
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

    /// Prevent child scopes from escalating back to a broader ancestor tier.
    pub const fn can_be_parent_of(self, child: Self) -> bool {
        (child as u8) >= (self as u8)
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
    /// Canonical domain-separated bytes signed by the authoring principal.
    pub fn canonical_signing_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(96 + self.signer_did.len());
        buf.extend_from_slice(b"qualia:ns-wp5:prov-ts:v1\0");
        buf.push(time_scale_tag(&self.scale));
        buf.extend_from_slice(&self.secs.to_be_bytes());
        buf.extend_from_slice(&self.nanos.to_be_bytes());
        buf.extend_from_slice(&(self.signer_did.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.signer_did.as_bytes());
        buf.push(self.algorithm.tag());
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
    /// Deterministic SHA-256 digest binding a signed PROV timestamp to this declaration.
    pub fn statement_digest(&self) -> [u8; 32] {
        let mut buf = Vec::with_capacity(96 + self.property.target_entity.len() + self.property.name.len());
        buf.extend_from_slice(b"qualia:ns-wp5:style-decl:v1\0");
        buf.extend_from_slice(&(self.property.target_entity.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.property.target_entity.as_bytes());
        buf.extend_from_slice(&(self.property.name.len() as u32).to_be_bytes());
        buf.extend_from_slice(self.property.name.as_bytes());
        match &self.value {
            StyleValue::Scalar(v) => {
                buf.push(1);
                buf.extend_from_slice(&v.to_bits().to_be_bytes());
            }
            StyleValue::Vec3(vs) => {
                buf.push(2);
                for v in vs { buf.extend_from_slice(&v.to_bits().to_be_bytes()); }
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

fn validate_style_value(scope_id: &str, name: &str, value: &StyleValue) -> Result<(), CascadeError> {
    let finite = match value {
        StyleValue::Scalar(v) => v.is_finite(),
        StyleValue::Vec3(vs) => vs.iter().all(|v| v.is_finite()),
        StyleValue::Token(_) => true,
    };
    if !finite {
        return Err(CascadeError::NonFiniteStyleValue { scope_id: scope_id.to_string(), property: name.to_string() });
    }
    Ok(())
}

/// Iteratively resolve an `.hmc` cascade tree under an immutable root colorimetric contract.
pub fn resolve_cascade(
    root: &CascadeNode,
    root_contract: &ColorimetricContract,
    verifier: &dyn ProvSignatureVerifier,
) -> Result<ResolvedCascade, CascadeError> {
    root_contract.validate()?;
    if root.scope != HmcStyleScope::RootWorld {
        return Err(CascadeError::InvalidRootScope(root.scope));
    }
    if let Some(ov) = &root.contract_override {
        root_contract.verify_child_override(ov, &root.id)?;
    }
    let root_membrane = root.membrane.clone().unwrap_or_else(|| ShadowMembranePortContract::open_biome(&root.id));
    let mut properties: BTreeMap<(String, String), ResolvedProperty> = BTreeMap::new();
    let mut scope_environment: BTreeMap<String, BTreeMap<MembraneChannel, f32>> = BTreeMap::new();
    let mut blocked_inherited_channels: BTreeMap<String, BTreeSet<MembraneChannel>> = BTreeMap::new();
    let mut stack: Vec<(&CascadeNode, ShadowMembranePortContract, BTreeMap<MembraneChannel, f32>, usize)> =
        vec![(root, root_membrane, BTreeMap::new(), 0)];

    while let Some((node, eff_membrane, mut local_env, depth)) = stack.pop() {
        if depth > MAX_CASCADE_DEPTH {
            return Err(CascadeError::MaxDepthExceeded(depth));
        }
        for decl in &node.declarations {
            validate_style_value(&node.id, &decl.property.name, &decl.value)?;
            if decl.property.name == "colorimetric.peak_nits" {
                if let StyleValue::Scalar(nits) = decl.value {
                    if nits > root_contract.peak_nits || nits <= 0.0 {
                        return Err(CascadeError::PeakNitsExceeded {
                            scope_id: node.id.clone(),
                            requested: nits,
                            ceiling: root_contract.peak_nits,
                        });
                    }
                }
            }
            if matches!(decl.property.name.as_str(), "colorimetric.working_space" | "colorimetric.display_transform")
                && node.scope != HmcStyleScope::RootWorld
            {
                return Err(CascadeError::ColorimetricOverrideRejected { scope_id: node.id.clone() });
            }
            let mut value = decl.value.clone();
            if let Some(ch) = decl.property.channel {
                let raw = match value { StyleValue::Scalar(s) => s.abs(), _ => 1.0 };
                if ch.is_security_restricted() || decl.is_outbound_export {
                    let dir = if decl.is_outbound_export { PortDirection::Outbound } else { PortDirection::Inbound };
                    evaluate_crossing(&eff_membrane, &CrossingPayload { channel: ch, direction: dir, intensity: raw })?;
                } else {
                    match filter_inherited_intensity(&eff_membrane, ch, raw)? {
                        MembraneDecision::Blocked { channel } => {
                            blocked_inherited_channels.entry(node.id.clone()).or_default().insert(channel);
                            continue;
                        }
                        MembraneDecision::Passed { effective_intensity } => {
                            if let StyleValue::Scalar(ref mut s) = value {
                                if raw > 0.0 { *s *= effective_intensity / raw; }
                            }
                            local_env.insert(ch, effective_intensity);
                        }
                    }
                }
            }
            let key = (decl.property.target_entity.clone(), decl.property.name.clone());
            let digest = decl.statement_digest();
            let candidate = ResolvedProperty {
                value,
                source_scope: node.id.clone(),
                specificity: decl.specificity.clone(),
                statement_digest: digest,
            };
            match properties.get(&key) {
                None => { properties.insert(key, candidate); }
                Some(existing) => {
                    let ord = candidate.specificity.compare_with_tiebreak(
                        &existing.specificity, verifier, &candidate.statement_digest, &existing.statement_digest,
                    )?;
                    if ord == Ordering::Greater { properties.insert(key, candidate); }
                }
            }
        }
        scope_environment.insert(node.id.clone(), local_env.clone());
        for child in node.children.iter().rev() {
            if !node.scope.can_be_parent_of(child.scope) {
                return Err(CascadeError::InvalidScopeTransition { parent: node.scope, child: child.scope });
            }
            if let Some(ov) = &child.contract_override {
                root_contract.verify_child_override(ov, &child.id)?;
            }
            let (next_membrane, mut child_env) = match &child.membrane {
                Some(m) => {
                    let composed = compose_membranes(&eff_membrane, m)?;
                    let mut filtered = BTreeMap::new();
                    for (&ch, &val) in &local_env {
                        match filter_inherited_intensity(m, ch, val)? {
                            MembraneDecision::Blocked { channel } => {
                                blocked_inherited_channels.entry(child.id.clone()).or_default().insert(channel);
                            }
                            MembraneDecision::Passed { effective_intensity } => {
                                filtered.insert(ch, effective_intensity);
                            }
                        }
                    }
                    (composed, filtered)
                }
                None => (eff_membrane.clone(), local_env.clone()),
            };
            // Ensure ancestor-blocked channels can never linger in descendant environment maps.
            child_env.retain(|&ch, _| {
                !matches!(next_membrane.rule_for(PortDirection::Inbound, ch), None | Some(crate::spatial_styling::PortRule::Block))
            });
            stack.push((child, next_membrane, child_env, depth + 1));
        }
    }

    Ok(ResolvedCascade {
        root_contract: *root_contract,
        properties,
        scope_environment,
        blocked_inherited_channels,
    })
}
