//! Runtime values.

use std::collections::BTreeMap;

/// Time scale for an [`Value::Instant`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TimeScale {
    /// Unix epoch seconds + nanos.
    Unix,
    /// International Atomic Time.
    Tai,
    /// GPS time.
    Gps,
    /// Monotonic clock (never goes backwards; epoch arbitrary).
    Monotonic,
    /// Proper time along a worldline (from 10D manifold metric).
    Proper,
}

/// A point in time with a known scale, exact secs+nanos, and an optional
/// cryptographic seal (T1).
///
/// Replaces `time.unix() -> i64` as the primitive. The seal is a
/// signature over `(scale, secs, nanos, frame)` proving the instant was
/// asserted by a specific authority.
#[derive(Debug, Clone, PartialEq)]
pub struct Instant {
    pub scale: TimeScale,
    pub secs: i64,
    pub nanos: u32,
    /// Optional reference frame (e.g. a worldline ID or observer DID).
    pub frame: Option<String>,
    /// Optional ed25519 signature over the instant's canonical encoding.
    pub seal: Option<[u8; 64]>,
}

/// An exact duration: secs + nanos. No float subtraction (T2).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Duration {
    pub secs: i64,
    pub nanos: u32,
}

/// A physical quantity: a value with a required unit IRI (T3).
///
/// Mixing `kPa` and `Pa` without conversion is a type error. Dimensionless
/// quantities have an explicit empty unit IRI.
#[derive(Debug, Clone, PartialEq)]
pub struct Quantity {
    pub value: f64,
    /// Unit IRI (e.g. `"qudt:KiloPascal"`). Empty string = dimensionless.
    pub unit: String,
}

/// A reference frame: origin + basis vectors (T4).
///
/// Local by default. A morphism, not a naked mat4.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// Origin as [x, y, z, t] (or fewer dimensions as needed).
    pub origin: Vec<f64>,
    /// Basis vectors as rows of a matrix. Empty = identity.
    pub basis: Vec<Vec<f64>>,
    /// Optional parent frame IRI (for nested frames).
    pub parent: Option<String>,
}

/// A pose: position + orientation within a frame (T4).
#[derive(Debug, Clone, PartialEq)]
pub struct Pose {
    pub position: Vec<f64>,
    /// Orientation as a quaternion [w, x, y, z] or rotation matrix.
    pub orientation: Vec<f64>,
    /// The frame this pose is relative to.
    pub frame: Option<String>,
}

/// A transform: translation + rotation + scale (T4).
#[derive(Debug, Clone, PartialEq)]
pub struct Transform {
    pub translate: Vec<f64>,
    pub rotate: Vec<f64>,
    pub scale: Vec<f64>,
    pub skew: Vec<f64>,
}

/// An opaque handle to a sampled field (T5). Scripts do not see the grid.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldRef {
    /// The field's IRI identifier.
    pub iri: String,
    /// A content hash of the field data (for provenance).
    pub hash: u64,
}

/// An opaque handle to a material signature (T5).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MaterialRef {
    /// The material's IRI identifier.
    pub iri: String,
    /// A content hash of the material definition.
    pub hash: u64,
}

/// An opaque handle to a 10D tensor on the host (T52).
/// Scripts never see the raw tensor data — they see this handle
/// and can pass it to host capabilities that accept TensorRef.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TensorRef {
    /// A host-side handle ID (opaque to VibeScript).
    pub handle: u64,
    /// A content hash of the tensor data (for provenance).
    pub hash: u64,
}

/// An opaque handle to a geometry asset on the host (T52).
/// Scripts never see the raw geometry — they see this handle.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GeometryRef {
    /// A host-side handle ID (opaque to VibeScript).
    pub handle: u64,
    /// A content hash of the geometry data (for provenance).
    pub hash: u64,
}

/// An opaque handle to a digital asset on the host (T52).
/// Scripts never see the raw asset bytes — they see this handle.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssetRef {
    /// The asset's IRI identifier.
    pub iri: String,
    /// A content hash of the asset content.
    pub hash: u64,
}

/// An opaque handle to a chemical species (T33).
///
/// A species is a distinct chemical entity (e.g. H₂O, NaCl, sucrose).
/// The handle carries an IRI and a content hash for provenance. Scripts
/// do not see the full species definition — they reference it by handle
/// and the host resolves it via `field.sample()` or `law.apply()`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SpeciesRef {
    /// The species' IRI identifier (e.g. `qudt:CHEBI_17716` for sucrose).
    pub iri: String,
    /// A content hash of the species definition (for provenance).
    pub hash: u64,
}

/// A mixture of chemical species with composition data (T33).
///
/// Solubility-as-boolean cannot express oil/water. A mixture carries mole
/// fractions (or mass fractions) for each species, plus phase information
/// and miscibility data.
#[derive(Debug, Clone, PartialEq)]
pub struct Mixture {
    /// The mixture's IRI identifier (optional — anonymous mixtures are
    /// allowed).
    pub iri: Option<String>,
    /// Components: species handle + mole fraction (0.0–1.0).
    /// Mole fractions should sum to 1.0 for a closed mixture, but this
    /// is not enforced at construction — the host's `law.apply()` can
    /// check conservation.
    pub components: Vec<(SpeciesRef, f64)>,
    /// The phase of this mixture: solid, liquid, gas, plasma, or
    /// supercritical.
    pub phase: MixturePhase,
    /// Miscibility with other mixtures. `Miscible` means fully mixable,
    /// `Immiscible` means forms separate layers, `Partial` means limited
    /// solubility.
    pub miscibility: Miscibility,
}

/// Phase of a mixture (T33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MixturePhase {
    Solid,
    Liquid,
    Gas,
    Plasma,
    Supercritical,
}

/// Miscibility between mixtures (T33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Miscibility {
    /// Fully mixable in all proportions.
    Miscible,
    /// Forms separate layers (e.g. oil and water).
    Immiscible,
    /// Limited solubility — dissolves up to a saturation point.
    Partial,
}

/// A conservation law check result (T34).
///
/// When a law transforms a mixture (or any state with conserved quantities),
/// the host's `conservation_check` method returns this value to indicate
/// whether the transformation preserves the conserved quantity.
#[derive(Debug, Clone, PartialEq)]
pub struct ConservationResult {
    /// The conserved quantity being checked: "mass", "mole", "energy",
    /// "charge", "momentum", or "angular_momentum".
    pub quantity: ConservationQuantity,
    /// The value before the transformation.
    pub before: f64,
    /// The value after the transformation.
    pub after: f64,
    /// Whether the quantity is conserved (within tolerance).
    pub conserved: bool,
    /// The tolerance used for the check (absolute).
    pub tolerance: f64,
}

/// The conserved quantity being checked (T34).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConservationQuantity {
    /// Mass (kg).
    Mass,
    /// Moles (mol).
    Mole,
    /// Energy (J).
    Energy,
    /// Electric charge (C).
    Charge,
    /// Linear momentum (kg·m/s).
    Momentum,
    /// Angular momentum (kg·m²/s).
    AngularMomentum,
}

/// A causal relation between two events in spacetime (T35).
///
/// Given two events (Instant + Pose), their separation determines whether
/// one can causally influence the other. The light cone divides spacetime
/// into:
/// - **Timelike**: inside the cone — subluminal signal can connect them
/// - **Lightlike (null)**: on the cone — only light can connect them
/// - **Spacelike**: outside the cone — no causal connection possible
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CausalRelation {
    /// Inside the light cone — a subluminal signal can connect the events.
    Timelike,
    /// On the light cone — only a light signal can connect the events.
    Lightlike,
    /// Outside the light cone — no causal connection is possible.
    Spacelike,
}

impl CausalRelation {
    /// Returns true if the earlier event can causally influence the later.
    pub fn allows_causation(self) -> bool {
        matches!(self, CausalRelation::Timelike | CausalRelation::Lightlike)
    }

    /// Returns true if the events are causally disconnected.
    pub fn is_causally_disconnected(self) -> bool {
        matches!(self, CausalRelation::Spacelike)
    }
}

/// Four-bit disclosure boundary (T56). Each bit is independent.
///
/// `.gitignore` is publication only. This struct tracks all four
/// dimensions of disclosure control:
/// - **Publication**: visible in public outputs (reports, UI).
/// - **Replication**: may be copied to other nodes/stores.
/// - **Agency**: may be acted upon by agents (inference, hooks).
/// - **Exfiltration**: may leave the principal's trust boundary.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DisclosureBoundary {
    /// Publication: visible in public outputs (reports, UI).
    pub publication: bool,
    /// Replication: may be copied to other nodes/stores.
    pub replication: bool,
    /// Agency: may be acted upon by agents (inference, hooks).
    pub agency: bool,
    /// Exfiltration: may leave the principal's trust boundary.
    pub exfiltration: bool,
}

impl DisclosureBoundary {
    /// All four bits false — no disclosure allowed.
    pub fn none() -> Self {
        Self::default()
    }

    /// Only publication is true — visible but not replicable,
    /// actionable, or exfiltrable.
    pub fn public_only() -> Self {
        Self {
            publication: true,
            ..Self::default()
        }
    }

    /// All four bits true — full disclosure.
    pub fn full() -> Self {
        Self {
            publication: true,
            replication: true,
            agency: true,
            exfiltration: true,
        }
    }

    /// Returns the four bits as `[publication, replication, agency, exfiltration]`.
    pub fn as_bits(&self) -> [bool; 4] {
        [
            self.publication,
            self.replication,
            self.agency,
            self.exfiltration,
        ]
    }
}

/// A worldline: a continuant through Instant × Pose (T6).
///
/// Kills UUID-as-identity. A worldline is the identity of a thing that
/// persists through time, anchored to its spatiotemporal trajectory.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WorldLine {
    /// Stable IRI for this worldline.
    pub iri: String,
    /// The principal or observer DID that asserted this worldline.
    pub asserted_by: String,
    /// Creation instant (Unix secs).
    pub created_at: i64,
}

/// A user-defined enum value (T9). Carries the enum name, variant name,
/// and optional payload values. Unit variants have an empty payload.
#[derive(Debug, Clone, PartialEq)]
pub struct EnumValue {
    pub enum_name: String,
    pub variant_name: String,
    pub payload: Vec<Value>,
}

impl EnumValue {
    /// Unit value.
    pub fn unit(enum_name: &str, variant_name: &str) -> Self {
        Self {
            enum_name: enum_name.to_string(),
            variant_name: variant_name.to_string(),
            payload: Vec::new(),
        }
    }

    /// Builder — sets payload.
    pub fn with_payload(enum_name: &str, variant_name: &str, payload: Vec<Value>) -> Self {
        Self {
            enum_name: enum_name.to_string(),
            variant_name: variant_name.to_string(),
            payload,
        }
    }
}

/// An opaque 48-byte handle to a Super-Quin / NQuin (T7).
///
/// Scripts do not see the raw `subject`/`predicate`/`object`/`context`/
/// `metadata`/`parity` fields. The handle is a content-addressed reference
/// that the host resolves. This replaces `Value::Quin { s, p, o, c }` as
/// the preferred representation — `Quin` remains for backward compatibility
/// but new code should use `QuinRef`.
///
/// The 6 × `u64` fields are the full NQuin payload (subject, predicate,
/// object, context, metadata, parity) but they are opaque to scripts —
/// the `as_quin_ref()` accessor returns the handle, not the fields.
/// Host code can access the raw fields via `raw_fields()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QuinRef {
    /// Opaque payload — 6 × u64 = 48 bytes. Scripts must not access this
    /// directly. The host resolves the handle to graph data.
    payload: [u64; 6],
}

impl QuinRef {
    /// Create a QuinRef from raw NQuin fields (host-side only).
    pub fn from_raw(
        subject: u64,
        predicate: u64,
        object: u64,
        context: u64,
        metadata: u64,
        parity: u64,
    ) -> Self {
        Self {
            payload: [subject, predicate, object, context, metadata, parity],
        }
    }

    /// Create a QuinRef from a `Value::Quin` (which has 4 fields; metadata
    /// and parity are computed).
    pub fn from_quin(subject: u64, predicate: u64, object: u64, context: u64) -> Self {
        let metadata = 0u64;
        let parity = subject ^ predicate ^ object ^ context ^ metadata;
        Self::from_raw(subject, predicate, object, context, metadata, parity)
    }

    /// Access the raw 6 × u64 payload (host-side only). Scripts never
    /// see this — it's for the host to resolve the handle to graph data.
    pub fn raw_fields(&self) -> [u64; 6] {
        self.payload
    }

    /// The content hash of this QuinRef — used for deduplication and
    /// provenance tracking. Position-dependent (FNV-1a style).
    pub fn content_hash(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for &v in &self.payload {
            h ^= v;
            h = h.wrapping_mul(0x100000001b3);
        }
        h
    }
}

/// Boxed RDF-star reified quad keeping `Value` compact while preserving full `Value` terms.
#[derive(Debug, Clone, PartialEq)]
pub struct ReifiedQuad {
    pub s: Value,
    pub p: Value,
    pub o: Value,
    pub r: Value,
}

/// Boxed payload for a non-capturing lambda expression.
#[derive(Debug, Clone, PartialEq)]
pub struct LambdaValue {
    pub params: Vec<String>,
    pub body: crate::ast::Expr,
}

/// Boxed payload for a credentialed disclosure refusal (T55).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DisclosureDeniedInfo {
    pub capability: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    I64(i64),
    U64(u64),
    F64(f64),
    String(String),
    Iri(String),
    Blank(String),
    Prefixed(Box<(String, String)>),
    Var(String),
    List(Vec<Value>),
    Record(BTreeMap<String, Value>),
    Triple(Box<Value>, Box<Value>, Box<Value>),
    Reified(Box<ReifiedQuad>),
    Receipt,
    Ok(Box<Value>),
    Err(Box<Value>),
    // ── T1–T6: Type lattice extensions ────────────────────────────────
    /// A point in time with scale, exact secs+nanos, and optional seal (T1).
    Instant(Box<Instant>),
    /// An exact duration: secs + nanos (T2).
    Duration(Duration),
    /// A physical quantity with a required unit IRI (T3).
    Quantity(Box<Quantity>),
    /// A reference frame: origin + basis (T4).
    Frame(Box<Frame>),
    /// A pose within a frame (T4).
    Pose(Box<Pose>),
    /// A transform: translate/rotate/scale/skew (T4).
    Transform(Box<Transform>),
    /// An opaque handle to a sampled field (T5).
    FieldRef(Box<FieldRef>),
    /// An opaque handle to a material signature (T5).
    MaterialRef(Box<MaterialRef>),
    /// An opaque handle to a 10D tensor on the host (T52).
    TensorRef(TensorRef),
    /// An opaque handle to a geometry asset on the host (T52).
    GeometryRef(GeometryRef),
    /// An opaque handle to a digital asset on the host (T52).
    AssetRef(Box<AssetRef>),
    /// A worldline: continuant through Instant × Pose (T6).
    WorldLine(Box<WorldLine>),
    /// An opaque 48-byte handle to a Super-Quin (T7). Scripts do not see
    /// the raw s/p/o/c/metadata/parity fields.
    QuinRef(Box<QuinRef>),
    /// A user-defined enum value (T9).
    Enum(Box<EnumValue>),
    /// Non-capturing lambda (body is AST; eval uses a fresh env of params only).
    Lambda(Box<LambdaValue>),
    /// A chemical species reference (T33).
    SpeciesRef(Box<SpeciesRef>),
    /// A mixture of chemical species with composition data (T33).
    Mixture(Box<Mixture>),
    /// A conservation law check result (T34).
    Conservation(Box<ConservationResult>),
    /// A causal relation between two events (T35).
    Causal(CausalRelation),
    /// A credentialed disclosure refusal (T55). The agent/host refused
    /// to disclose content because the requester lacks the required
    /// capability, consent, or authority. This is a first-class rights
    /// enforcement value, not a "file not found" error.
    DisclosureDenied(Box<DisclosureDeniedInfo>),
    /// Four-bit disclosure boundary (T56). Each bit is independent:
    /// publication, replication, agency, exfiltration.
    DisclosureBoundary(DisclosureBoundary),
}

const _: () = assert!(std::mem::size_of::<Value>() <= 32);

impl Value {
    /// Construct a boxed [`Value::Instant`].
    #[inline]
    pub fn instant(inst: Instant) -> Self {
        Self::Instant(Box::new(inst))
    }

    /// Construct a boxed [`Value::QuinRef`].
    #[inline]
    pub fn quin_ref(q: QuinRef) -> Self {
        Self::QuinRef(Box::new(q))
    }

    /// Construct a boxed [`Value::Prefixed`].
    #[inline]
    pub fn prefixed(prefix: impl Into<String>, local: impl Into<String>) -> Self {
        Self::Prefixed(Box::new((prefix.into(), local.into())))
    }

    /// Construct a boxed [`Value::Quantity`].
    #[inline]
    pub fn quantity(q: Quantity) -> Self {
        Self::Quantity(Box::new(q))
    }

    /// Construct a boxed [`Value::Reified`].
    #[inline]
    pub fn reified(s: Value, p: Value, o: Value, r: Value) -> Self {
        Self::Reified(Box::new(ReifiedQuad { s, p, o, r }))
    }

    /// Construct a boxed [`Value::Lambda`].
    #[inline]
    pub fn lambda(params: Vec<String>, body: crate::ast::Expr) -> Self {
        Self::Lambda(Box::new(LambdaValue { params, body }))
    }

    /// Construct a boxed [`Value::DisclosureDenied`].
    #[inline]
    pub fn disclosure_denied(capability: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::DisclosureDenied(Box::new(DisclosureDeniedInfo {
            capability: capability.into(),
            reason: reason.into(),
        }))
    }

    /// Construct canonical `Option::None` as `Value::Enum(EnumValue::unit("Option", "None"))`.
    #[inline]
    pub fn option_none() -> Self {
        Self::Enum(Box::new(EnumValue::unit("Option", "None")))
    }

    /// Construct canonical `Option::Some(v)` as `Value::Enum(EnumValue::with_payload("Option", "Some", vec![v]))`.
    #[inline]
    pub fn option_some(v: Value) -> Self {
        Self::Enum(Box::new(EnumValue::with_payload("Option", "Some", vec![v])))
    }

    /// Returns `true` when this value is `Option::None`.
    #[inline]
    pub fn is_option_none(&self) -> bool {
        matches!(
            self,
            Value::Enum(e)
                if e.enum_name == "Option"
                    && e.variant_name == "None"
                    && e.payload.is_empty()
        )
    }

    /// Extract the inner payload when this value is `Option::Some(v)`.
    #[inline]
    pub fn as_option_some(&self) -> Option<&Value> {
        match self {
            Value::Enum(e)
                if e.enum_name == "Option"
                    && e.variant_name == "Some"
                    && e.payload.len() == 1 =>
            {
                Some(&e.payload[0])
            }
            _ => None,
        }
    }

    /// Extract prefix and local name if this value is `Value::Prefixed`.
    #[inline]
    pub fn as_prefixed(&self) -> Option<(&str, &str)> {
        match self {
            Value::Prefixed(pair) => Some((pair.0.as_str(), pair.1.as_str())),
            _ => None,
        }
    }

    /// `true` when truthy.
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Null => false,
            Value::I64(0) | Value::U64(0) => false,
            Value::Enum(e)
                if e.enum_name == "Option"
                    && e.variant_name == "None"
                    && e.payload.is_empty() =>
            {
                false
            }
            // A disclosure denial is falsy — the disclosure did not happen.
            Value::DisclosureDenied(_) => false,
            _ => true,
        }
    }

    /// `f64` form.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::I64(n) => Some(*n as f64),
            Value::U64(n) => Some(*n as f64),
            Value::F64(n) => Some(*n),
            Value::Quantity(q) => Some(q.value),
            _ => None,
        }
    }

    /// `i64` form.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::I64(n) => Some(*n),
            Value::U64(n) if *n <= i64::MAX as u64 => Some(*n as i64),
            Value::F64(n) if n.fract() == 0.0 => Some(*n as i64),
            _ => None,
        }
    }

    /// Extract a string slice if this value is a `String` or `Iri`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) | Value::Iri(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Extract an Instant if this value is one.
    pub fn as_instant(&self) -> Option<&Instant> {
        match self {
            Value::Instant(i) => Some(i),
            _ => None,
        }
    }

    /// Extract a Duration if this value is one.
    pub fn as_duration(&self) -> Option<&Duration> {
        match self {
            Value::Duration(d) => Some(d),
            _ => None,
        }
    }

    /// Extract a Quantity if this value is one.
    pub fn as_quantity(&self) -> Option<&Quantity> {
        match self {
            Value::Quantity(q) => Some(q),
            _ => None,
        }
    }

    /// Extract a Frame if this value is one.
    pub fn as_frame(&self) -> Option<&Frame> {
        match self {
            Value::Frame(f) => Some(f),
            _ => None,
        }
    }

    /// Extract a Pose if this value is one.
    pub fn as_pose(&self) -> Option<&Pose> {
        match self {
            Value::Pose(p) => Some(p),
            _ => None,
        }
    }

    /// Extract a Transform if this value is one.
    pub fn as_transform(&self) -> Option<&Transform> {
        match self {
            Value::Transform(t) => Some(t),
            _ => None,
        }
    }

    /// Extract a FieldRef if this value is one.
    pub fn as_field_ref(&self) -> Option<&FieldRef> {
        match self {
            Value::FieldRef(f) => Some(f),
            _ => None,
        }
    }

    /// Extract a MaterialRef if this value is one.
    pub fn as_material_ref(&self) -> Option<&MaterialRef> {
        match self {
            Value::MaterialRef(m) => Some(m),
            _ => None,
        }
    }

    /// Extract a TensorRef if this value is one (T52).
    pub fn as_tensor_ref(&self) -> Option<&TensorRef> {
        match self {
            Value::TensorRef(t) => Some(t),
            _ => None,
        }
    }

    /// Extract a GeometryRef if this value is one (T52).
    pub fn as_geometry_ref(&self) -> Option<&GeometryRef> {
        match self {
            Value::GeometryRef(g) => Some(g),
            _ => None,
        }
    }

    /// Extract an AssetRef if this value is one (T52).
    pub fn as_asset_ref(&self) -> Option<&AssetRef> {
        match self {
            Value::AssetRef(a) => Some(a),
            _ => None,
        }
    }

    /// Extract a WorldLine if this value is one.
    pub fn as_worldline(&self) -> Option<&WorldLine> {
        match self {
            Value::WorldLine(w) => Some(w),
            _ => None,
        }
    }

    /// Extract a QuinRef if this value is one (T7).
    pub fn as_quin_ref(&self) -> Option<&QuinRef> {
        match self {
            Value::QuinRef(q) => Some(q),
            _ => None,
        }
    }

    /// Extract an EnumValue if this value is one (T9).
    pub fn as_enum(&self) -> Option<&EnumValue> {
        match self {
            Value::Enum(e) => Some(e),
            _ => None,
        }
    }

    /// Extract a SpeciesRef if this value is one (T33).
    pub fn as_species_ref(&self) -> Option<&SpeciesRef> {
        match self {
            Value::SpeciesRef(s) => Some(s),
            _ => None,
        }
    }

    /// Extract a Mixture if this value is one (T33).
    pub fn as_mixture(&self) -> Option<&Mixture> {
        match self {
            Value::Mixture(m) => Some(m),
            _ => None,
        }
    }

    /// Extract a ConservationResult if this value is one (T34).
    pub fn as_conservation(&self) -> Option<&ConservationResult> {
        match self {
            Value::Conservation(c) => Some(c),
            _ => None,
        }
    }

    /// Extract a CausalRelation if this value is one (T35).
    pub fn as_causal(&self) -> Option<CausalRelation> {
        match self {
            Value::Causal(c) => Some(*c),
            _ => None,
        }
    }

    /// Extract a DisclosureDenied if this value is one (T55).
    /// Returns (capability, reason).
    pub fn as_disclosure_denied(&self) -> Option<(&str, &str)> {
        match self {
            Value::DisclosureDenied(info) => {
                Some((info.capability.as_str(), info.reason.as_str()))
            }
            _ => None,
        }
    }

    /// Extract a DisclosureBoundary if this value is one (T56).
    pub fn as_disclosure_boundary(&self) -> Option<&DisclosureBoundary> {
        match self {
            Value::DisclosureBoundary(b) => Some(b),
            _ => None,
        }
    }
}

// ── Convenience constructors ───────────────────────────────────────────────

impl Instant {
    /// Unix timestamp.
    pub fn unix(secs: i64, nanos: u32) -> Self {
        Self {
            scale: TimeScale::Unix,
            secs,
            nanos,
            frame: None,
            seal: None,
        }
    }

    /// Monotonic timestamp.
    pub fn monotonic(nanos: u64) -> Self {
        Self {
            scale: TimeScale::Monotonic,
            secs: (nanos / 1_000_000_000) as i64,
            nanos: (nanos % 1_000_000_000) as u32,
            frame: None,
            seal: None,
        }
    }
}

impl Duration {
    /// Constructs from secs.
    pub fn from_secs(secs: i64) -> Self {
        Self { secs, nanos: 0 }
    }

    /// Constructs from nanos.
    pub fn from_nanos(nanos: i64) -> Self {
        Self {
            secs: nanos / 1_000_000_000,
            nanos: (nanos % 1_000_000_000) as u32,
        }
    }

    /// Total nanoseconds (may overflow for very large durations).
    pub fn total_nanos(&self) -> i128 {
        self.secs as i128 * 1_000_000_000 + self.nanos as i128
    }
}

impl std::fmt::Display for Duration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.secs == 0 && self.nanos % 1_000_000 == 0 {
            write!(f, "{}ms", self.nanos / 1_000_000)
        } else if self.nanos == 0 {
            write!(f, "{}s", self.secs)
        } else {
            write!(f, "{}.{:09}s", self.secs, self.nanos)
        }
    }
}

impl Quantity {
    /// Creates a new `Quantity`.
    pub fn new(value: f64, unit: &str) -> Self {
        Self {
            value,
            unit: unit.to_string(),
        }
    }

    /// Dimensionless quantity.
    pub fn dimensionless(value: f64) -> Self {
        Self {
            value,
            unit: String::new(),
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::I64(n) => write!(f, "{n}"),
            Value::U64(n) => write!(f, "{n}"),
            Value::F64(n) => write!(f, "{n}"),
            Value::String(s) => write!(f, "\"{s}\""),
            Value::Iri(s) => write!(f, "<{s}>"),
            Value::Blank(s) => write!(f, "_:{s}"),
            Value::Prefixed(pair) => write!(f, "{}:{}", pair.0, pair.1),
            Value::Var(s) => write!(f, "?{s}"),
            Value::List(xs) => {
                write!(f, "[")?;
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{x}")?;
                }
                write!(f, "]")
            }
            Value::Record(map) => {
                if let Some(Value::String(hex)) = map.get("hex") {
                    if hex.starts_with('#') {
                        if let Some(Value::String(space)) = map.get("space") {
                            if space == "srgb" {
                                return write!(f, "{hex}");
                            }
                        }
                    }
                }
                write!(f, "{{")?;
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                write!(f, "}}")
            }
            Value::Quantity(q) => {
                if q.value.fract() == 0.0 && q.value.abs() < 1e15 {
                    write!(f, "{}{}", q.value as i64, q.unit)
                } else {
                    write!(f, "{}{}", q.value, q.unit)
                }
            }
            Value::Duration(d) => write!(f, "{d}"),
            Value::Instant(i) => {
                if i.secs == 0 && i.nanos % 1_000_000 == 0 {
                    write!(f, "{}ms", i.nanos / 1_000_000)
                } else if i.nanos == 0 {
                    write!(f, "{}s", i.secs)
                } else {
                    write!(f, "{}.{:09}s", i.secs, i.nanos)
                }
            }
            Value::Ok(v) => write!(f, "Ok({v})"),
            Value::Err(v) => write!(f, "Err({v})"),
            Value::Enum(e)
                if e.enum_name == "Option"
                    && e.variant_name == "None"
                    && e.payload.is_empty() =>
            {
                write!(f, "None")
            }
            Value::Enum(e)
                if e.enum_name == "Option"
                    && e.variant_name == "Some"
                    && e.payload.len() == 1 =>
            {
                write!(f, "Some({})", e.payload[0])
            }
            Value::Receipt => write!(f, "receipt"),
            other => write!(f, "{other:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_unix_constructor() {
        let i = Instant::unix(1000, 500_000);
        assert_eq!(i.scale, TimeScale::Unix);
        assert_eq!(i.secs, 1000);
        assert_eq!(i.nanos, 500_000);
        assert!(i.seal.is_none());
    }

    #[test]
    fn instant_monotonic_constructor() {
        let i = Instant::monotonic(1_500_000_000);
        assert_eq!(i.scale, TimeScale::Monotonic);
        assert_eq!(i.secs, 1);
        assert_eq!(i.nanos, 500_000_000);
    }

    #[test]
    fn duration_from_secs() {
        let d = Duration::from_secs(60);
        assert_eq!(d.secs, 60);
        assert_eq!(d.nanos, 0);
    }

    #[test]
    fn duration_from_nanos() {
        let d = Duration::from_nanos(1_500_000_000);
        assert_eq!(d.secs, 1);
        assert_eq!(d.nanos, 500_000_000);
    }

    #[test]
    fn duration_total_nanos() {
        let d = Duration {
            secs: 2,
            nanos: 500_000_000,
        };
        assert_eq!(d.total_nanos(), 2_500_000_000);
    }

    #[test]
    fn quantity_dimensionless() {
        let q = Quantity::dimensionless(42.0);
        assert_eq!(q.value, 42.0);
        assert_eq!(q.unit, "");
    }

    #[test]
    fn quantity_with_unit() {
        let q = Quantity::new(101.325, "qudt:KiloPascal");
        assert_eq!(q.value, 101.325);
        assert_eq!(q.unit, "qudt:KiloPascal");
    }

    #[test]
    fn value_size_at_most_32_bytes() {
        assert!(
            std::mem::size_of::<Value>() <= 32,
            "Value grew to {} bytes",
            std::mem::size_of::<Value>()
        );
    }

    #[test]
    fn value_instant_extract() {
        let v = Value::instant(Instant::unix(100, 0));
        let i = v.as_instant().unwrap();
        assert_eq!(i.secs, 100);
    }

    #[test]
    fn value_duration_extract() {
        let v = Value::Duration(Duration::from_secs(30));
        let d = v.as_duration().unwrap();
        assert_eq!(d.secs, 30);
    }

    #[test]
    fn value_quantity_extract() {
        let v = Value::quantity(Quantity::new(1.0, "qudt:Meter"));
        let q = v.as_quantity().unwrap();
        assert_eq!(q.unit, "qudt:Meter");
    }

    #[test]
    fn value_quantity_as_f64() {
        let v = Value::quantity(Quantity::new(42.5, "qudt:KiloPascal"));
        assert_eq!(v.as_f64(), Some(42.5));
    }

    #[test]
    fn value_frame_extract() {
        let f = Frame {
            origin: vec![0.0, 0.0, 0.0],
            basis: vec![],
            parent: None,
        };
        let v = Value::Frame(Box::new(f));
        assert!(v.as_frame().is_some());
    }

    #[test]
    fn value_pose_extract() {
        let p = Pose {
            position: vec![1.0, 2.0, 3.0],
            orientation: vec![1.0, 0.0, 0.0, 0.0],
            frame: None,
        };
        let v = Value::Pose(Box::new(p));
        assert!(v.as_pose().is_some());
    }

    #[test]
    fn value_transform_extract() {
        let t = Transform {
            translate: vec![1.0, 0.0],
            rotate: vec![0.0],
            scale: vec![1.0, 1.0],
            skew: vec![0.0, 0.0],
        };
        let v = Value::Transform(Box::new(t));
        assert!(v.as_transform().is_some());
    }

    #[test]
    fn value_field_ref_extract() {
        let f = FieldRef {
            iri: "field:ambient_pressure".to_string(),
            hash: 0xDEAD_BEEF,
        };
        let v = Value::FieldRef(Box::new(f));
        let fr = v.as_field_ref().unwrap();
        assert_eq!(fr.iri, "field:ambient_pressure");
    }

    #[test]
    fn value_material_ref_extract() {
        let m = MaterialRef {
            iri: "material:sucrose".to_string(),
            hash: 0xCAFEBABE,
        };
        let v = Value::MaterialRef(Box::new(m));
        let mr = v.as_material_ref().unwrap();
        assert_eq!(mr.iri, "material:sucrose");
    }

    // ── T52: Heavy returns as opaque handles ──────────────────────────

    #[test]
    fn t52_tensor_ref_construction_and_extract() {
        let t = TensorRef {
            handle: 42,
            hash: 0xABCD,
        };
        let v = Value::TensorRef(t);
        let tr = v.as_tensor_ref().unwrap();
        assert_eq!(tr.handle, 42);
        assert_eq!(tr.hash, 0xABCD);
    }

    #[test]
    fn t52_geometry_ref_construction_and_extract() {
        let g = GeometryRef {
            handle: 7,
            hash: 0x1234,
        };
        let v = Value::GeometryRef(g);
        let gr = v.as_geometry_ref().unwrap();
        assert_eq!(gr.handle, 7);
        assert_eq!(gr.hash, 0x1234);
    }

    #[test]
    fn t52_asset_ref_construction_and_extract() {
        let a = AssetRef {
            iri: "asset:model.glb".to_string(),
            hash: 0xBEEF,
        };
        let v = Value::AssetRef(Box::new(a));
        let ar = v.as_asset_ref().unwrap();
        assert_eq!(ar.iri, "asset:model.glb");
        assert_eq!(ar.hash, 0xBEEF);
    }

    #[test]
    fn t52_extract_returns_none_on_wrong_type() {
        let v = Value::I64(42);
        assert!(v.as_tensor_ref().is_none());
        assert!(v.as_geometry_ref().is_none());
        assert!(v.as_asset_ref().is_none());
    }

    #[test]
    fn t52_tensor_ref_equality() {
        let t1 = TensorRef {
            handle: 1,
            hash: 100,
        };
        let t2 = TensorRef {
            handle: 1,
            hash: 100,
        };
        let t3 = TensorRef {
            handle: 2,
            hash: 100,
        };
        assert_eq!(t1, t2);
        assert_ne!(t1, t3);
    }

    #[test]
    fn value_worldline_extract() {
        let w = WorldLine {
            iri: "worldline:observer-1".to_string(),
            asserted_by: "did:qualia:root:alice".to_string(),
            created_at: 1000,
        };
        let v = Value::WorldLine(Box::new(w));
        let wl = v.as_worldline().unwrap();
        assert_eq!(wl.iri, "worldline:observer-1");
    }

    #[test]
    fn value_quantity_truthy() {
        // A quantity with non-zero value is truthy.
        let v = Value::quantity(Quantity::new(0.0, "qudt:Meter"));
        // Zero quantity — is_truthy returns true for non-I64/U64/Null/Bool(false).
        assert!(v.is_truthy());
    }

    // ── T7: QuinRef ──────────────────────────────────────────────────────

    #[test]
    fn quin_ref_from_raw() {
        let q = QuinRef::from_raw(1, 2, 3, 4, 5, 6);
        let fields = q.raw_fields();
        assert_eq!(fields, [1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn quin_ref_from_quin_computes_parity() {
        let q = QuinRef::from_quin(10, 20, 30, 40);
        let fields = q.raw_fields();
        // metadata = 0, parity = 10 ^ 20 ^ 30 ^ 40 ^ 0 = 10 ^ 20 ^ 30 ^ 40
        assert_eq!(fields[0], 10);
        assert_eq!(fields[1], 20);
        assert_eq!(fields[2], 30);
        assert_eq!(fields[3], 40);
        assert_eq!(fields[4], 0); // metadata
        assert_eq!(fields[5], 10 ^ 20 ^ 30 ^ 40); // parity
    }

    #[test]
    fn quin_ref_content_hash_deterministic() {
        let q1 = QuinRef::from_raw(1, 2, 3, 4, 5, 6);
        let q2 = QuinRef::from_raw(1, 2, 3, 4, 5, 6);
        assert_eq!(q1.content_hash(), q2.content_hash());
    }

    #[test]
    fn quin_ref_different_payloads_different_hash() {
        let q1 = QuinRef::from_raw(1, 2, 3, 4, 5, 6);
        let q2 = QuinRef::from_raw(6, 5, 4, 3, 2, 1);
        assert_ne!(q1.content_hash(), q2.content_hash());
    }

    #[test]
    fn value_quin_ref_extract() {
        let q = QuinRef::from_raw(100, 200, 300, 400, 0, 0);
        let v = Value::quin_ref(q);
        let extracted = v.as_quin_ref().unwrap();
        assert_eq!(extracted.raw_fields(), [100, 200, 300, 400, 0, 0]);
    }

    #[test]
    fn value_quin_ref_is_copy() {
        let q = QuinRef::from_raw(1, 2, 3, 4, 5, 6);
        let v1 = Value::quin_ref(q);
        let v2 = v1.clone();
        // QuinRef is Copy — both should be equal.
        assert_eq!(v1, v2);
    }

    // ── T33: SpeciesRef + Mixture tests ───────────────────────────────

    #[test]
    fn value_species_ref_extract() {
        let s = SpeciesRef {
            iri: "qudt:CHEBI_17716".to_string(),
            hash: 0xCAFE_BABE,
        };
        let v = Value::SpeciesRef(Box::new(s));
        let sr = v.as_species_ref().unwrap();
        assert_eq!(sr.iri, "qudt:CHEBI_17716");
        assert_eq!(sr.hash, 0xCAFE_BABE);
    }

    #[test]
    fn value_species_ref_equality() {
        let s1 = SpeciesRef {
            iri: "qudt:CHEBI_15377".to_string(), // water
            hash: 1,
        };
        let s2 = SpeciesRef {
            iri: "qudt:CHEBI_15377".to_string(),
            hash: 1,
        };
        let s3 = SpeciesRef {
            iri: "qudt:CHEBI_17716".to_string(), // sucrose
            hash: 2,
        };
        assert_eq!(s1, s2);
        assert_ne!(s1, s3);
    }

    #[test]
    fn value_mixture_extract() {
        let water = SpeciesRef {
            iri: "qudt:CHEBI_15377".to_string(),
            hash: 1,
        };
        let ethanol = SpeciesRef {
            iri: "qudt:CHEBI_16236".to_string(),
            hash: 2,
        };
        let m = Mixture {
            iri: Some("mixture:water_ethanol".to_string()),
            components: vec![(water, 0.7), (ethanol, 0.3)],
            phase: MixturePhase::Liquid,
            miscibility: Miscibility::Miscible,
        };
        let v = Value::Mixture(Box::new(m));
        let mx = v.as_mixture().unwrap();
        assert_eq!(mx.components.len(), 2);
        assert_eq!(mx.phase, MixturePhase::Liquid);
        assert_eq!(mx.miscibility, Miscibility::Miscible);
        assert_eq!(mx.components[0].1, 0.7);
        assert_eq!(mx.components[1].1, 0.3);
    }

    #[test]
    fn value_mixture_oil_water_immiscible() {
        let oil = SpeciesRef {
            iri: "qudt:CHEBI_15889".to_string(),
            hash: 1,
        };
        let water = SpeciesRef {
            iri: "qudt:CHEBI_15377".to_string(),
            hash: 2,
        };
        let m = Mixture {
            iri: None,
            components: vec![(oil, 0.5), (water, 0.5)],
            phase: MixturePhase::Liquid,
            miscibility: Miscibility::Immiscible,
        };
        let v = Value::Mixture(Box::new(m));
        let mx = v.as_mixture().unwrap();
        assert_eq!(mx.miscibility, Miscibility::Immiscible);
        assert!(mx.iri.is_none());
    }

    #[test]
    fn value_mixture_partial_miscibility() {
        let salt = SpeciesRef {
            iri: "qudt:CHEBI_36757".to_string(),
            hash: 1,
        };
        let water = SpeciesRef {
            iri: "qudt:CHEBI_15377".to_string(),
            hash: 2,
        };
        let m = Mixture {
            iri: None,
            components: vec![(salt, 0.1), (water, 0.9)],
            phase: MixturePhase::Liquid,
            miscibility: Miscibility::Partial,
        };
        assert_eq!(m.miscibility, Miscibility::Partial);
    }

    #[test]
    fn value_mixture_phase_variants() {
        let s = SpeciesRef {
            iri: "qudt:CHEBI_15377".to_string(),
            hash: 1,
        };
        let solid = Mixture {
            iri: None,
            components: vec![(s.clone(), 1.0)],
            phase: MixturePhase::Solid,
            miscibility: Miscibility::Miscible,
        };
        let gas = Mixture {
            iri: None,
            components: vec![(s.clone(), 1.0)],
            phase: MixturePhase::Gas,
            miscibility: Miscibility::Miscible,
        };
        let plasma = Mixture {
            iri: None,
            components: vec![(s.clone(), 1.0)],
            phase: MixturePhase::Plasma,
            miscibility: Miscibility::Miscible,
        };
        let supercritical = Mixture {
            iri: None,
            components: vec![(s, 1.0)],
            phase: MixturePhase::Supercritical,
            miscibility: Miscibility::Miscible,
        };
        assert_ne!(solid.phase, gas.phase);
        assert_ne!(gas.phase, plasma.phase);
        assert_ne!(plasma.phase, supercritical.phase);
    }

    #[test]
    fn value_species_ref_not_mixture() {
        let s = SpeciesRef {
            iri: "qudt:CHEBI_15377".to_string(),
            hash: 1,
        };
        let v = Value::SpeciesRef(Box::new(s));
        assert!(v.as_mixture().is_none());
    }

    #[test]
    fn value_mixture_not_species_ref() {
        let m = Mixture {
            iri: None,
            components: vec![],
            phase: MixturePhase::Liquid,
            miscibility: Miscibility::Miscible,
        };
        let v = Value::Mixture(Box::new(m));
        assert!(v.as_species_ref().is_none());
    }

    // ── T34: Conservation tests ───────────────────────────────────────

    #[test]
    fn value_conservation_result_mass_conserved() {
        let r = ConservationResult {
            quantity: ConservationQuantity::Mass,
            before: 100.0,
            after: 100.0,
            conserved: true,
            tolerance: 1e-9,
        };
        let v = Value::Conservation(Box::new(r));
        let c = v.as_conservation().unwrap();
        assert_eq!(c.quantity, ConservationQuantity::Mass);
        assert!(c.conserved);
        assert!((c.before - c.after).abs() < c.tolerance);
    }

    #[test]
    fn value_conservation_result_energy_violated() {
        let r = ConservationResult {
            quantity: ConservationQuantity::Energy,
            before: 500.0,
            after: 499.5,
            conserved: false,
            tolerance: 1e-9,
        };
        let v = Value::Conservation(Box::new(r));
        let c = v.as_conservation().unwrap();
        assert!(!c.conserved);
        assert!((c.before - c.after).abs() > c.tolerance);
    }

    #[test]
    fn value_conservation_quantity_variants() {
        assert_ne!(ConservationQuantity::Mass, ConservationQuantity::Mole);
        assert_ne!(ConservationQuantity::Mole, ConservationQuantity::Energy);
        assert_ne!(ConservationQuantity::Energy, ConservationQuantity::Charge);
        assert_ne!(ConservationQuantity::Charge, ConservationQuantity::Momentum);
        assert_ne!(
            ConservationQuantity::Momentum,
            ConservationQuantity::AngularMomentum
        );
    }

    // ── T35: Causal relation tests ────────────────────────────────────

    #[test]
    fn value_causal_timelike_allows_causation() {
        let v = Value::Causal(CausalRelation::Timelike);
        let r = v.as_causal().unwrap();
        assert!(r.allows_causation());
        assert!(!r.is_causally_disconnected());
    }

    #[test]
    fn value_causal_lightlike_allows_causation() {
        let v = Value::Causal(CausalRelation::Lightlike);
        let r = v.as_causal().unwrap();
        assert!(r.allows_causation());
        assert!(!r.is_causally_disconnected());
    }

    #[test]
    fn value_causal_spacelike_disconnected() {
        let v = Value::Causal(CausalRelation::Spacelike);
        let r = v.as_causal().unwrap();
        assert!(!r.allows_causation());
        assert!(r.is_causally_disconnected());
    }

    #[test]
    fn value_causal_relation_equality() {
        assert_eq!(CausalRelation::Timelike, CausalRelation::Timelike);
        assert_ne!(CausalRelation::Timelike, CausalRelation::Lightlike);
        assert_ne!(CausalRelation::Lightlike, CausalRelation::Spacelike);
        assert_ne!(CausalRelation::Timelike, CausalRelation::Spacelike);
    }

    #[test]
    fn value_conservation_not_causal() {
        let r = ConservationResult {
            quantity: ConservationQuantity::Mass,
            before: 1.0,
            after: 1.0,
            conserved: true,
            tolerance: 1e-9,
        };
        let v = Value::Conservation(Box::new(r));
        assert!(v.as_causal().is_none());
    }

    #[test]
    fn value_causal_not_conservation() {
        let v = Value::Causal(CausalRelation::Timelike);
        assert!(v.as_conservation().is_none());
    }

    // ── T55: DisclosureDenied tests ───────────────────────────────────

    #[test]
    fn value_disclosure_denied_construction() {
        let v = Value::disclosure_denied("graph.query", "requester lacks consent");
        let (cap, reason) = v.as_disclosure_denied().unwrap();
        assert_eq!(cap, "graph.query");
        assert_eq!(reason, "requester lacks consent");
    }

    #[test]
    fn value_disclosure_denied_is_falsy() {
        let v = Value::disclosure_denied("graph.query", "denied");
        assert!(!v.is_truthy());
    }

    #[test]
    fn value_disclosure_denied_not_numeric() {
        let v = Value::disclosure_denied("x", "y");
        assert!(v.as_f64().is_none());
        assert!(v.as_i64().is_none());
    }

    #[test]
    fn value_disclosure_denied_not_other_type() {
        let v = Value::disclosure_denied("x", "y");
        assert!(v.as_causal().is_none());
        assert!(v.as_conservation().is_none());
        assert!(v.as_mixture().is_none());
    }

    // ── T56: DisclosureBoundary tests ─────────────────────────────────

    #[test]
    fn value_disclosure_boundary_default_is_none() {
        let b = DisclosureBoundary::default();
        assert_eq!(b.as_bits(), [false, false, false, false]);
    }

    #[test]
    fn value_disclosure_boundary_none() {
        let b = DisclosureBoundary::none();
        assert!(!b.publication);
        assert!(!b.replication);
        assert!(!b.agency);
        assert!(!b.exfiltration);
    }

    #[test]
    fn value_disclosure_boundary_public_only() {
        let b = DisclosureBoundary::public_only();
        assert!(b.publication);
        assert!(!b.replication);
        assert!(!b.agency);
        assert!(!b.exfiltration);
    }

    #[test]
    fn value_disclosure_boundary_full() {
        let b = DisclosureBoundary::full();
        assert!(b.publication);
        assert!(b.replication);
        assert!(b.agency);
        assert!(b.exfiltration);
    }

    #[test]
    fn value_disclosure_boundary_as_bits() {
        let b = DisclosureBoundary {
            publication: true,
            replication: false,
            agency: true,
            exfiltration: false,
        };
        assert_eq!(b.as_bits(), [true, false, true, false]);
    }

    #[test]
    fn value_disclosure_boundary_extract() {
        let b = DisclosureBoundary::public_only();
        let v = Value::DisclosureBoundary(b);
        let extracted = v.as_disclosure_boundary().unwrap();
        assert!(extracted.publication);
        assert!(!extracted.replication);
    }

    #[test]
    fn value_disclosure_boundary_equality() {
        let a = DisclosureBoundary {
            publication: true,
            replication: false,
            agency: true,
            exfiltration: false,
        };
        let b = DisclosureBoundary {
            publication: true,
            replication: false,
            agency: true,
            exfiltration: false,
        };
        let c = DisclosureBoundary::full();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn display_duration_as_ms() {
        assert_eq!(
            format!("{}", Value::Duration(Duration::from_nanos(500_000_000))),
            "500ms"
        );
    }

    #[test]
    fn display_quantity_keeps_unit() {
        assert_eq!(
            format!("{}", Value::quantity(Quantity::new(500.0, "ms"))),
            "500ms"
        );
    }

    #[test]
    fn display_srgb_color_as_hex() {
        let mut rec = BTreeMap::new();
        rec.insert("space".into(), Value::String("srgb".into()));
        rec.insert("hex".into(), Value::String("#ff2d95".into()));
        rec.insert("r".into(), Value::U64(255));
        rec.insert("g".into(), Value::U64(45));
        rec.insert("b".into(), Value::U64(149));
        rec.insert("a".into(), Value::U64(255));
        assert_eq!(format!("{}", Value::Record(rec)), "#ff2d95");
    }

    #[test]
    fn option_some_none_distinct_from_null_and_truthiness() {
        let none = Value::option_none();
        let some_null = Value::option_some(Value::Null);
        let some_zero = Value::option_some(Value::I64(0));
        assert!(none.is_option_none());
        assert!(!none.is_truthy());
        assert_ne!(none, Value::Null);
        assert_ne!(some_null, none);
        assert_ne!(some_null, Value::Null);
        assert!(some_null.is_truthy());
        assert!(some_zero.is_truthy());
        assert_eq!(some_null.as_option_some(), Some(&Value::Null));
        assert_eq!(format!("{none}"), "None");
        assert_eq!(format!("{some_zero}"), "Some(0)");
    }
}
