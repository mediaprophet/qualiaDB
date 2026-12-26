// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Commons Token Registry ABI, unconditional `k >= 25` privacy gate, and SPARQL 1.2 / GeoSPARQL 1.1 formatters.

use core::fmt::{self, Write};
use core::mem::{align_of, offset_of, size_of};
use qualia_vault::LeU128;

use crate::anchor128::rs_verify_codeword;
pub use crate::observatory_nquin::{
    encode_registry_entry_nquins, execute_observatory_nquin_query, q_hash_cell, q_hash_token,
    ObservatoryMatch, ObservatoryQuery, ENTRY_NQUIN_COUNT,
};

pub const MIN_PUBLIC_COHORT_SIZE: u32 = 25;
/// Canonical `anvil_core::power::EnergySourceClass` discriminant range (`0x01..=0x04`).
pub const MIN_ENERGY_CLASS: u8 = 1;
pub const MAX_ENERGY_CLASS: u8 = 4;
/// `0` = untranched commons medallion, `1..=3` = `qualia-fx-bridge::TokenTranche`.
pub const MAX_TRANCHE_CODE: u8 = 3;

pub const REGISTRY_FLAG_PUBLIC_ESG_COHORT: u8 = 1 << 0;
pub const REGISTRY_FLAG_ZERO_PHI: u8 = 1 << 1;
pub const REGISTRY_FLAG_RECOUPED_COMMONS: u8 = 1 << 2;
pub const REGISTRY_FLAG_TREATY_EXEMPT: u8 = 1 << 3;
pub const REGISTRY_KNOWN_FLAGS_MASK: u8 = REGISTRY_FLAG_PUBLIC_ESG_COHORT
    | REGISTRY_FLAG_ZERO_PHI
    | REGISTRY_FLAG_RECOUPED_COMMONS
    | REGISTRY_FLAG_TREATY_EXEMPT;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    NonZeroPadding,
    InvalidBranchState,
    InvalidEnergyClass,
    InvalidTranche,
    InvalidFlags,
    RecoupmentExceedsCap,
    InvalidAnchorCodeword,
    CohortBelowK25,
    InvalidWktLiteral,
    BufferFull,
    FormatError,
}

impl From<fmt::Error> for RegistryError {
    fn from(_: fmt::Error) -> Self {
        Self::FormatError
    }
}

/// 208-byte `#[repr(C, align(8))]` zero-copy registry record for `q42://` and `observatory.civics.au`.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CommonsTokenRegistryEntry {
    pub token_id: [u8; 32],
    pub crest_ref_digest: [u8; 32],
    pub ontology_qhash: u64,
    pub recouped_units: LeU128,
    pub recoupment_cap_units: LeU128,
    pub energy_class: u8,
    pub active_branch_q: u8,
    pub tranche: u8,
    pub flags: u8,
    pub contributor_cohort_size: u32,
    pub cb_usri_cell: [u8; 16],
    pub anchor_codeword: [u8; 16],
    pub updated_epoch: u64,
    pub reserved_pad: [u8; 56],
}

const _: () = {
    assert!(
        size_of::<CommonsTokenRegistryEntry>() == 208
            && align_of::<CommonsTokenRegistryEntry>() == 8
    );
    assert!(offset_of!(CommonsTokenRegistryEntry, token_id) == 0);
    assert!(offset_of!(CommonsTokenRegistryEntry, crest_ref_digest) == 32);
    assert!(offset_of!(CommonsTokenRegistryEntry, ontology_qhash) == 64);
    assert!(offset_of!(CommonsTokenRegistryEntry, recouped_units) == 72);
    assert!(offset_of!(CommonsTokenRegistryEntry, recoupment_cap_units) == 88);
    assert!(offset_of!(CommonsTokenRegistryEntry, energy_class) == 104);
    assert!(offset_of!(CommonsTokenRegistryEntry, active_branch_q) == 105);
    assert!(offset_of!(CommonsTokenRegistryEntry, tranche) == 106);
    assert!(offset_of!(CommonsTokenRegistryEntry, flags) == 107);
    assert!(offset_of!(CommonsTokenRegistryEntry, contributor_cohort_size) == 108);
    assert!(offset_of!(CommonsTokenRegistryEntry, cb_usri_cell) == 112);
    assert!(offset_of!(CommonsTokenRegistryEntry, anchor_codeword) == 128);
    assert!(offset_of!(CommonsTokenRegistryEntry, updated_epoch) == 144);
    assert!(offset_of!(CommonsTokenRegistryEntry, reserved_pad) == 152);
};

/// Fixed-capacity `#![no_std]` UTF-8 query buffer implementing `core::fmt::Write`.
#[derive(Clone, Debug)]
pub struct StackQueryBuffer<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackQueryBuffer<N> {
    #[inline] pub const fn new() -> Self { Self { buf: [0u8; N], len: 0 } }
    #[inline] pub fn as_bytes(&self) -> &[u8] { &self.buf[..self.len] }
    #[inline] pub fn as_str(&self) -> &str { core::str::from_utf8(&self.buf[..self.len]).unwrap_or("") }
    #[inline] pub const fn len(&self) -> usize { self.len }
    #[inline] pub const fn is_empty(&self) -> bool { self.len == 0 }
}

impl<const N: usize> Default for StackQueryBuffer<N> {
    fn default() -> Self { Self::new() }
}

impl<const N: usize> Write for StackQueryBuffer<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let next_len = self.len.checked_add(bytes.len()).ok_or(fmt::Error)?;
        if next_len > N {
            return Err(fmt::Error);
        }
        self.buf[self.len..next_len].copy_from_slice(bytes);
        self.len = next_len;
        Ok(())
    }
}

pub fn validate_registry_entry(entry: &CommonsTokenRegistryEntry) -> Result<(), RegistryError> {
    for &b in &entry.reserved_pad {
        if b != 0 {
            return Err(RegistryError::NonZeroPadding);
        }
    }
    if entry.active_branch_q > 3 {
        return Err(RegistryError::InvalidBranchState);
    }
    if !(MIN_ENERGY_CLASS..=MAX_ENERGY_CLASS).contains(&entry.energy_class) {
        return Err(RegistryError::InvalidEnergyClass);
    }
    if entry.tranche > MAX_TRANCHE_CODE {
        return Err(RegistryError::InvalidTranche);
    }
    if (entry.flags & !REGISTRY_KNOWN_FLAGS_MASK) != 0 {
        return Err(RegistryError::InvalidFlags);
    }
    if entry.recouped_units.gt(entry.recoupment_cap_units) {
        return Err(RegistryError::RecoupmentExceedsCap);
    }
    if !rs_verify_codeword(&entry.anchor_codeword) {
        return Err(RegistryError::InvalidAnchorCodeword);
    }
    Ok(())
}

#[inline]
pub fn check_public_esg_cohort_gate(entry: &CommonsTokenRegistryEntry) -> Result<(), RegistryError> {
    if entry.contributor_cohort_size < MIN_PUBLIC_COHORT_SIZE {
        return Err(RegistryError::CohortBelowK25);
    }
    Ok(())
}

pub fn filter_public_esg_cohorts<'a>(
    entries: &'a [CommonsTokenRegistryEntry],
    out: &mut [Option<&'a CommonsTokenRegistryEntry>],
) -> usize {
    let mut written = 0usize;
    for entry in entries {
        if written >= out.len() {
            break;
        }
        if validate_registry_entry(entry).is_ok() && check_public_esg_cohort_gate(entry).is_ok() {
            out[written] = Some(entry);
            written += 1;
        }
    }
    written
}

fn write_hex_bytes<W: Write>(w: &mut W, bytes: &[u8]) -> fmt::Result {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for &b in bytes {
        w.write_char(HEX[(b >> 4) as usize] as char)?;
        w.write_char(HEX[(b & 0x0F) as usize] as char)?;
    }
    Ok(())
}

/// Emits a read-only W3C SPARQL 1.2 (`rdf:reifies`, `UNION`) + OGC GeoSPARQL 1.1 query
/// targeting `q42://` and `observatory.civics.au`, enforcing `k >= 25` unconditionally
/// regardless of `REGISTRY_FLAG_PUBLIC_ESG_COHORT`.
pub fn format_sparql12_registry_query<W: Write>(
    w: &mut W,
    entry: &CommonsTokenRegistryEntry,
) -> Result<(), RegistryError> {
    validate_registry_entry(entry)?;
    check_public_esg_cohort_gate(entry)?;

    w.write_str("PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>\n")?;
    w.write_str("PREFIX qtm: <https://ns.civics.au/qualiadb/token-media#>\n")?;
    w.write_str("PREFIX geo: <http://www.opengis.net/ont/geosparql#>\n")?;
    w.write_str("PREFIX geof: <http://www.opengis.net/def/function/geosparql/>\n")?;
    w.write_str("SELECT ?token ?reifier ?branchQ ?recouped ?cap ?cohortSize ?cellWkt WHERE {\n")?;
    w.write_str("  BIND(<q42://token/")?;
    write_hex_bytes(w, &entry.token_id)?;
    w.write_str("> AS ?token)\n")?;
    w.write_str("  {\n")?;
    w.write_str("    GRAPH <q42://registry/commons-tokens> {\n")?;
    w.write_str("      ?reifier rdf:reifies <<( ?token qtm:activeBranchQ ?branchQ )>> ;\n")?;
    w.write_str("               qtm:recoupedUnits ?recouped ;\n")?;
    w.write_str("               qtm:recoupmentCapUnits ?cap .\n")?;
    w.write_str("    }\n")?;
    w.write_str("  }\n")?;
    w.write_str("  UNION\n")?;
    w.write_str("  {\n")?;
    w.write_str("    GRAPH <https://observatory.civics.au/sparql> {\n")?;
    w.write_str("      ?reifier rdf:reifies <<( ?token qtm:contributorCohortSize ?cohortSize )>> .\n")?;
    w.write_str("      ?token qtm:cbUsriCell \"")?;
    write_hex_bytes(w, &entry.cb_usri_cell)?;
    w.write_str("\" ;\n")?;
    w.write_str("             geo:hasGeometry ?geom .\n")?;
    w.write_str("      ?geom geo:asWKT ?cellWkt .\n")?;
    w.write_str("      FILTER (?cohortSize >= 25)\n")?;
    w.write_str("    }\n")?;
    w.write_str("  }\n")?;
    w.write_str("}\n")?;
    Ok(())
}

/// Emits a read-only OGC GeoSPARQL 1.1 + SPARQL 1.2 bioregional observatory query
/// for `observatory.civics.au` and `q42://` with unconditional `k >= 25` suppression.
pub fn format_geosparql11_observatory_query<W: Write>(
    w: &mut W,
    cb_usri_cell: &[u8; 16],
    min_cohort_size: u32,
    wkt_region: &str,
) -> Result<(), RegistryError> {
    if min_cohort_size < MIN_PUBLIC_COHORT_SIZE {
        return Err(RegistryError::CohortBelowK25);
    }
    if wkt_region.trim().is_empty()
        || wkt_region.bytes().any(|b| b == b'"' || b == b'\\' || b < 0x20 || b == 0x7f)
    {
        return Err(RegistryError::InvalidWktLiteral);
    }

    w.write_str("PREFIX rdf: <http://www.w3.org/1999/02/22-rdf-syntax-ns#>\n")?;
    w.write_str("PREFIX qtm: <https://ns.civics.au/qualiadb/token-media#>\n")?;
    w.write_str("PREFIX geo: <http://www.opengis.net/ont/geosparql#>\n")?;
    w.write_str("PREFIX geof: <http://www.opengis.net/def/function/geosparql/>\n")?;
    w.write_str("SELECT ?token ?reifier ?branchQ ?cohortSize ?cellWkt WHERE {\n")?;
    w.write_str("  {\n")?;
    w.write_str("    GRAPH <https://observatory.civics.au/sparql> {\n")?;
    w.write_str("      ?token qtm:cbUsriCell \"")?;
    write_hex_bytes(w, cb_usri_cell)?;
    w.write_str("\" ;\n")?;
    w.write_str("             geo:hasGeometry ?geom .\n")?;
    w.write_str("      ?geom geo:asWKT ?cellWkt .\n")?;
    w.write_str("      ?reifier rdf:reifies <<( ?token qtm:contributorCohortSize ?cohortSize )>> .\n")?;
    w.write_str("      FILTER (geof:sfIntersects(?cellWkt, \"")?;
    w.write_str(wkt_region)?;
    w.write_str("\"^^geo:wktLiteral))\n")?;
    write!(w, "      FILTER (?cohortSize >= {min_cohort_size})\n")?;
    w.write_str("    }\n")?;
    w.write_str("  }\n")?;
    w.write_str("  UNION\n")?;
    w.write_str("  {\n")?;
    w.write_str("    GRAPH <q42://observatory/bioregion> {\n")?;
    w.write_str("      ?reifier rdf:reifies <<( ?token qtm:activeBranchQ ?branchQ )>> .\n")?;
    w.write_str("    }\n")?;
    w.write_str("  }\n")?;
    w.write_str("}\n")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{derive_anchor128, AnchorDomain, CrestPreset};

    #[test]
    fn rejects_unknown_registry_flag_bits() {
        let qhash = CrestPreset::EsgContributionCrystal.ontology_qhash();
        let anchor = derive_anchor128(AnchorDomain::DidQ42, &[0x12; 32], qhash, 0);
        let ok = CommonsTokenRegistryEntry {
            token_id: [0x01; 32], crest_ref_digest: [0x02; 32], ontology_qhash: qhash,
            recouped_units: LeU128::from_u64(10), recoupment_cap_units: LeU128::from_u64(100),
            energy_class: 1, active_branch_q: 0, tranche: 0, flags: REGISTRY_KNOWN_FLAGS_MASK,
            contributor_cohort_size: 25, cb_usri_cell: [0x03; 16], anchor_codeword: anchor.to_bytes(),
            updated_epoch: 1_760_000_000, reserved_pad: [0u8; 56],
        };
        assert_eq!(validate_registry_entry(&ok), Ok(()));
        assert_eq!(validate_registry_entry(&CommonsTokenRegistryEntry { flags: 0x10, ..ok }), Err(RegistryError::InvalidFlags));
        assert_eq!(validate_registry_entry(&CommonsTokenRegistryEntry { flags: 0x8F, ..ok }), Err(RegistryError::InvalidFlags));
    }
}
