// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! `.p64`-First Modular Model-Architecture Library & Tiny Asset Micro-Container Profiles.
//!
//! Replaces monolithic architecture checks with a trait-driven `P64ModelRegistry` where
//! each model family (`DenseTransformer`, `Gemma4`, `Qwen35Moe`, `Qwen4Exp`,
//! `GraniteHybridSsm`, `VisionLanguage`, `SpeechAsrTts`, `EmbeddingReranker`, and
//! `TinyAssetMicro`) declares its own ontology IRI, capability set, and fail-closed
//! admission contract. Legacy `.gguf` / `.safetensors` files remain isolated to the
//! import-to-`.p64` converter boundary.

use etalon_model::inference::{
    ModelHyperparams, ARCH_FLAG_HAS_PLE, ARCH_FLAG_HAS_SHARED_KV, ARCH_GEMMA4,
    ARCH_GRANITE_HYBRID, ARCH_QWEN35_MOE, ARCH_QWEN4EXP,
};
use serde::{Deserialize, Serialize};

/// Canonical `.p64` model-family identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum P64ModelFamilyId {
    DenseTransformer,
    Gemma4,
    Qwen35Moe,
    Qwen4Exp,
    GraniteHybridSsm,
    VisionLanguage,
    SpeechAsrTts,
    EmbeddingReranker,
    TinyAssetMicro,
}

impl P64ModelFamilyId {
    pub const ALL: [Self; 9] = [
        Self::DenseTransformer,
        Self::Gemma4,
        Self::Qwen35Moe,
        Self::Qwen4Exp,
        Self::GraniteHybridSsm,
        Self::VisionLanguage,
        Self::SpeechAsrTts,
        Self::EmbeddingReranker,
        Self::TinyAssetMicro,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::DenseTransformer => "p64-dense",
            Self::Gemma4 => "p64-gemma4",
            Self::Qwen35Moe => "p64-qwen35-moe",
            Self::Qwen4Exp => "p64-qwen4exp",
            Self::GraniteHybridSsm => "p64-ssm-hybrid",
            Self::VisionLanguage => "p64-vlm",
            Self::SpeechAsrTts => "p64-speech",
            Self::EmbeddingReranker => "p64-embeddings",
            Self::TinyAssetMicro => "p64-tiny-asset-micro",
        }
    }

    pub const fn ontology_class_iri(self) -> &'static str {
        match self {
            Self::DenseTransformer => "https://ns.webizen.org/inference/DenseTransformer",
            Self::Gemma4 => "https://ns.webizen.org/inference/Gemma4Model",
            Self::Qwen35Moe => "https://ns.webizen.org/inference/moe/SparseMoEModel",
            Self::Qwen4Exp => "https://ns.webizen.org/inference/moe/SparseMoEModel",
            Self::GraniteHybridSsm => "https://ns.webizen.org/inference/HybridSsmModel",
            Self::VisionLanguage => "https://ns.webizen.org/inference/VisionLanguageModel",
            Self::SpeechAsrTts => "https://ns.webizen.org/inference/AudioSpeechModel",
            Self::EmbeddingReranker => "https://ns.webizen.org/inference/EmbeddingRerankerModel",
            Self::TinyAssetMicro => "https://ns.webizen.org/inference/package/TinyAssetMicroP64",
        }
    }
}

/// Profile for tiny domain-specific `.p64` micro-containers bound to animals, flora,
/// companions, and made-world twins inside `.hmc` embodiments (paired with `.10d` + `.q42`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct P64MicroProfile {
    pub profile_id: String,
    pub subject_label: String,
    /// Ecological taxon or made-world IRI (e.g. `urn:intenteco:taxon:macropus-rufus`).
    pub subject_iri: String,
    /// Companion Holographic 10D v2 embodiment URI inside the `.hmc` container.
    pub embodiment_10d_uri: String,
    /// Companion `.q42` evidence & behavioural rules vault URI.
    pub evidence_q42_uri: String,
    /// Target memory footprint in KiB (typically 64 KiB .. 32,768 KiB).
    pub max_weights_kib: u32,
    /// Per-instance zero-heap scratch state size in bytes when sharing one `mmap`'d `.p64`.
    pub per_instance_state_bytes: u32,
    /// Hard real-time tick latency budget in microseconds (default <= 2,000 us).
    pub max_tick_budget_us: u32,
    /// True when dozens/hundreds of scene instances share one read-only `mmap` weight view.
    pub shared_mmap_pool: bool,
    /// Micro-behaviour channels (e.g. `locomotion.gait`, `acoustics.vocalization`, `perception.alertness`).
    pub behaviour_channels: Vec<String>,
}

impl P64MicroProfile {
    /// Validate that a tiny `.p64` micro-container respects real-time & memory bounds.
    pub fn validate(&self) -> Result<(), String> {
        if self.profile_id.trim().is_empty() || self.subject_iri.trim().is_empty() {
            return Err("P64MicroProfile requires non-empty profile_id and subject_iri".into());
        }
        if self.max_weights_kib == 0 || self.max_weights_kib > 32_768 {
            return Err(format!(
                "P64MicroProfile '{}' max_weights_kib={} out of tiny-container range (1..=32768 KiB)",
                self.profile_id, self.max_weights_kib
            ));
        }
        if self.max_tick_budget_us == 0 || self.max_tick_budget_us > 16_000 {
            return Err(format!(
                "P64MicroProfile '{}' max_tick_budget_us={} exceeds real-time frame budget (<= 16000 us)",
                self.profile_id, self.max_tick_budget_us
            ));
        }
        Ok(())
    }

    /// Example starter micro-profile for a biosphere fauna asset (e.g. Red Kangaroo / Bird flock).
    pub fn biosphere_fauna_preset(
        slug: &str,
        label: &str,
        taxon_iri: &str,
        weights_kib: u32,
    ) -> Self {
        Self {
            profile_id: format!("p64-micro-{slug}"),
            subject_label: label.to_string(),
            subject_iri: taxon_iri.to_string(),
            embodiment_10d_uri: format!("{slug}.10d"),
            evidence_q42_uri: format!("{slug}_evidence.q42"),
            max_weights_kib: weights_kib.clamp(64, 32_768),
            per_instance_state_bytes: 512,
            max_tick_budget_us: 1_500,
            shared_mmap_pool: true,
            behaviour_channels: vec![
                "locomotion.gait".into(),
                "acoustics.vocalization".into(),
                "perception.alertness".into(),
                "ecology.foraging".into(),
            ],
        }
    }
}

/// Result of admitting a `.p64` model header against a modular model family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum P64ModelAdmission {
    Admitted {
        family: P64ModelFamilyId,
        execution_graph: &'static str,
        zero_copy_p64_mmap: bool,
        capabilities: &'static [&'static str],
    },
    Refused {
        family: P64ModelFamilyId,
        reason: String,
    },
}

/// Modular trait implemented by each `.p64` model architecture family.
pub trait P64ModelFamily: Send + Sync {
    fn id(&self) -> P64ModelFamilyId;
    fn capabilities(&self) -> &'static [&'static str];
    fn matches(&self, hp: &ModelHyperparams) -> bool;
    fn admit(&self, hp: &ModelHyperparams) -> P64ModelAdmission;
}

pub struct DenseTransformerFamily;
impl P64ModelFamily for DenseTransformerFamily {
    fn id(&self) -> P64ModelFamilyId {
        P64ModelFamilyId::DenseTransformer
    }
    fn capabilities(&self) -> &'static [&'static str] {
        &["text.dialogue", "code.vibescript", "logic.n3", "tools.mcp"]
    }
    fn matches(&self, hp: &ModelHyperparams) -> bool {
        hp.architecture != ARCH_GEMMA4
            && hp.architecture != ARCH_QWEN35_MOE
            && hp.architecture != ARCH_QWEN4EXP
            && hp.architecture != ARCH_GRANITE_HYBRID
            && (hp.arch_flags & (ARCH_FLAG_HAS_PLE | ARCH_FLAG_HAS_SHARED_KV)) == 0
    }
    fn admit(&self, hp: &ModelHyperparams) -> P64ModelAdmission {
        if hp.architecture == ARCH_GEMMA4 {
            return P64ModelAdmission::Refused {
                family: self.id(),
                reason: "Gemma 4 requires Gemma4Family (PLE + SWA + SharedKV); generic Dense refuses fail-closed.".into(),
            };
        }
        match hp.decode_supported_with_override(false) {
            Ok(()) => P64ModelAdmission::Admitted {
                family: self.id(),
                execution_graph: "etalon_inference_kernel::dense_cpu + gpu_resident_decode",
                zero_copy_p64_mmap: true,
                capabilities: self.capabilities(),
            },
            Err(reason) => P64ModelAdmission::Refused {
                family: self.id(),
                reason,
            },
        }
    }
}

pub struct Gemma4Family;
impl P64ModelFamily for Gemma4Family {
    fn id(&self) -> P64ModelFamilyId {
        P64ModelFamilyId::Gemma4
    }
    fn capabilities(&self) -> &'static [&'static str] {
        &[
            "text.dialogue",
            "code.vibescript",
            "logic.n3",
            "vision.inspect",
            "lang.translate",
        ]
    }
    fn matches(&self, hp: &ModelHyperparams) -> bool {
        hp.architecture == ARCH_GEMMA4
    }
    fn admit(&self, hp: &ModelHyperparams) -> P64ModelAdmission {
        if hp.architecture != ARCH_GEMMA4 {
            return P64ModelAdmission::Refused {
                family: self.id(),
                reason: "Not a Gemma 4 .p64 header".into(),
            };
        }
        P64ModelAdmission::Admitted {
            family: self.id(),
            execution_graph: "gguf_bridge::gemma4::Gemma4Plan (PLE + SWA + SharedKV)",
            zero_copy_p64_mmap: true,
            capabilities: self.capabilities(),
        }
    }
}

pub struct Qwen35MoeFamily;
impl P64ModelFamily for Qwen35MoeFamily {
    fn id(&self) -> P64ModelFamilyId {
        P64ModelFamilyId::Qwen35Moe
    }
    fn capabilities(&self) -> &'static [&'static str] {
        &[
            "text.dialogue",
            "code.vibescript",
            "reasoning.thinking",
            "logic.n3",
            "tools.mcp",
        ]
    }
    fn matches(&self, hp: &ModelHyperparams) -> bool {
        hp.architecture == ARCH_QWEN35_MOE
    }
    fn admit(&self, hp: &ModelHyperparams) -> P64ModelAdmission {
        if hp.architecture != ARCH_QWEN35_MOE {
            return P64ModelAdmission::Refused {
                family: self.id(),
                reason: "Not a Qwen 3.5 MoE .p64 header".into(),
            };
        }
        P64ModelAdmission::Admitted {
            family: self.id(),
            execution_graph: "etalon_inference_kernel::moe + gguf_bridge::qwen35 (NVFP4 + SparseMoE)",
            zero_copy_p64_mmap: true,
            capabilities: self.capabilities(),
        }
    }
}

pub struct GraniteHybridSsmFamily;
impl P64ModelFamily for GraniteHybridSsmFamily {
    fn id(&self) -> P64ModelFamilyId {
        P64ModelFamilyId::GraniteHybridSsm
    }
    fn capabilities(&self) -> &'static [&'static str] {
        &["text.dialogue", "retrieval.embed", "logic.n3", "audit.replay"]
    }
    fn matches(&self, hp: &ModelHyperparams) -> bool {
        hp.architecture == ARCH_GRANITE_HYBRID
    }
    fn admit(&self, hp: &ModelHyperparams) -> P64ModelAdmission {
        if hp.architecture != ARCH_GRANITE_HYBRID {
            return P64ModelAdmission::Refused {
                family: self.id(),
                reason: "Not a Granite Hybrid SSM .p64 header".into(),
            };
        }
        P64ModelAdmission::Admitted {
            family: self.id(),
            execution_graph: "etalon_inference_kernel::recurrent::gated_deltanet + ssm_forward",
            zero_copy_p64_mmap: true,
            capabilities: self.capabilities(),
        }
    }
}

/// Composable `.p64` Model-Architecture Registry (library facade).
pub struct P64ModelRegistry {
    families: Vec<Box<dyn P64ModelFamily>>,
}

impl P64ModelRegistry {
    pub fn with_builtin_families() -> Self {
        Self {
            families: vec![
                Box::new(Gemma4Family),
                Box::new(Qwen35MoeFamily),
                Box::new(GraniteHybridSsmFamily),
                Box::new(DenseTransformerFamily),
            ],
        }
    }

    pub fn family_count(&self) -> usize {
        self.families.len()
    }

    /// Route a `.p64` model header to the exact owning family plugin (fail-closed if unsupported).
    pub fn resolve_and_admit(&self, hp: &ModelHyperparams) -> P64ModelAdmission {
        for family in &self.families {
            if family.matches(hp) {
                return family.admit(hp);
            }
        }
        P64ModelAdmission::Refused {
            family: P64ModelFamilyId::DenseTransformer,
            reason: format!(
                "No registered .p64 model family admits architecture '{}' (flags=0x{:x})",
                hp.architecture_name(),
                hp.arch_flags
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etalon_model::inference::ARCH_FLAG_HAS_SWA;

    #[test]
    fn registry_routes_gemma4_qwen35_ssm_and_dense_cleanly() {
        let reg = P64ModelRegistry::with_builtin_families();

        // 1. Generic Dense refuses Gemma 4 fail-closed, while Registry routes Gemma 4 to Gemma4Family
        let mut g4 = ModelHyperparams::default();
        g4.architecture = ARCH_GEMMA4;
        g4.arch_flags = ARCH_FLAG_HAS_PLE | ARCH_FLAG_HAS_SWA | ARCH_FLAG_HAS_SHARED_KV;
        assert!(matches!(
            DenseTransformerFamily.admit(&g4),
            P64ModelAdmission::Refused { .. }
        ));
        assert!(matches!(
            reg.resolve_and_admit(&g4),
            P64ModelAdmission::Admitted {
                family: P64ModelFamilyId::Gemma4,
                ..
            }
        ));

        // 2. Qwen 3.5 MoE routes to Qwen35MoeFamily
        let mut q35 = ModelHyperparams::default();
        q35.architecture = ARCH_QWEN35_MOE;
        assert!(matches!(
            reg.resolve_and_admit(&q35),
            P64ModelAdmission::Admitted {
                family: P64ModelFamilyId::Qwen35Moe,
                ..
            }
        ));

        // 3. Granite Hybrid SSM routes to GraniteHybridSsmFamily
        let mut ssm = ModelHyperparams::default();
        ssm.architecture = ARCH_GRANITE_HYBRID;
        assert!(matches!(
            reg.resolve_and_admit(&ssm),
            P64ModelAdmission::Admitted {
                family: P64ModelFamilyId::GraniteHybridSsm,
                ..
            }
        ));

        // 4. Standard Dense Transformer routes to DenseTransformerFamily
        let dense = ModelHyperparams::default();
        assert!(matches!(
            reg.resolve_and_admit(&dense),
            P64ModelAdmission::Admitted {
                family: P64ModelFamilyId::DenseTransformer,
                ..
            }
        ));

        // 5. Tiny asset .p64 micro-profile validation
        let roo = P64MicroProfile::biosphere_fauna_preset(
            "macropus-rufus",
            "Red Kangaroo Micro-Behaviour",
            "urn:intenteco:taxon:macropus-rufus",
            2_048,
        );
        assert!(roo.validate().is_ok());
        assert!(roo.shared_mmap_pool);
    }
}
