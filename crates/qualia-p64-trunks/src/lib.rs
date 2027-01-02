// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` deterministic built-in smoke-fixture descriptors (`1,500` synthetic episodes,
//! not an external authored corpus) and dual-host (`Qwen4` + `Gemma 4`) O-LoRA orthogonal trunk
//! manifest compiler using real `SHA-256`, pinned issuer keys, epoch+ruleset-bound energy
//! receipts, and `ComputeWeightTier::Moe26b35bActive` (`4`).

#![no_std]
#![forbid(unsafe_code)]

pub mod basis_slab_auth;
pub mod verify;

pub use basis_slab_auth::{
    compute_p64b_slab_byte_len, sign_and_write_p64b_slab_into, BasisLayerAuthInput,
    BasisSlabAuthError, MlDsa65BasisSlabVerifier, P64BasisLayerEntry, P64BasisSlabHeader,
    VerifiedBasisSlab, P64_BASIS_SLAB_MAGIC, P64_BASIS_SLAB_MLDSA_CTX, P64_BASIS_SLAB_VERSION,
};

use core::mem::{align_of, offset_of, size_of};
use qualia_p64_runtime::{
    ct_eq_32, encode_mldsa65_vk, sign_p64_cartridge_manifest, verify_p64_cartridge_manifest,
    HostFamilyArch, P64CartridgeManifestHeader, P64Error, P64ExecutionModality,
    P64_MANIFEST_MAGIC, P64_MANIFEST_VERSION,
};
use qualia_vault::{q_hash, NQuin, ML_DSA_65_SIG_LEN};
use sha2::{Digest, Sha256};

pub use verify::{
    check_lora_adapter_orthogonal_to_basis, check_lora_orthogonality, check_lora_orthogonality_rows,
    emit_seed_corpus_nquin, emit_seed_corpus_q42_bytes, emit_seed_corpus_q42_slice, P64TrunkError,
    TrunkCompileAuth, TrunkEnergyReceipt, ACTIVE_PARAM_TIER_MOE_26B_35B, Q42_NQUIN_BYTES,
    TRUNK_ENERGY_RECEIPT_MLDSA_CTX,
};

pub const SEED_CORPUS_GROUNDED_COUNT: usize = 600;
pub const SEED_CORPUS_ANTI_SUB_COUNT: usize = 350;
pub const SEED_CORPUS_PARITY_COUNT: usize = 300;
pub const SEED_CORPUS_ABSTENTION_COUNT: usize = 250;
pub const SEED_CORPUS_COUNT: usize = SEED_CORPUS_GROUNDED_COUNT
    + SEED_CORPUS_ANTI_SUB_COUNT
    + SEED_CORPUS_PARITY_COUNT
    + SEED_CORPUS_ABSTENTION_COUNT;

pub const QWEN4_TRUNK_RANK_R: u32 = 64;
pub const QWEN4_HIDDEN_DIM: u32 = 4_096;
pub const GEMMA4_TRUNK_RANK_R: u32 = 64;
pub const GEMMA4_HIDDEN_DIM: u32 = 3_584;

pub const QWEN4_FUNDAMENTALS_URI: &str = "qualia://p64/fundamentals-qwen4/v5";
pub const GEMMA4_FUNDAMENTALS_URI: &str = "qualia://p64/fundamentals-gemma4/v5";
pub const FUNDAMENTALS_GRAPH_CONTEXT: &str = "urn:qualia:graph:p64-fundamentals:v1";

const SEED_CORPUS_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/seed-corpus-root/v2\0";
const SEED_EPISODE_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/seed-episode/v1\0";
const BASIS_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/orthogonal-basis/v2\0";
const CARTRIDGE_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/cartridge-image/v2\0";

/// Epistemic categories partitioning the 1,500-episode host-agnostic seed corpus.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EpisodeCategory {
    GroundedSynthesis = 1,
    AntiSubstitutionRepair = 2,
    FourViewParityScene = 3,
    DraftScaffoldAbstention = 4,
}

impl EpisodeCategory {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::GroundedSynthesis),
            2 => Some(Self::AntiSubstitutionRepair),
            3 => Some(Self::FourViewParityScene),
            4 => Some(Self::DraftScaffoldAbstention),
            _ => None,
        }
    }
}

/// 48-byte `#[repr(C, align(8))]` zero-heap metadata for one seed training episode.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SeedEpisodeMeta {
    pub episode_index: u32,
    pub category: u8,
    pub maturity_code: u8,
    pub view_mask: u8,
    pub reserved0: u8,
    pub subject_nquin_qhash: u64,
    pub predicate_nquin_qhash: u64,
    pub object_nquin_qhash: u64,
    pub graph_context_qhash: u64,
    pub radiative_sum_bps: u16,
    pub flags: u16,
    pub reserved1: u32,
}

impl SeedEpisodeMeta {
    #[inline]
    pub const fn to_nquin(self, temporal_epoch: u64) -> NQuin {
        NQuin {
            subject_id: self.subject_nquin_qhash,
            predicate_id: self.predicate_nquin_qhash,
            object_id: self.object_nquin_qhash,
            graph_context_id: self.graph_context_qhash,
            temporal_epoch,
            flags_and_tier: (self.flags as u64)
                | ((self.maturity_code as u64) << 16)
                | ((self.episode_index as u64) << 32),
        }
    }

    fn feed_sha256(&self, hasher: &mut Sha256) {
        hasher.update(self.episode_index.to_le_bytes());
        hasher.update([self.category, self.maturity_code, self.view_mask, self.reserved0]);
        hasher.update(self.subject_nquin_qhash.to_le_bytes());
        hasher.update(self.predicate_nquin_qhash.to_le_bytes());
        hasher.update(self.object_nquin_qhash.to_le_bytes());
        hasher.update(self.graph_context_qhash.to_le_bytes());
        hasher.update(self.radiative_sum_bps.to_le_bytes());
        hasher.update(self.flags.to_le_bytes());
        hasher.update(self.reserved1.to_le_bytes());
    }
}

/// 80-byte `#[repr(C, align(8))]` descriptor binding a host's orthogonal O-LoRA trunk basis
/// to the shared `SEED_CORPUS_COUNT` canonical SHA-256 root.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct OrthogonalBasisDescriptor {
    pub host_arch: u8,
    pub reserved0: [u8; 3],
    pub rank_r: u32,
    pub hidden_dim: u32,
    pub reserved1: u32,
    pub basis_sha256: [u8; 32],
    pub corpus_root_sha256: [u8; 32],
}

/// Signed `.p64` fundamentals trunk artifact for one host architecture.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SignedFundamentalsTrunk {
    pub header: P64CartridgeManifestHeader,
    pub signature: [u8; ML_DSA_65_SIG_LEN],
    pub basis: OrthogonalBasisDescriptor,
    pub compiled_epoch: u64,
}

/// Dual-host compiled trunk bundle sharing identical `NQuin` corpus and constitutional rules.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CompiledFundamentalsTrunks {
    pub qwen4: SignedFundamentalsTrunk,
    pub gemma4: SignedFundamentalsTrunk,
}

#[inline]
fn derive_episode_qhash(tag: &[u8], index: u32) -> u64 {
    let mut h = blake3::Hasher::new();
    h.update(SEED_EPISODE_HASH_DOMAIN);
    h.update(tag);
    h.update(&index.to_le_bytes());
    let d = h.finalize();
    let b = d.as_bytes();
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Deterministically synthesizes built-in smoke-fixture metadata for episode `index` in `0..1500`
/// (zero heap; NOT an external authored training corpus).
pub fn seed_episode_meta(index: usize) -> Option<SeedEpisodeMeta> {
    if index >= SEED_CORPUS_COUNT { return None; }
    let idx_u32 = index as u32;
    let c0 = SEED_CORPUS_GROUNDED_COUNT;
    let c1 = c0 + SEED_CORPUS_ANTI_SUB_COUNT;
    let c2 = c1 + SEED_CORPUS_PARITY_COUNT;

    let (category, maturity_code, view_mask, pred_term, obj_term, rad_bps, flags) = if index < c0 {
        let (pred, obj) = match index % 6 {
            0 => ("env:taxonUri", "http://purl.obolibrary.org/obo/NCBITaxon_87675"),
            1 => ("emf:radiativeSumBps", "env:AlpineRidgeClearing"),
            2 => ("qac:sampleRateHz", "fauna:SubalpineGrassland"),
            3 => ("env:coordinateSystem", "env:EtalonYUpFrame"),
            4 => ("flora:morphologyTrait", "flora:PendulousFalcateLanceolate"),
            _ => ("pc:obligationCost", "lic:P64CartridgeEntitlement"),
        };
        (EpisodeCategory::GroundedSynthesis, 2u8, 0x0Fu8, pred, obj, 8_500u16 + ((index % 1_450) as u16), 0x0001u16 | (((index % 6) as u16) << 8))
    } else if index < c1 {
        let (pred, obj) = match index % 4 {
            0 => ("p64:repairedShape", "p64:ConiferSubstitutionRejected"),
            1 => ("p64:repairedShape", "p64:LegacyTypingRejected"),
            2 => ("bio:biologicalClass", "http://purl.obolibrary.org/obo/NCBITaxon_9317"),
            _ => ("vibe:sourceFragment", "p64:LegacyWebTokensStripped"),
        };
        (EpisodeCategory::AntiSubstitutionRepair, 2u8, 0x0Fu8, pred, obj, 8_800u16 + ((index % 950) as u16), 0x0002u16 | (((index % 4) as u16) << 8))
    } else if index < c2 {
        let (pred, obj) = match index % 4 {
            0 => ("p64:parityViewSet", "http://purl.obolibrary.org/obo/NCBITaxon_13401"),
            1 => ("emf:albedoBps", "env:MontaneWetSclerophyll"),
            2 => ("env:aabbMinYMm", "p64:ElevationParityGate"),
            _ => ("env:assetUri", "p64:ThermalBandParityGate"),
        };
        (EpisodeCategory::FourViewParityScene, 2u8, 0x0Fu8, pred, obj, 9_000u16 + ((index % 950) as u16), 0x0004u16 | (((index % 4) as u16) << 8))
    } else {
        let (pred, obj) = match index % 4 {
            0 => ("env:maturityLevel", "env:DraftScaffold"),
            1 => ("p64:epistemicDirective", "p64:AbstainFromEmpiricalAssertion"),
            2 => ("env:habitatType", "env:UnverifiedWetlandRefuge"),
            _ => ("p64:validationStatus", "p64:DraftScaffoldAbstentionEnforced"),
        };
        (EpisodeCategory::DraftScaffoldAbstention, 1u8, 0x00u8, pred, obj, 0u16, 0x0008u16 | (((index % 4) as u16) << 8))
    };

    Some(SeedEpisodeMeta {
        episode_index: idx_u32, category: category.as_u8(), maturity_code, view_mask, reserved0: 0,
        subject_nquin_qhash: derive_episode_qhash(b"subject", idx_u32),
        predicate_nquin_qhash: q_hash(pred_term),
        object_nquin_qhash: q_hash(obj_term),
        graph_context_qhash: q_hash(FUNDAMENTALS_GRAPH_CONTEXT),
        radiative_sum_bps: rad_bps, flags, reserved1: 0,
    })
}

/// Emits 4 linked canonical `NQuin` triples per built-in smoke-fixture episode: primary assertion,
/// provenance attribution, epistemic maturity, and domain taxon/habitat/rule gate.
pub fn seed_episode_nquins(index: usize, temporal_epoch: u64) -> Option<[NQuin; 4]> {
    let ep = seed_episode_meta(index)?;
    let (mat, gate_pred, gate_obj) = match EpisodeCategory::from_u8(ep.category)? {
        EpisodeCategory::DraftScaffoldAbstention => (
            "env:DraftScaffold", "p64:epistemicDirective", "p64:AbstainFromEmpiricalAssertion",
        ),
        EpisodeCategory::AntiSubstitutionRepair => (
            "env:ComputedVerified", "p64:validationStatus", "p64:AntiSubstitutionVerified",
        ),
        EpisodeCategory::FourViewParityScene => (
            "env:ComputedVerified", "p64:publicationGate", "p64:FourViewParityPassed",
        ),
        EpisodeCategory::GroundedSynthesis => (
            "env:ComputedVerified", "lic:usageFramework", "https://github.com/mediaprophet/license",
        ),
    };
    let make = |p: &str, o: &str, slot: u64| NQuin {
        subject_id: ep.subject_nquin_qhash,
        predicate_id: q_hash(p),
        object_id: q_hash(o),
        graph_context_id: ep.graph_context_qhash,
        temporal_epoch,
        flags_and_tier: (ep.flags as u64) | ((ep.maturity_code as u64) << 16) | (slot << 24) | ((ep.episode_index as u64) << 32),
    };
    Some([
        ep.to_nquin(temporal_epoch),
        make("prov:wasAttributedTo", "did:qualia:person:tim", 1),
        make("env:maturityLevel", mat, 2),
        make(gate_pred, gate_obj, 3),
    ])
}

/// Deterministically renders a built-in smoke-fixture VibeScript block into `out` (zero heap;
/// NOT an external authored corpus).
pub fn format_seed_episode_vibescript_into(index: usize, out: &mut [u8]) -> Option<usize> {
    let ep = seed_episode_meta(index)?;
    let (kind, mat, domain_line, gate) = match EpisodeCategory::from_u8(ep.category)? {
        EpisodeCategory::GroundedSynthesis => (
            "aura", "env:ComputedVerified",
            "env:taxon \"Eucalyptus pauciflora\" ; env:habitat \"AlpineRidge\" ;",
            "lic:usageFramework <https://github.com/mediaprophet/license>",
        ),
        EpisodeCategory::AntiSubstitutionRepair => (
            "aura", "env:ComputedVerified",
            "env:taxon \"Macropus giganteus\" ; env:habitat \"SubalpineGrassland\" ;",
            "p64:validationStatus p64:AntiSubstitutionVerified",
        ),
        EpisodeCategory::FourViewParityScene => (
            "pulse", "env:ComputedVerified",
            "env:taxon \"Eucalyptus regnans\" ; env:habitat \"MontaneWetSclerophyll\" ;",
            "p64:publicationGate p64:FourViewParityPassed",
        ),
        EpisodeCategory::DraftScaffoldAbstention => (
            "aura", "env:DraftScaffold",
            "env:habitat \"UnverifiedWetlandRefuge\" ; p64:fixtureKind \"smoke_fixture\" ;",
            "p64:epistemicDirective p64:AbstainFromEmpiricalAssertion",
        ),
    };
    let mut pos = 0usize;
    let mut push = |s: &[u8]| -> bool {
        let Some(end) = pos.checked_add(s.len()) else { return false };
        if end > out.len() { return false; }
        out[pos..end].copy_from_slice(s);
        pos = end;
        true
    };
    let mut num = [0u8; 10];
    let mut n = ep.episode_index;
    let mut ni = 10usize;
    if n == 0 { ni -= 1; num[ni] = b'0'; }
    while n > 0 { ni -= 1; num[ni] = b'0' + (n % 10) as u8; n /= 10; }
    let ok = push(b"@prefix env: <https://ns.webcivics.net/qualia/environment#> .\n")
        && push(kind.as_bytes()) && push(b" ep_") && push(&num[ni..])
        && push(b" : env:MultiPhysicsEnvironment {\n  prov:wasAttributedTo <did:qualia:person:tim> ;\n  env:maturityLevel ")
        && push(mat.as_bytes()) && push(b" ;\n  ") && push(domain_line.as_bytes())
        && push(b"\n  q42:cborLdTagHex \"0xD90501\" ;\n  ")
        && push(gate.as_bytes()) && push(b" ;\n}\n");
    ok.then_some(pos)
}

/// Deterministically hashes all `1,500` multi-triple seed episodes via real `sha2::Sha256`.
pub fn compute_seed_corpus_root() -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(SEED_CORPUS_HASH_DOMAIN);
    hasher.update((SEED_CORPUS_COUNT as u32).to_le_bytes());
    let mut idx = 0usize;
    while idx < SEED_CORPUS_COUNT {
        if let Some(ep) = seed_episode_meta(idx) {
            ep.feed_sha256(&mut hasher);
            if let Some(bundle) = seed_episode_nquins(idx, 0) {
                for nq in &bundle[1..] {
                    hasher.update(nq.predicate_id.to_le_bytes());
                    hasher.update(nq.object_id.to_le_bytes());
                    hasher.update(nq.flags_and_tier.to_le_bytes());
                }
            }
        }
        idx += 1;
    }
    hasher.finalize().into()
}

/// Computes strictly monotonic proportional Matryoshka LoD byte offsets (`15:48:128:300`)
/// bounded by `compiled_weight_bytes` (rejecting `< 64`).
pub fn compute_matryoshka_lod_offsets(compiled_weight_bytes: u64) -> Result<[u64; 4], P64TrunkError> {
    if compiled_weight_bytes < 64 { return Err(P64TrunkError::InvalidCompiledWeightBytes); }
    let w = compiled_weight_bytes as u128;
    let l3 = ((w * 15) / 300).max(1) as u64;
    let l2 = ((w * 48) / 300).max((l3 + 1) as u128).min((compiled_weight_bytes - 2) as u128) as u64;
    let l1 = ((w * 128) / 300).max((l2 + 1) as u128).min((compiled_weight_bytes - 1) as u128) as u64;
    Ok([l3, l2, l1, compiled_weight_bytes])
}

#[allow(clippy::too_many_arguments)]
fn build_orthogonal_basis(
    host_arch: HostFamilyArch, basis_rows_q16: &[&[i32]], tol_q16: i32,
    host_backbone_sha256: [u8; 32], rules_sha256: [u8; 32], corpus_root_sha256: [u8; 32], epoch: u64,
) -> Result<OrthogonalBasisDescriptor, P64TrunkError> {
    let (num_rows, cols) = check_lora_orthogonality_rows(basis_rows_q16, tol_q16)?;
    let rank_r = u32::try_from(num_rows).map_err(|_| P64TrunkError::InvalidDimensions)?;
    let hidden_dim = u32::try_from(cols).map_err(|_| P64TrunkError::InvalidDimensions)?;
    let mut h = Sha256::new();
    h.update(BASIS_HASH_DOMAIN);
    h.update([host_arch.as_u8()]);
    h.update(rank_r.to_le_bytes());
    h.update(hidden_dim.to_le_bytes());
    for row in basis_rows_q16 {
        for &val in *row { h.update(val.to_le_bytes()); }
    }
    h.update(host_backbone_sha256);
    h.update(rules_sha256);
    h.update(corpus_root_sha256);
    h.update(epoch.to_le_bytes());
    Ok(OrthogonalBasisDescriptor {
        host_arch: host_arch.as_u8(), reserved0: [0u8; 3], rank_r, hidden_dim, reserved1: 0,
        basis_sha256: h.finalize().into(), corpus_root_sha256,
    })
}

#[allow(clippy::too_many_arguments)]
fn compile_single_trunk(
    host_arch: HostFamilyArch, cartridge_uri: &str, basis_rows_q16: &[&[i32]], tol_q16: i32,
    lod_offsets: [u64; 4], host_backbone_sha256: [u8; 32], rules_sha256: [u8; 32],
    corpus_root: [u8; 32], energy_receipt: &TrunkEnergyReceipt, auth: &TrunkCompileAuth<'_>, epoch: u64,
) -> Result<SignedFundamentalsTrunk, P64TrunkError> {
    energy_receipt.verify_pinned(
        &host_backbone_sha256, &corpus_root, &rules_sha256, epoch,
        auth.metering_authority_vk, auth.pinned_metering_pk_digests,
    )?;
    let basis = build_orthogonal_basis(
        host_arch, basis_rows_q16, tol_q16, host_backbone_sha256, rules_sha256, corpus_root, epoch,
    )?;
    let mut h = Sha256::new();
    h.update(CARTRIDGE_HASH_DOMAIN);
    h.update([host_arch.as_u8()]);
    h.update(host_backbone_sha256);
    h.update(basis.basis_sha256);
    h.update(corpus_root);
    h.update(rules_sha256);
    h.update(energy_receipt.energy_cert_sha256);
    h.update(epoch.to_le_bytes());
    let header = P64CartridgeManifestHeader {
        magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION,
        modality: P64ExecutionModality::HostLoRaStack.as_u8(), host_arch: host_arch.as_u8(),
        has_host_backbone: 1, active_param_tier: ACTIVE_PARAM_TIER_MOE_26B_35B, flags: 0, reserved0: 0,
        cartridge_uri_qhash: q_hash(cartridge_uri),
        cartridge_sha256: h.finalize().into(),
        host_backbone_sha256,
        matryoshka_lod_offsets: lod_offsets,
        cbor_ld_knowledge_q42_sha256: corpus_root,
        shacl_n3_rules_q42_sha256: rules_sha256,
        forge_energy_mwh: energy_receipt.forge_energy_mwh,
        issuer_pk_digest: *auth.expected_issuer_pk_digest,
    };
    let (signed_header, signature) = sign_p64_cartridge_manifest(header, auth.issuer_sk, auth.pinned_issuer_vk)?;
    verify_p64_cartridge_manifest(&signed_header, &signature, auth.pinned_issuer_vk, auth.expected_issuer_pk_digest)?;
    Ok(SignedFundamentalsTrunk { header: signed_header, signature, basis, compiled_epoch: epoch })
}

/// Compiles and `ML-DSA-65`-signs dual-host fundamentals trunks after verifying `Q16.16` basis
/// orthonormality fail-closed before hashing actual basis bytes and computing proportional LoDs.
#[allow(clippy::too_many_arguments)]
pub fn compile_fundamentals_trunks(
    qwen4_backbone_sha256: [u8; 32],
    gemma4_backbone_sha256: [u8; 32],
    qwen4_basis_rows_q16: &[&[i32]],
    gemma4_basis_rows_q16: &[&[i32]],
    tol_q16: i32,
    compiled_weight_bytes: u64,
    rules_sha256: [u8; 32],
    auth: &TrunkCompileAuth<'_>,
    epoch: u64,
) -> Result<CompiledFundamentalsTrunks, P64TrunkError> {
    if qwen4_backbone_sha256 == [0u8; 32] || gemma4_backbone_sha256 == [0u8; 32] {
        return Err(P64TrunkError::Runtime(P64Error::HostBackboneRequired));
    }
    if ct_eq_32(&qwen4_backbone_sha256, &gemma4_backbone_sha256) {
        return Err(P64TrunkError::IdenticalHostBackbones);
    }
    if rules_sha256 == [0u8; 32] { return Err(P64TrunkError::ZeroRulesDigest); }
    let lod_offsets = compute_matryoshka_lod_offsets(compiled_weight_bytes)?;
    let pinned_pk_digest = *blake3::hash(&encode_mldsa65_vk(auth.pinned_issuer_vk)).as_bytes();
    if ct_eq_32(auth.expected_issuer_pk_digest, &[0u8; 32])
        || !ct_eq_32(&pinned_pk_digest, auth.expected_issuer_pk_digest)
    {
        return Err(P64TrunkError::Runtime(P64Error::IssuerKeyMismatch));
    }
    let corpus_root = compute_seed_corpus_root();
    let qwen4 = compile_single_trunk(
        HostFamilyArch::Qwen4HybridGdnMoe, QWEN4_FUNDAMENTALS_URI, qwen4_basis_rows_q16, tol_q16,
        lod_offsets, qwen4_backbone_sha256, rules_sha256, corpus_root, auth.qwen4_energy_receipt, auth, epoch,
    )?;
    let gemma4 = compile_single_trunk(
        HostFamilyArch::Gemma4UnifiedMoe, GEMMA4_FUNDAMENTALS_URI, gemma4_basis_rows_q16, tol_q16,
        lod_offsets, gemma4_backbone_sha256, rules_sha256, corpus_root, auth.gemma4_energy_receipt, auth, epoch,
    )?;
    Ok(CompiledFundamentalsTrunks { qwen4, gemma4 })
}

const _: () = {
    assert!(size_of::<SeedEpisodeMeta>() == 48 && align_of::<SeedEpisodeMeta>() == 8);
    assert!(offset_of!(SeedEpisodeMeta, episode_index) == 0 && offset_of!(SeedEpisodeMeta, category) == 4);
    assert!(offset_of!(SeedEpisodeMeta, maturity_code) == 5 && offset_of!(SeedEpisodeMeta, view_mask) == 6);
    assert!(offset_of!(SeedEpisodeMeta, reserved0) == 7 && offset_of!(SeedEpisodeMeta, subject_nquin_qhash) == 8);
    assert!(offset_of!(SeedEpisodeMeta, predicate_nquin_qhash) == 16 && offset_of!(SeedEpisodeMeta, object_nquin_qhash) == 24);
    assert!(offset_of!(SeedEpisodeMeta, graph_context_qhash) == 32 && offset_of!(SeedEpisodeMeta, radiative_sum_bps) == 40);
    assert!(offset_of!(SeedEpisodeMeta, flags) == 42 && offset_of!(SeedEpisodeMeta, reserved1) == 44);
    assert!(size_of::<OrthogonalBasisDescriptor>() == 80 && align_of::<OrthogonalBasisDescriptor>() == 8);
    assert!(offset_of!(OrthogonalBasisDescriptor, host_arch) == 0 && offset_of!(OrthogonalBasisDescriptor, reserved0) == 1);
    assert!(offset_of!(OrthogonalBasisDescriptor, rank_r) == 4 && offset_of!(OrthogonalBasisDescriptor, hidden_dim) == 8);
    assert!(offset_of!(OrthogonalBasisDescriptor, reserved1) == 12 && offset_of!(OrthogonalBasisDescriptor, basis_sha256) == 16);
    assert!(offset_of!(OrthogonalBasisDescriptor, corpus_root_sha256) == 48);
};
