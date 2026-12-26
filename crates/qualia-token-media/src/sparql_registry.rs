// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Commons Token Registry ABI, `k >= 25` cohort privacy gate, and SPARQL 1.2 / GeoSPARQL 1.1 formatters.

use core::fmt::{self, Write};
use core::mem::{align_of, offset_of, size_of};
use qualia_vault::LeU128;

use crate::anchor128::rs_verify_codeword;

pub const MIN_PUBLIC_COHORT_SIZE: u32 = 25;

pub const REGISTRY_FLAG_PUBLIC_ESG_COHORT: u8 = 1 << 0;
pub const REGISTRY_FLAG_ZERO_PHI: u8 = 1 << 1;
pub const REGISTRY_FLAG_RECOUPED_COMMONS: u8 = 1 << 2;
pub const REGISTRY_FLAG_TREATY_EXEMPT: u8 = 1 << 3;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    NonZeroPadding,
    InvalidBranchState,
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
    #[inline]
    pub const fn new() -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
        }
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<const N: usize> Default for StackQueryBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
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
/// targeting `q42://` and `observatory.civics.au`, enforcing `k >= 25` cohort privacy.
pub fn format_sparql12_registry_query<W: Write>(
    w: &mut W,
    entry: &CommonsTokenRegistryEntry,
) -> Result<(), RegistryError> {
    validate_registry_entry(entry)?;
    if (entry.flags & REGISTRY_FLAG_PUBLIC_ESG_COHORT) != 0 {
        check_public_esg_cohort_gate(entry)?;
    }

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
/// for `observatory.civics.au` and `q42://` with `k >= 25` suppression.
pub fn format_geosparql11_observatory_query<W: Write>(
    w: &mut W,
    cb_usri_cell: &[u8; 16],
    min_cohort_size: u32,
    wkt_region: &str,
) -> Result<(), RegistryError> {
    if min_cohort_size < MIN_PUBLIC_COHORT_SIZE {
        return Err(RegistryError::CohortBelowK25);
    }
    if wkt_region.bytes().any(|b| b == b'"' || b == b'\\' || b < 0x20 || b == 0x7f) {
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
    use crate::vibe_crest_studio::{
        compile_vibe_crest_to_tier_a, transition_vibe_crest_state, verify_vibe_crest_anchor,
        VibeCrestSpec,
    };
    use crate::{
        AnchorDomain, CrestPreset, ACCESS_FLAG_ANCHOR128_OPTICAL, ACCESS_FLAG_CALM_REDUCED_MOTION,
    };
    use hmc_kit::SEC_HOLO;

    fn build_entry(cohort_size: u32, flags: u8, branch_q: u8, anchor_bytes: [u8; 16], qhash: u64, crest_digest: [u8; 32]) -> CommonsTokenRegistryEntry {
        CommonsTokenRegistryEntry {
            token_id: [0x11u8; 32],
            crest_ref_digest: crest_digest,
            ontology_qhash: qhash,
            recouped_units: LeU128::from_u64(1000),
            recoupment_cap_units: LeU128::from_u64(1000),
            energy_class: 1,
            active_branch_q: branch_q,
            tranche: 0,
            flags,
            contributor_cohort_size: cohort_size,
            cb_usri_cell: [0x2Au8; 16],
            anchor_codeword: anchor_bytes,
            updated_epoch: 1_760_000_000,
            reserved_pad: [0u8; 56],
        }
    }

    #[test]
    fn e2e_author_compile_transition_anchor_registry_k25_and_sparql12() {
        let mut spec = VibeCrestSpec {
            preset: CrestPreset::BioregionalStewardshipRipple,
            anchor_domain: AnchorDomain::DidQ42,
            subject_digest: [0x7Cu8; 32],
            branch_q: 0,
            section_tag: SEC_HOLO,
            max_wgsl_steps: 64,
            lipschitz_q8_8: 256,
            attractor_count: 3,
            branch_count: 4,
            accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION | ACCESS_FLAG_ANCHOR128_OPTICAL,
            spectral_band_q16: [4900, 5320, 5600, 6800],
            qdnf_locator_hint: 0x0300,
            vibe_source_digest: [0x88u8; 32],
        };
        let mut container_buf = [0u8; 1024];
        let _q0 = compile_vibe_crest_to_tier_a(&spec, &[], &mut container_buf).unwrap();
        let q2 = transition_vibe_crest_state(&mut spec, 2, &[], &mut container_buf).unwrap();
        assert!(verify_vibe_crest_anchor(&q2.anchor, &spec).is_ok());

        let public_entry = build_entry(
            25,
            REGISTRY_FLAG_PUBLIC_ESG_COHORT | REGISTRY_FLAG_RECOUPED_COMMONS,
            q2.crest_ref.active_branch_q,
            q2.anchor.to_bytes(),
            q2.crest_ref.token_ontology_qhash,
            q2.crest_ref.crest_container_blake3,
        );
        let suppressed_entry = build_entry(
            24,
            REGISTRY_FLAG_PUBLIC_ESG_COHORT,
            q2.crest_ref.active_branch_q,
            q2.anchor.to_bytes(),
            q2.crest_ref.token_ontology_qhash,
            q2.crest_ref.crest_container_blake3,
        );

        assert!(validate_registry_entry(&public_entry).is_ok());
        assert_eq!(
            check_public_esg_cohort_gate(&suppressed_entry),
            Err(RegistryError::CohortBelowK25)
        );

        let all = [suppressed_entry, public_entry];
        let mut disclosed: [Option<&CommonsTokenRegistryEntry>; 2] = [None; 2];
        let kept = filter_public_esg_cohorts(&all, &mut disclosed);
        assert_eq!(kept, 1);
        assert_eq!(disclosed[0].unwrap().contributor_cohort_size, 25);

        let mut qbuf = StackQueryBuffer::<2048>::new();
        assert_eq!(
            format_sparql12_registry_query(&mut qbuf, &suppressed_entry),
            Err(RegistryError::CohortBelowK25)
        );
        format_sparql12_registry_query(&mut qbuf, &public_entry).unwrap();
        let sql = qbuf.as_str();
        assert!(sql.contains("SELECT "));
        assert!(sql.contains("rdf:reifies"));
        assert!(sql.contains("UNION"));
        assert!(sql.contains("q42://"));
        assert!(sql.contains("observatory.civics.au"));
        assert!(sql.contains("FILTER (?cohortSize >= 25)"));

        let mut geobuf = StackQueryBuffer::<2048>::new();
        assert_eq!(
            format_geosparql11_observatory_query(&mut geobuf, &public_entry.cb_usri_cell, 24, "POLYGON((148.8 -35.4,149.0 -35.4,149.0 -35.2,148.8 -35.2,148.8 -35.4))"),
            Err(RegistryError::CohortBelowK25)
        );
        format_geosparql11_observatory_query(
            &mut geobuf,
            &public_entry.cb_usri_cell,
            25,
            "POLYGON((148.8 -35.4,149.0 -35.4,149.0 -35.2,148.8 -35.2,148.8 -35.4))",
        )
        .unwrap();
        let geo_sql = geobuf.as_str();
        assert!(geo_sql.contains("geof:sfIntersects"));
        assert!(geo_sql.contains("geo:asWKT"));
        assert!(geo_sql.contains("rdf:reifies"));
        assert!(geo_sql.contains("UNION"));

        for bad_wkt in [
            "POINT(0 0)\")) } UNION { ?s ?p ?o } #",
            "POINT(0 0)\\",
            "POINT(0 0)\n",
            "POINT(0 0)\x00",
            "POINT(0 0)\x7f",
        ] {
            let mut inj_buf = StackQueryBuffer::<2048>::new();
            assert_eq!(
                format_geosparql11_observatory_query(&mut inj_buf, &public_entry.cb_usri_cell, 25, bad_wkt),
                Err(RegistryError::InvalidWktLiteral)
            );
            assert!(inj_buf.is_empty());
        }
    }
}
