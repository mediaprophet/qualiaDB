//! Manifold bifurcation (w) for multi-head attention

use serde::{Deserialize, Serialize};

/// Manifold domain variants (§2.1)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManifoldDomain {
    /// Biological/Medical
    Medical = 0,
    /// Legal/Jurisdictional
    Legal = 1,
    /// Personal/Agency
    Personal = 2,
    /// Environmental/Sensor
    Environmental = 3,
    /// Socioeconomic/Wellbeing
    Socioeconomic = 4,
    /// Mechanical/Structural Engineering
    MechanicalStructural = 5,
    /// Electromagnetic/Optical Physics
    ElectromagneticOptical = 6,
    /// Acoustic/Wavefield Dynamics
    AcousticWavefield = 7,
    /// Chemical/Molecular Chemistry
    ChemicalMolecular = 8,
    /// Astrophysical/Cosmological Space
    AstrophysicalCosmological = 9,
    /// Quantum/Subatomic Scale
    QuantumSubatomic = 10,
    /// Botanical/Ecological Systems
    BotanicalEcological = 11,
    /// Zoological/Ethological Animal Behavior
    ZoologicalEthological = 12,
}

impl Default for ManifoldDomain {
    fn default() -> Self {
        ManifoldDomain::Medical
    }
}

impl ManifoldDomain {
    /// Builds `ManifoldDomain` from `index`.
    pub fn from_index(index: f32) -> Self {
        match index.round() as u32 {
            0 => ManifoldDomain::Medical,
            1 => ManifoldDomain::Legal,
            2 => ManifoldDomain::Personal,
            3 => ManifoldDomain::Environmental,
            4 => ManifoldDomain::Socioeconomic,
            5 => ManifoldDomain::MechanicalStructural,
            6 => ManifoldDomain::ElectromagneticOptical,
            7 => ManifoldDomain::AcousticWavefield,
            8 => ManifoldDomain::ChemicalMolecular,
            9 => ManifoldDomain::AstrophysicalCosmological,
            10 => ManifoldDomain::QuantumSubatomic,
            11 => ManifoldDomain::BotanicalEcological,
            12 => ManifoldDomain::ZoologicalEthological,
            _ => ManifoldDomain::Medical, // Default fallback
        }
    }

    /// Converts to `index`.
    pub fn to_index(&self) -> f32 {
        *self as u32 as f32
    }

    /// Semantic domain string label.
    pub fn domain_label(&self) -> &'static str {
        match self {
            ManifoldDomain::Medical => "Medical",
            ManifoldDomain::Legal => "Legal",
            ManifoldDomain::Personal => "Personal",
            ManifoldDomain::Environmental => "Environmental",
            ManifoldDomain::Socioeconomic => "Socioeconomic",
            ManifoldDomain::MechanicalStructural => "MechanicalStructural",
            ManifoldDomain::ElectromagneticOptical => "ElectromagneticOptical",
            ManifoldDomain::AcousticWavefield => "AcousticWavefield",
            ManifoldDomain::ChemicalMolecular => "ChemicalMolecular",
            ManifoldDomain::AstrophysicalCosmological => "AstrophysicalCosmological",
            ManifoldDomain::QuantumSubatomic => "QuantumSubatomic",
            ManifoldDomain::BotanicalEcological => "BotanicalEcological",
            ManifoldDomain::ZoologicalEthological => "ZoologicalEthological",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_thirteen_domains_round_trip() {
        let expected_domains = [
            (0, ManifoldDomain::Medical, "Medical"),
            (1, ManifoldDomain::Legal, "Legal"),
            (2, ManifoldDomain::Personal, "Personal"),
            (3, ManifoldDomain::Environmental, "Environmental"),
            (4, ManifoldDomain::Socioeconomic, "Socioeconomic"),
            (5, ManifoldDomain::MechanicalStructural, "MechanicalStructural"),
            (6, ManifoldDomain::ElectromagneticOptical, "ElectromagneticOptical"),
            (7, ManifoldDomain::AcousticWavefield, "AcousticWavefield"),
            (8, ManifoldDomain::ChemicalMolecular, "ChemicalMolecular"),
            (9, ManifoldDomain::AstrophysicalCosmological, "AstrophysicalCosmological"),
            (10, ManifoldDomain::QuantumSubatomic, "QuantumSubatomic"),
            (11, ManifoldDomain::BotanicalEcological, "BotanicalEcological"),
            (12, ManifoldDomain::ZoologicalEthological, "ZoologicalEthological"),
        ];

        for (idx, domain, label) in expected_domains {
            assert_eq!(domain as u32, idx as u32);
            assert_eq!(domain.to_index(), idx as f32);
            assert_eq!(ManifoldDomain::from_index(idx as f32), domain);
            assert_eq!(domain.domain_label(), label);
        }

        // Test fallback
        assert_eq!(ManifoldDomain::from_index(99.0), ManifoldDomain::Medical);
    }
}

/// Defines a tensor's precise location in the 10D **epistemic** frameset.
/// This replaces the concept of integer chronological layers (e.g. "Layer 12")
/// with a continuous spatial coordinate in P64 containers.
///
/// # T14 — Name the two tens
///
/// There are TWO distinct 10D structures in this codebase. They are NOT
/// the same thing and must not be conflated:
///
/// 1. **`Tensor10D`** (`crate::Tensor10D`) — **pose/query lanes**.
///    Fields: `q, v, w, x, y, z, t, α, μ, σ`. These are physical/spatial
///    coordinates for positioning a tensor in the 10D space. Used for
///    distance queries, rendering, and geometry. VibeScript sees this.
///
/// 2. **`ManifoldCoordinate10D`** (this struct, aliased as `Epistemic10D`) —
///    **epistemic/attention geometry**. Fields: `scale, attention_depth,
///    epistemic_weight, topological_spin, temporal_decay, entropy_bias,
///    spatial_phase, recurrence_frequency, density_threshold,
///    manifold_curvature`. These are epistemic properties for
///    attention/learning/inference. VibeScript does NOT see this directly.
///
/// # T16 — Morphism between the two tens
///
/// The morphism from `Tensor10D` → `ManifoldCoordinate10D` (alias
/// `Epistemic10D`) is a **host-internal projection**, not a VibeScript
/// operation. Vibe never sees `ManifoldCoordinate10D`. The rule:
///
/// - `Tensor10D` is the **Vibe-visible** 10D structure (pose, query,
///   distance, rendering).
/// - `ManifoldCoordinate10D` / `Epistemic10D` is the **inference-internal**
///   10D structure (attention, epistemic weight, decay, density).
/// - The morphism is applied by the host's inference layer when mapping
///   a pose/query position to an attention/epistemic position. It is
///   not exposed to VibeScript.
/// - If a future VibeScript operation needs to reference the epistemic
///   manifold, it should go through a Host ABI method (e.g.
///   `manifold.attention(pose) → Attention10D`), not by exposing the
///   raw struct.
///
/// Reference: `docs/vibescript-full-impl-PLAN.md` §8.2 T14, T16.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ManifoldCoordinate10D {
    pub scale: f32,
    pub attention_depth: f32,
    pub epistemic_weight: f32,
    pub topological_spin: f32,
    pub temporal_decay: f32,
    pub entropy_bias: f32,
    pub spatial_phase: f32,
    pub recurrence_frequency: f32,
    pub density_threshold: f32,
    pub manifold_curvature: f32,
}

/// T14: The normative name for the epistemic 10D structure.
/// `ManifoldCoordinate10D` is the implementation name; `Epistemic10D`
/// is the conceptual name. Use `Epistemic10D` in prose and comments;
/// use `ManifoldCoordinate10D` in code (they are the same type).
pub type Epistemic10D = ManifoldCoordinate10D;

impl ManifoldCoordinate10D {
    pub const DIMENSIONS: usize = 10;

    /// Raw f32 representation used by the fixed 64-byte P64 manifold record.
    pub fn as_f32_array(&self) -> [f32; Self::DIMENSIONS] {
        [
            self.scale,
            self.attention_depth,
            self.epistemic_weight,
            self.topological_spin,
            self.temporal_decay,
            self.entropy_bias,
            self.spatial_phase,
            self.recurrence_frequency,
            self.density_threshold,
            self.manifold_curvature,
        ]
    }

    /// Decode one cache-line-sized P64 manifold record.
    pub fn from_p64_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 40 {
            return Err("p64: truncated 10D manifold coordinate".to_string());
        }
        let value = |index: usize| {
            let start = index * 4;
            f32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
        };
        let coordinate = Self {
            scale: value(0),
            attention_depth: value(1),
            epistemic_weight: value(2),
            topological_spin: value(3),
            temporal_decay: value(4),
            entropy_bias: value(5),
            spatial_phase: value(6),
            recurrence_frequency: value(7),
            density_threshold: value(8),
            manifold_curvature: value(9),
        };
        if coordinate
            .as_f32_array()
            .iter()
            .any(|value| !value.is_finite())
        {
            return Err("p64: non-finite 10D manifold coordinate".to_string());
        }
        Ok(coordinate)
    }

    /// Convert to the raw 10D array for math solvers
    pub fn as_array(&self) -> [f64; 10] {
        [
            self.scale as f64,
            self.attention_depth as f64,
            self.epistemic_weight as f64,
            self.topological_spin as f64,
            self.temporal_decay as f64,
            self.entropy_bias as f64,
            self.spatial_phase as f64,
            self.recurrence_frequency as f64,
            self.density_threshold as f64,
            self.manifold_curvature as f64,
        ]
    }

    /// Map a legacy 1D sequential Transformer layer onto the 10D geometry
    pub fn from_sequential_layer(layer: u32, total_layers: u32) -> Self {
        let max_l = total_layers.max(1) as f32;
        let l = layer as f32;
        let depth = l / max_l;
        Self {
            scale: depth,
            attention_depth: 1.0 - depth,
            epistemic_weight: 1.0,
            topological_spin: (depth * std::f32::consts::PI).sin(),
            temporal_decay: 0.1,
            entropy_bias: 0.5,
            spatial_phase: (depth * std::f32::consts::TAU).cos(),
            recurrence_frequency: 1.0,
            density_threshold: 0.8,
            manifold_curvature: 0.0,
        }
    }
}

