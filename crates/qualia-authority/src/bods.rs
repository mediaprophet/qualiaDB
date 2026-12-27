// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap canonical CBOR-LD parser and encoder for `BODS v0.4` UBO ownership graphs.

use crate::{
    verify_well_founded_ubo_graph, AuthorityError, EntityKind, UboEdge, UboEntity,
    MAX_AUTHORITY_GRAPH_EDGES, MAX_AUTHORITY_GRAPH_NODES,
};
use qualia_vault::cbor::{CanonicalCborReader, CanonicalCborWriter, CborError};
use qualia_vault::ct_eq_32;

/// Expected BODS schema version text string.
pub const BODS_SCHEMA_VERSION_STR: &str = "0.4";
/// Domain tag binding the `BODS v0.4` CBOR-LD witness commitment.
pub const BODS_WITNESS_CTX: &[u8] = b"qualia-authority/bods-v0.4-witness/v1\0";

/// Parsed, validated, and cryptographically committed `BODS v0.4` UBO graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedBodsUboGraph {
    pub entities: [UboEntity; MAX_AUTHORITY_GRAPH_NODES],
    pub entity_count: usize,
    pub edges: [UboEdge; MAX_AUTHORITY_GRAPH_EDGES],
    pub edge_count: usize,
    pub root_idx: usize,
    pub statement_date_epoch: u64,
    pub graph_witness_root: [u8; 32],
    pub bods_witness_commitment: [u8; 32],
}

impl ParsedBodsUboGraph {
    #[inline]
    pub fn entities_slice(&self) -> &[UboEntity] {
        &self.entities[..self.entity_count]
    }

    #[inline]
    pub fn edges_slice(&self) -> &[UboEdge] {
        &self.edges[..self.edge_count]
    }
}

fn entity_kind_to_bods(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::NaturalPerson => "naturalPerson",
        EntityKind::PersonaFictaCommercial => "registeredEntity",
        EntityKind::PersonaFictaFiduciary => "arrangement",
        EntityKind::AutomatedAgent => "automatedAgent",
    }
}

fn parse_bods_entity_kind(s: &str) -> Result<EntityKind, AuthorityError> {
    match s {
        "naturalPerson" => Ok(EntityKind::NaturalPerson),
        "registeredEntity" => Ok(EntityKind::PersonaFictaCommercial),
        "arrangement" => Ok(EntityKind::PersonaFictaFiduciary),
        "automatedAgent" => Ok(EntityKind::AutomatedAgent),
        _ => Err(AuthorityError::InvalidBodsPayload),
    }
}

fn map_cbor_err(_: CborError) -> AuthorityError {
    AuthorityError::InvalidBodsPayload
}

/// Computes the deterministic `BODS v0.4` witness commitment over statement metadata and UBO root.
pub fn compute_bods_witness_commitment(
    statement_date_epoch: u64,
    root_idx: usize,
    graph_witness_root: &[u8; 32],
    raw_cborld: &[u8],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BODS_WITNESS_CTX);
    h.update(BODS_SCHEMA_VERSION_STR.as_bytes());
    h.update(&statement_date_epoch.to_le_bytes());
    h.update(&(root_idx as u64).to_le_bytes());
    h.update(graph_witness_root);
    h.update(&(raw_cborld.len() as u64).to_le_bytes());
    h.update(raw_cborld);
    *h.finalize().as_bytes()
}

/// Encodes a `BODS v0.4` UBO graph as deterministic RFC 8949 §4.2 CBOR-LD (`0xD9 0x05 0x01`).
pub fn encode_bods_v04_cborld(
    entities: &[UboEntity],
    root_idx: usize,
    edges: &[UboEdge],
    statement_date_epoch: u64,
    out: &mut [u8],
) -> Result<(usize, [u8; 32]), AuthorityError> {
    let graph_root = verify_well_founded_ubo_graph(entities, root_idx, edges)?;
    for (i, ent) in entities.iter().enumerate() {
        if ct_eq_32(&ent.entity_id, &[0u8; 32]) {
            return Err(AuthorityError::InvalidEntityId);
        }
        if entities[..i].iter().any(|prev| ct_eq_32(&prev.entity_id, &ent.entity_id)) {
            return Err(AuthorityError::DuplicateEntityId);
        }
    }
    let mut w = CanonicalCborWriter::new(out);
    w.write_cbor_ld_tag().map_err(map_cbor_err)?;
    w.write_map_len(5).map_err(map_cbor_err)?;
    let mut prev_root = None;

    w.write_sorted_tstr_key(&mut prev_root, "bods").map_err(map_cbor_err)?;
    w.write_tstr(BODS_SCHEMA_VERSION_STR).map_err(map_cbor_err)?;

    w.write_sorted_tstr_key(&mut prev_root, "root").map_err(map_cbor_err)?;
    w.write_uint(root_idx as u64).map_err(map_cbor_err)?;

    w.write_sorted_tstr_key(&mut prev_root, "edges").map_err(map_cbor_err)?;
    w.write_array_len(edges.len()).map_err(map_cbor_err)?;
    for edge in edges {
        w.write_map_len(3).map_err(map_cbor_err)?;
        let mut prev_e = None;
        w.write_sorted_tstr_key(&mut prev_e, "bps").map_err(map_cbor_err)?;
        w.write_uint(u64::from(edge.ownership_bps)).map_err(map_cbor_err)?;
        w.write_sorted_tstr_key(&mut prev_e, "child").map_err(map_cbor_err)?;
        w.write_uint(edge.child_idx as u64).map_err(map_cbor_err)?;
        w.write_sorted_tstr_key(&mut prev_e, "parent").map_err(map_cbor_err)?;
        w.write_uint(edge.parent_idx as u64).map_err(map_cbor_err)?;
        w.end_map().map_err(map_cbor_err)?;
    }

    w.write_sorted_tstr_key(&mut prev_root, "entities").map_err(map_cbor_err)?;
    w.write_array_len(entities.len()).map_err(map_cbor_err)?;
    for ent in entities {
        w.write_map_len(2).map_err(map_cbor_err)?;
        let mut prev_n = None;
        w.write_sorted_tstr_key(&mut prev_n, "id").map_err(map_cbor_err)?;
        w.write_bstr(&ent.entity_id).map_err(map_cbor_err)?;
        w.write_sorted_tstr_key(&mut prev_n, "kind").map_err(map_cbor_err)?;
        w.write_tstr(entity_kind_to_bods(ent.kind)).map_err(map_cbor_err)?;
        w.end_map().map_err(map_cbor_err)?;
    }

    w.write_sorted_tstr_key(&mut prev_root, "stmtDate").map_err(map_cbor_err)?;
    w.write_uint(statement_date_epoch).map_err(map_cbor_err)?;
    w.end_map().map_err(map_cbor_err)?;

    let written = w.try_finish().map_err(map_cbor_err)?;
    let commitment =
        compute_bods_witness_commitment(statement_date_epoch, root_idx, &graph_root, written);
    Ok((written.len(), commitment))
}

/// Parses and validates a canonical `BODS v0.4` CBOR-LD payload, executing full UBO grounding.
pub fn parse_bods_v04_cborld(bytes: &[u8]) -> Result<ParsedBodsUboGraph, AuthorityError> {
    let mut r = CanonicalCborReader::new(bytes);
    r.expect_cbor_ld_tag().map_err(map_cbor_err)?;
    if r.read_map_len().map_err(map_cbor_err)? != 5 {
        return Err(AuthorityError::InvalidBodsPayload);
    }
    let mut prev_root = None;

    if r.read_sorted_tstr_key(&mut prev_root).map_err(map_cbor_err)? != "bods" {
        return Err(AuthorityError::InvalidBodsPayload);
    }
    if r.read_tstr().map_err(map_cbor_err)? != BODS_SCHEMA_VERSION_STR {
        return Err(AuthorityError::UnsupportedBodsVersion);
    }

    if r.read_sorted_tstr_key(&mut prev_root).map_err(map_cbor_err)? != "root" {
        return Err(AuthorityError::InvalidBodsPayload);
    }
    let root_idx =
        usize::try_from(r.read_uint().map_err(map_cbor_err)?).map_err(|_| AuthorityError::InvalidGraphIndex)?;

    if r.read_sorted_tstr_key(&mut prev_root).map_err(map_cbor_err)? != "edges" {
        return Err(AuthorityError::InvalidBodsPayload);
    }
    let edge_count = r.read_array_len().map_err(map_cbor_err)?;
    if edge_count > MAX_AUTHORITY_GRAPH_EDGES {
        return Err(AuthorityError::GraphTooLarge);
    }
    let mut edges = [UboEdge { child_idx: 0, parent_idx: 0, ownership_bps: 0 }; MAX_AUTHORITY_GRAPH_EDGES];
    for edge in &mut edges[..edge_count] {
        if r.read_map_len().map_err(map_cbor_err)? != 3 {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let mut prev_e = None;
        if r.read_sorted_tstr_key(&mut prev_e).map_err(map_cbor_err)? != "bps" {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let bps = u32::try_from(r.read_uint().map_err(map_cbor_err)?)
            .map_err(|_| AuthorityError::InvalidOwnershipBps)?;
        if r.read_sorted_tstr_key(&mut prev_e).map_err(map_cbor_err)? != "child" {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let child_idx = usize::try_from(r.read_uint().map_err(map_cbor_err)?)
            .map_err(|_| AuthorityError::InvalidGraphIndex)?;
        if r.read_sorted_tstr_key(&mut prev_e).map_err(map_cbor_err)? != "parent" {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let parent_idx = usize::try_from(r.read_uint().map_err(map_cbor_err)?)
            .map_err(|_| AuthorityError::InvalidGraphIndex)?;
        r.end_map().map_err(map_cbor_err)?;
        *edge = UboEdge { child_idx, parent_idx, ownership_bps: bps };
    }

    if r.read_sorted_tstr_key(&mut prev_root).map_err(map_cbor_err)? != "entities" {
        return Err(AuthorityError::InvalidBodsPayload);
    }
    let entity_count = r.read_array_len().map_err(map_cbor_err)?;
    if entity_count == 0 || entity_count > MAX_AUTHORITY_GRAPH_NODES {
        return Err(AuthorityError::GraphTooLarge);
    }
    let mut entities = [UboEntity { entity_id: [0u8; 32], kind: EntityKind::NaturalPerson }; MAX_AUTHORITY_GRAPH_NODES];
    for i in 0..entity_count {
        if r.read_map_len().map_err(map_cbor_err)? != 2 {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let mut prev_n = None;
        if r.read_sorted_tstr_key(&mut prev_n).map_err(map_cbor_err)? != "id" {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let id_bytes = r.read_bstr().map_err(map_cbor_err)?;
        if id_bytes.len() != 32 {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let mut entity_id = [0u8; 32];
        entity_id.copy_from_slice(id_bytes);
        if ct_eq_32(&entity_id, &[0u8; 32]) {
            return Err(AuthorityError::InvalidEntityId);
        }
        if entities[..i].iter().any(|prev| ct_eq_32(&prev.entity_id, &entity_id)) {
            return Err(AuthorityError::DuplicateEntityId);
        }
        if r.read_sorted_tstr_key(&mut prev_n).map_err(map_cbor_err)? != "kind" {
            return Err(AuthorityError::InvalidBodsPayload);
        }
        let kind = parse_bods_entity_kind(r.read_tstr().map_err(map_cbor_err)?)?;
        r.end_map().map_err(map_cbor_err)?;
        entities[i] = UboEntity { entity_id, kind };
    }

    if r.read_sorted_tstr_key(&mut prev_root).map_err(map_cbor_err)? != "stmtDate" {
        return Err(AuthorityError::InvalidBodsPayload);
    }
    let statement_date_epoch = r.read_uint().map_err(map_cbor_err)?;
    r.end_map().map_err(map_cbor_err)?;
    r.finish().map_err(map_cbor_err)?;

    let graph_witness_root =
        verify_well_founded_ubo_graph(&entities[..entity_count], root_idx, &edges[..edge_count])?;
    let bods_witness_commitment =
        compute_bods_witness_commitment(statement_date_epoch, root_idx, &graph_witness_root, bytes);

    Ok(ParsedBodsUboGraph {
        entities,
        entity_count,
        edges,
        edge_count,
        root_idx,
        statement_date_epoch,
        graph_witness_root,
        bods_witness_commitment,
    })
}
