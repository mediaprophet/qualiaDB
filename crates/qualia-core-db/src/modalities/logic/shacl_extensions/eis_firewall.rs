//! Four-Way Identity Firewall (`EIS` = `qdb:EnumeratedIdentityState`) for v1.9.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Enforces the normative v1.9 Identity Firewall separating:
//! 1. [`IdentityFacetKind::InalienableHumanNature`] (`qdb:InalienableHumanNature`)
//! 2. [`IdentityFacetKind::CohortSamenessAttribute`] (`qdb:CohortSamenessAttribute`)
//! 3. [`IdentityFacetKind::EnumeratedIdentityState`] (`qdb:EnumeratedIdentityState`, `EIS`)
//! 4. [`IdentityFacetKind::IdentifierInstrument`] (`qdb:IdentifierInstrument`)
//!
//! All runtime validation functions are strictly **zero-heap** (bounded slices in,
//! scalar/enum verdicts out) to satisfy Tier-1 Prolog Sentinel hot-path invariants.

use super::identity::{
    validate_enumerated_identity, CryptoScheme, IdentifierBinding, IdentityValidation,
};

/// Canonical v1.9 IRI for `qdb:InalienableHumanNature`.
pub const IRI_INALIENABLE_HUMAN_NATURE: &str =
    "https://ns.civics.au/qualiadb/core#InalienableHumanNature";
/// Canonical v1.9 IRI for `qdb:CohortSamenessAttribute`.
pub const IRI_COHORT_SAMENESS_ATTRIBUTE: &str =
    "https://ns.civics.au/qualiadb/core#CohortSamenessAttribute";
/// Canonical v1.9 IRI for `qdb:EnumeratedIdentityState` (`EIS`).
pub const IRI_ENUMERATED_IDENTITY_STATE: &str =
    "https://ns.civics.au/qualiadb/core#EnumeratedIdentityState";
/// Canonical v1.9 IRI for `qdb:IdentifierInstrument`.
pub const IRI_IDENTIFIER_INSTRUMENT: &str =
    "https://ns.civics.au/qualiadb/core#IdentifierInstrument";
/// Canonical directional relation binding an `IdentifierInstrument` without capture.
pub const IRI_IDENTIFIES_VIA_INSTRUMENT: &str =
    "https://ns.civics.au/qualiadb/relations#identifiesViaInstrument";
/// Canonical Webizen Informatics Fiduciary class IRI.
pub const IRI_INFORMATICS_FIDUCIARY: &str =
    "https://ns.civics.au/webizen/fiduciary#InformaticsFiduciary";

/// Four-way identity polysemy firewall decomposition (Lexicon v1.9 §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdentityFacetKind {
    /// Non-capturable living personhood & human dignity (UDHR/ICCPR/ICESCR/CRC).
    InalienableHumanNature,
    /// Time-bounded shared role, trait, or organizational cohort affiliation.
    CohortSamenessAttribute,
    /// Sole valid technical state definition of identity (`EIS`).
    EnumeratedIdentityState,
    /// Revocable technical handle, keypair, credential, or `did:qi`/`did:q42` instrument.
    IdentifierInstrument,
}

impl IdentityFacetKind {
    /// Canonical v1.9 RDFS class IRI.
    #[inline]
    pub const fn rdf_class_iri(self) -> &'static str {
        match self {
            Self::InalienableHumanNature => IRI_INALIENABLE_HUMAN_NATURE,
            Self::CohortSamenessAttribute => IRI_COHORT_SAMENESS_ATTRIBUTE,
            Self::EnumeratedIdentityState => IRI_ENUMERATED_IDENTITY_STATE,
            Self::IdentifierInstrument => IRI_IDENTIFIER_INSTRUMENT,
        }
    }

    /// True if this facet represents non-capturable living human nature.
    #[inline]
    pub const fn is_non_capturable_personhood(self) -> bool {
        matches!(self, Self::InalienableHumanNature)
    }
}

/// Zero-heap input record for the v1.9 4-way `EIS` Identity Firewall validator.
#[derive(Debug, Clone, Copy)]
pub struct EisFirewallInput<'a> {
    /// Cryptographic `IdentifierInstrument` bindings supporting this `EIS`.
    pub bindings: &'a [IdentifierBinding],
    /// Number of associated agent- or entity-centric datasets (`>= 1` required).
    pub entity_dataset_count: u16,
    /// Hash of the stewarding `webizen:InformaticsFiduciary` (`Some(id)` with `id != 0` required).
    pub fiduciary_id: Option<u64>,
    /// True if any `qdb:commercialPlatformOwner` claim is asserted (fail-closed reject).
    pub has_commercial_platform_owner: bool,
    /// True if `owl:sameAs` is asserted over a living person or `EIS` (fail-closed reject).
    pub asserts_owl_same_as_person: bool,
    /// True when instruments are bound strictly via directional `qrel:identifiesViaInstrument`.
    pub uses_identifies_via_instrument: bool,
}

/// Deterministic zero-heap verdict of [`validate_enumerated_identity_firewall`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EisFirewallVerdict {
    /// All 4-way Identity Firewall invariants and KD-20 `< 1.0` noisy-OR guard hold.
    Valid {
        distinct: u16,
        attested: u16,
        entity_datasets: u16,
        fiduciary_id: u64,
        aggregate_confidence: f32,
    },
    /// Fewer than required distinct crypto-attested `IdentifierInstrument`s (min 2).
    Underdetermined { distinct: u16, attested: u16 },
    /// A binding claims certainty (`confidence >= 1.0` or non-finite) — KD-20 violation.
    DefinitiveCollapse,
    /// Rejected: `qdb:commercialPlatformOwner` claimed over an `EIS`.
    CommercialPlatformCapture,
    /// Rejected: `owl:sameAs` capture asserted on a `NaturalPerson` or `EIS`.
    OwlSameAsPersonCapture,
    /// Rejected: missing or zero `webizen:InformaticsFiduciary` steward.
    MissingFiduciary,
    /// Rejected: zero entity-centric datasets bound (`qrel:bindsEntityCentricDataset`).
    MissingEntityDataset,
    /// Rejected: instrument not bound via directional `qrel:identifiesViaInstrument`.
    InvalidInstrumentRelation,
}

impl EisFirewallVerdict {
    /// Machine-readable verdict tag for MCP/audit surfaces.
    #[inline]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Valid { .. } => "valid",
            Self::Underdetermined { .. } => "underdetermined",
            Self::DefinitiveCollapse => "definitive_collapse",
            Self::CommercialPlatformCapture => "commercial_platform_capture",
            Self::OwlSameAsPersonCapture => "owl_same_as_person_capture",
            Self::MissingFiduciary => "missing_fiduciary",
            Self::MissingEntityDataset => "missing_entity_dataset",
            Self::InvalidInstrumentRelation => "invalid_instrument_relation",
        }
    }

    /// True strictly when the `EIS` passes every firewall check.
    #[inline]
    pub const fn is_valid(&self) -> bool {
        matches!(self, Self::Valid { .. })
    }
}

/// Validate a v1.9 `qdb:EnumeratedIdentityState` (`EIS`) against the 4-way Identity Firewall.
///
/// Enforces fail-closed invariants (zero heap allocations):
/// 1. Zero `owl:sameAs` person capture assertions.
/// 2. Zero `qdb:commercialPlatformOwner` ownership claims.
/// 3. Directional `qrel:identifiesViaInstrument` instrument binding.
/// 4. Present non-zero `webizen:InformaticsFiduciary` steward.
/// 5. `>= 1` entity-centric dataset (`qrel:bindsEntityCentricDataset`).
/// 6. `>= 2` distinct cryptographically attested `IdentifierInstrument`s.
/// 7. KD-20 noisy-OR confidence strictly `< 1.0` (rejects `DefinitiveCollapse`).
pub fn validate_enumerated_identity_firewall(
    input: &EisFirewallInput<'_>,
    min_distinct: u16,
    min_attested: u16,
) -> EisFirewallVerdict {
    if input.asserts_owl_same_as_person {
        return EisFirewallVerdict::OwlSameAsPersonCapture;
    }
    if input.has_commercial_platform_owner {
        return EisFirewallVerdict::CommercialPlatformCapture;
    }
    if !input.uses_identifies_via_instrument {
        return EisFirewallVerdict::InvalidInstrumentRelation;
    }
    let fiduciary_id = match input.fiduciary_id {
        Some(id) if id != 0 => id,
        _ => return EisFirewallVerdict::MissingFiduciary,
    };
    if input.entity_dataset_count == 0 {
        return EisFirewallVerdict::MissingEntityDataset;
    }

    let req_distinct = min_distinct.max(2);
    let req_attested = min_attested.max(2);

    // Count distinct *attested* cryptographic instruments (prevent duplicate-id spoofing).
    let mut distinct_attested = 0u16;
    for (i, b) in input.bindings.iter().enumerate() {
        if !b.attested || b.scheme == CryptoScheme::Unknown {
            continue;
        }
        let seen_attested = input.bindings[..i].iter().any(|prev| {
            prev.identifier == b.identifier && prev.attested && prev.scheme != CryptoScheme::Unknown
        });
        if !seen_attested {
            distinct_attested += 1;
        }
    }

    match validate_enumerated_identity(input.bindings, req_distinct, req_attested) {
        IdentityValidation::DefinitiveCollapse => EisFirewallVerdict::DefinitiveCollapse,
        IdentityValidation::Underdetermined { distinct, attested } => {
            EisFirewallVerdict::Underdetermined {
                distinct,
                attested: distinct_attested.min(attested),
            }
        }
        IdentityValidation::Valid {
            distinct,
            aggregate_confidence,
            ..
        } => {
            if distinct_attested < req_attested {
                return EisFirewallVerdict::Underdetermined {
                    distinct,
                    attested: distinct_attested,
                };
            }
            EisFirewallVerdict::Valid {
                distinct,
                attested: distinct_attested,
                entity_datasets: input.entity_dataset_count,
                fiduciary_id,
                aggregate_confidence,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::q_hash;

    fn mk_binding(
        id: &str,
        scheme: CryptoScheme,
        attested: bool,
        confidence: f32,
    ) -> IdentifierBinding {
        IdentifierBinding {
            identifier: q_hash(id),
            scheme,
            attested,
            confidence,
        }
    }

    fn valid_bindings() -> [IdentifierBinding; 2] {
        [
            mk_binding("did:qi:z6MkFirst", CryptoScheme::Ed25519, true, 0.7),
            mk_binding("did:qi:z6MkSecond", CryptoScheme::MlDsa65, true, 0.75),
        ]
    }

    #[test]
    fn valid_four_way_eis_passes_with_noisy_or_below_one() {
        let bindings = valid_bindings();
        let input = EisFirewallInput {
            bindings: &bindings,
            entity_dataset_count: 2,
            fiduciary_id: Some(q_hash("webizen:fiduciary:local-sanctuary")),
            has_commercial_platform_owner: false,
            asserts_owl_same_as_person: false,
            uses_identifies_via_instrument: true,
        };
        match validate_enumerated_identity_firewall(&input, 2, 2) {
            EisFirewallVerdict::Valid {
                distinct,
                attested,
                entity_datasets,
                aggregate_confidence,
                ..
            } => {
                assert_eq!(distinct, 2);
                assert_eq!(attested, 2);
                assert_eq!(entity_datasets, 2);
                assert!(aggregate_confidence > 0.9 && aggregate_confidence < 1.0);
            }
            other => panic!("expected Valid, got {other:?}"),
        }
    }

    #[test]
    fn rejects_commercial_platform_owner_and_owl_same_as_capture() {
        let bindings = valid_bindings();
        let commercial = EisFirewallInput {
            bindings: &bindings,
            entity_dataset_count: 1,
            fiduciary_id: Some(q_hash("webizen:fid")),
            has_commercial_platform_owner: true,
            asserts_owl_same_as_person: false,
            uses_identifies_via_instrument: true,
        };
        assert_eq!(
            validate_enumerated_identity_firewall(&commercial, 2, 2),
            EisFirewallVerdict::CommercialPlatformCapture
        );

        let same_as = EisFirewallInput {
            has_commercial_platform_owner: false,
            asserts_owl_same_as_person: true,
            ..commercial
        };
        assert_eq!(
            validate_enumerated_identity_firewall(&same_as, 2, 2),
            EisFirewallVerdict::OwlSameAsPersonCapture
        );
    }

    #[test]
    fn rejects_missing_fiduciary_dataset_or_invalid_relation() {
        let bindings = valid_bindings();
        let base = EisFirewallInput {
            bindings: &bindings,
            entity_dataset_count: 1,
            fiduciary_id: Some(q_hash("webizen:fid")),
            has_commercial_platform_owner: false,
            asserts_owl_same_as_person: false,
            uses_identifies_via_instrument: true,
        };
        assert_eq!(
            validate_enumerated_identity_firewall(
                &EisFirewallInput {
                    fiduciary_id: None,
                    ..base
                },
                2,
                2
            ),
            EisFirewallVerdict::MissingFiduciary
        );
        assert_eq!(
            validate_enumerated_identity_firewall(
                &EisFirewallInput {
                    fiduciary_id: Some(0),
                    ..base
                },
                2,
                2
            ),
            EisFirewallVerdict::MissingFiduciary
        );
        assert_eq!(
            validate_enumerated_identity_firewall(
                &EisFirewallInput {
                    entity_dataset_count: 0,
                    ..base
                },
                2,
                2
            ),
            EisFirewallVerdict::MissingEntityDataset
        );
        assert_eq!(
            validate_enumerated_identity_firewall(
                &EisFirewallInput {
                    uses_identifies_via_instrument: false,
                    ..base
                },
                2,
                2
            ),
            EisFirewallVerdict::InvalidInstrumentRelation
        );
    }

    #[test]
    fn rejects_underdetermined_duplicate_crypto_and_definitive_collapse() {
        // Duplicate attested ID + one unattested ID must still fail >= 2 distinct attested.
        let dup_attested = [
            mk_binding("did:qi:same", CryptoScheme::Ed25519, true, 0.5),
            mk_binding("did:qi:same", CryptoScheme::MlDsa65, true, 0.6),
            mk_binding("did:qi:other", CryptoScheme::Unknown, false, 0.4),
        ];
        let input = EisFirewallInput {
            bindings: &dup_attested,
            entity_dataset_count: 1,
            fiduciary_id: Some(q_hash("webizen:fid")),
            has_commercial_platform_owner: false,
            asserts_owl_same_as_person: false,
            uses_identifies_via_instrument: true,
        };
        assert_eq!(
            validate_enumerated_identity_firewall(&input, 2, 2),
            EisFirewallVerdict::Underdetermined {
                distinct: 2,
                attested: 1,
            }
        );

        let collapse = [
            mk_binding("did:qi:a", CryptoScheme::Ed25519, true, 0.5),
            mk_binding("did:qi:b", CryptoScheme::MlDsa65, true, 1.0),
        ];
        assert_eq!(
            validate_enumerated_identity_firewall(
                &EisFirewallInput {
                    bindings: &collapse,
                    ..input
                },
                2,
                2
            ),
            EisFirewallVerdict::DefinitiveCollapse
        );
    }

    #[test]
    fn facet_kind_iris_match_canonical_v19() {
        assert!(IdentityFacetKind::InalienableHumanNature.is_non_capturable_personhood());
        assert!(!IdentityFacetKind::IdentifierInstrument.is_non_capturable_personhood());
        assert_eq!(
            IdentityFacetKind::EnumeratedIdentityState.rdf_class_iri(),
            IRI_ENUMERATED_IDENTITY_STATE
        );
    }
}
