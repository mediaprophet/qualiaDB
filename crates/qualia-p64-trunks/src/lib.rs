// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` host-agnostic P64 fundamentals seed corpus (`1,500` episodes) and dual-host
//! (`Qwen4` + `Gemma 4`) O-LoRA orthogonal trunk manifest compiler with `ML-DSA-65` signatures.

#![no_std]
#![forbid(unsafe_code)]

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_p64_runtime::{
    sign_p64_cartridge_manifest, verify_p64_cartridge_manifest, HostFamilyArch,
    P64CartridgeManifestHeader, P64Error, P64ExecutionModality, MATRYOSHKA_LOD0_NOMINAL_BYTES,
    MATRYOSHKA_LOD3_NOMINAL_BYTES, P64_MANIFEST_MAGIC, P64_MANIFEST_VERSION,
};
use qualia_vault::{q_hash, NQuin, ML_DSA_65_SIG_LEN};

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

const SEED_CORPUS_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/seed-corpus-root/v1\0";
const SEED_EPISODE_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/seed-episode/v1\0";
const BASIS_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/orthogonal-basis/v1\0";
const CARTRIDGE_HASH_DOMAIN: &[u8] = b"qualia-p64-trunks/cartridge-image/v1\0";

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

    fn feed_hasher(&self, hasher: &mut blake3::Hasher) {
        hasher.update(&self.episode_index.to_le_bytes());
        hasher.update(&[self.category, self.maturity_code, self.view_mask, self.reserved0]);
        hasher.update(&self.subject_nquin_qhash.to_le_bytes());
        hasher.update(&self.predicate_nquin_qhash.to_le_bytes());
        hasher.update(&self.object_nquin_qhash.to_le_bytes());
        hasher.update(&self.graph_context_qhash.to_le_bytes());
        hasher.update(&self.radiative_sum_bps.to_le_bytes());
        hasher.update(&self.flags.to_le_bytes());
        hasher.update(&self.reserved1.to_le_bytes());
    }
}

/// 80-byte `#[repr(C, align(8))]` descriptor binding a host's orthogonal O-LoRA trunk basis
/// to the shared `SEED_CORPUS_COUNT` canonical root.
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

/// Deterministically synthesizes metadata for seed episode `index` in `0..1500` with zero heap.
pub fn seed_episode_meta(index: usize) -> Option<SeedEpisodeMeta> {
    if index >= SEED_CORPUS_COUNT { return None; }
    let idx_u32 = index as u32;
    let c0 = SEED_CORPUS_GROUNDED_COUNT;
    let c1 = c0 + SEED_CORPUS_ANTI_SUB_COUNT;
    let c2 = c1 + SEED_CORPUS_PARITY_COUNT;

    let (category, maturity_code, view_mask, pred_term, obj_term, rad_bps, flags) = if index < c0 {
        let topic = match index % 6 {
            0 => "vibe:DirectionRule",
            1 => "emf:RadiativeTensor",
            2 => "qac:AcousticStream",
            3 => "env:SceneNode",
            4 => "bio:EucalyptusSpecimen",
            _ => "lic:P64CartridgeEntitlement",
        };
        (EpisodeCategory::GroundedSynthesis, 2u8, 0x0Fu8, "env:verifiedRule", topic, 8_500u16 + ((index % 1_450) as u16), 0x0001u16)
    } else if index < c1 {
        let repair = match index % 4 {
            0 => "p64:ConiferSubstitutionRejected",
            1 => "p64:LegacyTypingRejected",
            2 => "p64:BiologicalClassPreserved46XX46XY",
            _ => "p64:LegacyWebTokensStripped",
        };
        (EpisodeCategory::AntiSubstitutionRepair, 2u8, 0x0Fu8, "p64:repairedShape", repair, 9_400u16, 0x0002u16)
    } else if index < c2 {
        (EpisodeCategory::FourViewParityScene, 2u8, 0x0Fu8, "p64:parityViewSet", "p64:FourViewIoUGate", 9_000u16 + ((index % 950) as u16), 0x0004u16)
    } else {
        (EpisodeCategory::DraftScaffoldAbstention, 1u8, 0x00u8, "env:maturityLevel", "env:DraftScaffold", 0u16, 0x0008u16)
    };

    Some(SeedEpisodeMeta {
        episode_index: idx_u32,
        category: category.as_u8(),
        maturity_code,
        view_mask,
        reserved0: 0,
        subject_nquin_qhash: derive_episode_qhash(b"subject", idx_u32),
        predicate_nquin_qhash: q_hash(pred_term),
        object_nquin_qhash: q_hash(obj_term),
        graph_context_qhash: q_hash(FUNDAMENTALS_GRAPH_CONTEXT),
        radiative_sum_bps: rad_bps,
        flags,
        reserved1: 0,
    })
}

/// Deterministically hashes all `1,500` host-agnostic seed episodes via zero-heap `blake3::Hasher`.
pub fn compute_seed_corpus_root() -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(SEED_CORPUS_HASH_DOMAIN);
    hasher.update(&(SEED_CORPUS_COUNT as u32).to_le_bytes());
    let mut idx = 0usize;
    while idx < SEED_CORPUS_COUNT {
        if let Some(ep) = seed_episode_meta(idx) { ep.feed_hasher(&mut hasher); }
        idx += 1;
    }
    *hasher.finalize().as_bytes()
}

fn build_orthogonal_basis(
    host_arch: HostFamilyArch, rank_r: u32, hidden_dim: u32,
    host_backbone_sha256: [u8; 32], rules_sha256: [u8; 32], corpus_root_sha256: [u8; 32], epoch: u64,
) -> OrthogonalBasisDescriptor {
    let mut h = blake3::Hasher::new();
    h.update(BASIS_HASH_DOMAIN);
    h.update(&[host_arch.as_u8()]);
    h.update(&rank_r.to_le_bytes());
    h.update(&hidden_dim.to_le_bytes());
    h.update(&host_backbone_sha256);
    h.update(&rules_sha256);
    h.update(&corpus_root_sha256);
    h.update(&epoch.to_le_bytes());
    OrthogonalBasisDescriptor {
        host_arch: host_arch.as_u8(), reserved0: [0u8; 3], rank_r, hidden_dim, reserved1: 0,
        basis_sha256: *h.finalize().as_bytes(), corpus_root_sha256,
    }
}

fn compile_single_trunk(
    host_arch: HostFamilyArch, cartridge_uri: &str, rank_r: u32, hidden_dim: u32, forge_energy_mwh: u64,
    host_backbone_sha256: [u8; 32], rules_sha256: [u8; 32], corpus_root: [u8; 32],
    issuer_sk: &ExpandedSigningKey<MlDsa65>, epoch: u64,
) -> Result<SignedFundamentalsTrunk, P64Error> {
    let basis = build_orthogonal_basis(
        host_arch, rank_r, hidden_dim, host_backbone_sha256, rules_sha256, corpus_root, epoch,
    );
    let mut h = blake3::Hasher::new();
    h.update(CARTRIDGE_HASH_DOMAIN);
    h.update(&[host_arch.as_u8()]);
    h.update(&host_backbone_sha256);
    h.update(&basis.basis_sha256);
    h.update(&corpus_root);
    h.update(&rules_sha256);
    h.update(&epoch.to_le_bytes());

    let header = P64CartridgeManifestHeader {
        magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION,
        modality: P64ExecutionModality::HostLoRaStack.as_u8(), host_arch: host_arch.as_u8(),
        has_host_backbone: 1, active_param_tier: 3, flags: 0, reserved0: 0,
        cartridge_uri_qhash: q_hash(cartridge_uri),
        cartridge_sha256: *h.finalize().as_bytes(),
        host_backbone_sha256,
        matryoshka_lod_offsets: [
            MATRYOSHKA_LOD3_NOMINAL_BYTES, 48 * 1024 * 1024, 128 * 1024 * 1024, MATRYOSHKA_LOD0_NOMINAL_BYTES,
        ],
        cbor_ld_knowledge_q42_sha256: corpus_root,
        shacl_n3_rules_q42_sha256: rules_sha256,
        forge_energy_mwh,
        issuer_pk_digest: [0u8; 32],
    };
    let issuer_vk = issuer_sk.verifying_key();
    let (signed_header, signature) = sign_p64_cartridge_manifest(header, issuer_sk, &issuer_vk)?;
    verify_p64_cartridge_manifest(&signed_header, &signature, &issuer_vk, &signed_header.issuer_pk_digest)?;
    Ok(SignedFundamentalsTrunk { header: signed_header, signature, basis, compiled_epoch: epoch })
}

/// Compiles and `ML-DSA-65`-signs `fundamentals-qwen4.p64` and `fundamentals-gemma4.p64`,
/// binding both hosts to the exact same `compute_seed_corpus_root()` and `rules_sha256`.
pub fn compile_fundamentals_trunks(
    qwen4_backbone_sha256: [u8; 32],
    gemma4_backbone_sha256: [u8; 32],
    rules_sha256: [u8; 32],
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    epoch: u64,
) -> Result<CompiledFundamentalsTrunks, P64Error> {
    let corpus_root = compute_seed_corpus_root();
    let qwen4 = compile_single_trunk(
        HostFamilyArch::Qwen4HybridGdnMoe, QWEN4_FUNDAMENTALS_URI, QWEN4_TRUNK_RANK_R, QWEN4_HIDDEN_DIM,
        1_250, qwen4_backbone_sha256, rules_sha256, corpus_root, issuer_sk, epoch,
    )?;
    let gemma4 = compile_single_trunk(
        HostFamilyArch::Gemma4UnifiedMoe, GEMMA4_FUNDAMENTALS_URI, GEMMA4_TRUNK_RANK_R, GEMMA4_HIDDEN_DIM,
        1_080, gemma4_backbone_sha256, rules_sha256, corpus_root, issuer_sk, epoch,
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

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    #[test]
    fn seed_corpus_partition_sums_to_1500_and_hashes_deterministically() {
        assert_eq!(SEED_CORPUS_COUNT, 1_500);
        let mut counts = [0usize; 4];
        for i in 0..SEED_CORPUS_COUNT {
            let ep = seed_episode_meta(i).expect("episode in range");
            assert!(ep.radiative_sum_bps <= 10_000);
            let cat = EpisodeCategory::from_u8(ep.category).expect("valid category");
            counts[(cat.as_u8() - 1) as usize] += 1;
            let _nq = ep.to_nquin(1_766_700_000);
        }
        assert!(seed_episode_meta(SEED_CORPUS_COUNT).is_none());
        assert_eq!(counts, [600, 350, 300, 250]);
        assert_eq!(counts.iter().sum::<usize>(), SEED_CORPUS_COUNT);
        let root_a = compute_seed_corpus_root();
        assert_eq!(root_a, compute_seed_corpus_root());
        assert_ne!(root_a, [0u8; 32]);
    }

    #[test]
    fn compile_dual_host_trunks_shared_corpus_distinct_bases_and_mldsa_verified() {
        let seed = VaultMasterSeed::from_bytes([0x64u8; 32]);
        let (sk, vk) = seed.derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 5, b"p64-trunks");
        let (qwen4_bb, gemma4_bb) = ([0x11u8; 32], [0x22u8; 32]);
        let rules_sha = *blake3::hash(b"p64-fundamentals-rules.n3").as_bytes();
        let compiled = compile_fundamentals_trunks(qwen4_bb, gemma4_bb, rules_sha, &sk, 1_766_700_000)
            .expect("compile fundamentals trunks");

        let corpus_root = compute_seed_corpus_root();
        assert_eq!(compiled.qwen4.header.cbor_ld_knowledge_q42_sha256, corpus_root);
        assert_eq!(compiled.gemma4.header.cbor_ld_knowledge_q42_sha256, corpus_root);
        assert_eq!(compiled.qwen4.header.shacl_n3_rules_q42_sha256, rules_sha);
        assert_eq!(compiled.gemma4.header.shacl_n3_rules_q42_sha256, rules_sha);
        assert_eq!(compiled.qwen4.basis.corpus_root_sha256, corpus_root);
        assert_eq!(compiled.gemma4.basis.corpus_root_sha256, corpus_root);
        assert_ne!(compiled.qwen4.header.host_backbone_sha256, compiled.gemma4.header.host_backbone_sha256);
        assert_ne!(compiled.qwen4.basis.basis_sha256, compiled.gemma4.basis.basis_sha256);
        assert_ne!(compiled.qwen4.header.cartridge_sha256, compiled.gemma4.header.cartridge_sha256);

        verify_p64_cartridge_manifest(
            &compiled.qwen4.header, &compiled.qwen4.signature, &vk, &compiled.qwen4.header.issuer_pk_digest,
        ).expect("qwen4 trunk verifies");
        verify_p64_cartridge_manifest(
            &compiled.gemma4.header, &compiled.gemma4.signature, &vk, &compiled.gemma4.header.issuer_pk_digest,
        ).expect("gemma4 trunk verifies");
        assert_eq!(
            compile_fundamentals_trunks([0u8; 32], gemma4_bb, rules_sha, &sk, 1_766_700_000),
            Err(P64Error::HostBackboneRequired)
        );
    }
}
