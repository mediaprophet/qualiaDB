//! Versioned `.10d` material and submesh sidecar.
//!
//! MAT4 stores the MAT3 material contract plus an explicit foliage-wind flag;
//! readers remain compatible with MAT1, MAT2 and MAT3. Texture payloads remain in HMC/asset dependencies.
//! Materials and submesh ranges are cold-path data encoded with caller buffers and bounded counts.

use bytemuck::{Pod, Zeroable};

pub const MATERIAL_SECTION_VERSION: u16 = 4;
pub const MATERIAL_SECTION_HEADER_SIZE: usize = 24;
pub const MATERIAL_RECORD_SIZE: usize = 464;
pub const PREVIOUS_MATERIAL_RECORD_SIZE: usize = 448;
pub const MATERIAL_V1_RECORD_SIZE: usize = 256;
pub const SUBMESH_RANGE_SIZE: usize = 24;
pub const MAX_MATERIALS: usize = 4096;
pub const MAX_SUBMESH_RANGES: usize = 1_048_576;
pub const MAX_EMISSIVE_FACTOR: f32 = 65_504.0;
pub const TEXTURE_SAMPLER_RECORD_SIZE: usize = 8;
pub const MAT4_EMF_COMPANION_HEADER_SIZE: usize = 8;
pub const MAT4_EMF_COMPANION_BINDING_SIZE: usize = 48;
pub const MAGIC_MEMF: [u8; 4] = *b"MEMF";
pub const MAT4_EMF_COMPANION_VERSION: u16 = 1;
pub(super) const MAGIC: [u8; 4] = *b"MAT4";
pub(super) const PREVIOUS_MAGIC: [u8; 4] = *b"MAT3";
pub(super) const PREVIOUS_VERSION: u16 = 3;
pub(super) const PREVIOUS_PREVIOUS_MAGIC: [u8; 4] = *b"MAT2";
pub(super) const PREVIOUS_PREVIOUS_VERSION: u16 = 2;
pub(super) const LEGACY_MAGIC: [u8; 4] = *b"MAT1";
pub(super) const LEGACY_VERSION: u16 = 1;
const FLAG_DOUBLE_SIDED: u16 = 1 << 0;
const FLAG_CASTS_SHADOW: u16 = 1 << 1;
const FLAG_RECEIVES_SHADOW: u16 = 1 << 2;
const FLAG_PICKABLE: u16 = 1 << 3;
const FLAG_VERTEX_COLOR_MULTIPLY: u16 = 1 << 4;
pub const FLAG_MAT4_EMF_COMPANION_BOUND: u16 = 1 << 5;
pub const FLAG_MAT4_SPECTRAL_BAND_GATED: u16 = 1 << 6;
const KNOWN_FLAGS: u16 = FLAG_DOUBLE_SIDED
    | FLAG_CASTS_SHADOW
    | FLAG_RECEIVES_SHADOW
    | FLAG_PICKABLE
    | FLAG_VERTEX_COLOR_MULTIPLY
    | FLAG_MAT4_EMF_COMPANION_BOUND
    | FLAG_MAT4_SPECTRAL_BAND_GATED;

pub const EPISTEMIC_CLASS_EMPIRICAL: u8 = 0;
pub const EPISTEMIC_CLASS_MODEL_ESTIMATE: u8 = 1;
pub const EPISTEMIC_CLASS_HYPOTHESIS: u8 = 2;
pub const EPISTEMIC_CLASS_COUNTERFACTUAL: u8 = 3;
pub const EPISTEMIC_CLASS_FICTIONAL: u8 = 4;

/// Material shading model. Stylized shading uses the same material and resource contract.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadingModel {
    MetallicRoughness = 0,
    Stylized = 1,
}

impl ShadingModel {
    fn from_raw(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::MetallicRoughness),
            1 => Some(Self::Stylized),
            _ => None,
        }
    }
}

/// How alpha affects coverage and blending.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpacityMode {
    Opaque = 0,
    Mask = 1,
    Blend = 2,
}

/// glTF-compatible UV transform. `tex_coord` selects the source vertex set; current runtime supports
/// set zero and rejects other sets until their vertex streams are present end-to-end.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureTransform {
    pub offset: [f32; 2],
    pub scale: [f32; 2],
    pub rotation: f32,
    pub tex_coord: u32,
}

/// glTF-compatible texture address mode.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureAddressMode {
    ClampToEdge = 0,
    MirroredRepeat = 1,
    Repeat = 2,
}

/// Magnification filter. glTF permits nearest or linear.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureFilterMode {
    Nearest = 0,
    Linear = 1,
}

/// Minification filter including its mip selection policy.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureMinFilter {
    Nearest = 0,
    Linear = 1,
    NearestMipmapNearest = 2,
    LinearMipmapNearest = 3,
    NearestMipmapLinear = 4,
    LinearMipmapLinear = 5,
}

/// Per-map sampler state. Defaults follow glTF: repeat, linear magnification and trilinear minification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureSampler {
    pub wrap_s: TextureAddressMode,
    pub wrap_t: TextureAddressMode,
    pub mag_filter: TextureFilterMode,
    pub min_filter: TextureMinFilter,
}

impl TextureSampler {
    pub const GLTF_DEFAULT: Self = Self {
        wrap_s: TextureAddressMode::Repeat,
        wrap_t: TextureAddressMode::Repeat,
        mag_filter: TextureFilterMode::Linear,
        min_filter: TextureMinFilter::LinearMipmapLinear,
    };

    /// Stable index into the bounded 3×3×2×6 WebGPU sampler cache.
    pub const fn cache_index(self) -> usize {
        (((self.wrap_s as usize * 3 + self.wrap_t as usize) * 2 + self.mag_filter as usize) * 6)
            + self.min_filter as usize
    }

    /// True when any filtering stage is non-nearest (requires a filtered
    /// sampler rather than a point-sampling one).
    pub const fn needs_filtering(self) -> bool {
        matches!(self.mag_filter, TextureFilterMode::Linear)
            || matches!(
                self.min_filter,
                TextureMinFilter::Linear
                    | TextureMinFilter::LinearMipmapNearest
                    | TextureMinFilter::NearestMipmapLinear
                    | TextureMinFilter::LinearMipmapLinear
            )
    }

    /// Copy with mag/min filters forced to nearest (point sampling);
    /// wrap modes are preserved.
    pub const fn nearest_variant(self) -> Self {
        Self {
            mag_filter: TextureFilterMode::Nearest,
            min_filter: TextureMinFilter::NearestMipmapNearest,
            ..self
        }
    }

    /// Copy with mag/min filters forced to linear + trilinear mipmapping;
    /// wrap modes are preserved.
    pub const fn filtering_variant(self) -> Self {
        Self {
            mag_filter: TextureFilterMode::Linear,
            min_filter: TextureMinFilter::LinearMipmapLinear,
            ..self
        }
    }
}

impl TextureTransform {
    pub const IDENTITY: Self = Self {
        offset: [0.0; 2],
        scale: [1.0; 2],
        rotation: 0.0,
        tex_coord: 0,
    };
}

impl OpacityMode {
    fn from_raw(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Opaque),
            1 => Some(Self::Mask),
            2 => Some(Self::Blend),
            _ => None,
        }
    }
}

/// Stable, renderer-independent material record. Colours are linear; each texture field is a
/// SHA-256 HMC/resource digest, or all-zero when that slot is unbound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialRecord {
    pub id: u64,
    pub shading_model: ShadingModel,
    pub opacity_mode: OpacityMode,
    pub double_sided: bool,
    pub casts_shadow: bool,
    pub receives_shadow: bool,
    pub pickable: bool,
    pub multiply_vertex_color: bool,
    /// Enables the renderer's restrained, time-based vertex wind response.
    pub wind_animated: bool,
    pub base_color: [f32; 4],
    pub emissive: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub specular: f32,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    pub alpha_cutoff: f32,
    pub base_color_texture: [u8; 32],
    pub normal_texture: [u8; 32],
    /// glTF metallic-roughness texture dependency.
    pub metallic_roughness_texture: [u8; 32],
    /// glTF occlusion texture dependency; may differ from metallic-roughness.
    pub occlusion_texture: [u8; 32],
    pub emissive_texture: [u8; 32],
    /// Optional authored toon-ramp dependency; used only by `Stylized` materials.
    pub stylized_ramp_texture: [u8; 32],
    /// Base colour, normal, metallic-roughness, occlusion, emissive, stylized ramp.
    pub texture_transforms: [TextureTransform; 6],
    /// Base colour, normal, metallic-roughness, occlusion, emissive, stylized ramp.
    pub texture_samplers: [TextureSampler; 6],
    /// True when this MAT4 material is bound to an external `.emf` (`Q42EMF64`) companion.
    pub emf_companion_bound: bool,
    /// Full 256-bit BLAKE3 digest of the bound `.emf` (`Q42EMF64`) companion volume.
    pub emf_companion_blake3: [u8; 32],
    /// EMF Schema 134 epistemic class (`0=Empirical..=4=Fictional`).
    pub epistemic_class: u8,
    /// Spectral band validity bitmask inherited from the bound `.emf` companion.
    pub band_validity_mask: u8,
    /// MAT5 Clearcoat layer intensity `[0..1]`.
    pub clearcoat_weight: f32,
    /// MAT5 Clearcoat GGX roughness `[0..1]`.
    pub clearcoat_roughness: f32,
    /// MAT5 Clearcoat dielectric index of refraction (default `1.5`).
    pub clearcoat_ior: f32,
    /// MAT5 Dual-lobe subsurface scattering (BSSRDF) blend weight `[0..1]`.
    pub subsurface_weight: f32,
    /// MAT5 Chromatic subsurface scatter radii (RGB, metres/relative scale).
    pub subsurface_radius_rgb: [f32; 3],
    /// MAT5 Subsurface Henyey-Greenstein phase anisotropy `[-0.9..0.9]`.
    pub subsurface_anisotropy: f32,
    /// MAT5 Velvet / botanical fuzz sheen tint RGB `[0..1]`.
    pub sheen_color: [f32; 3],
    /// MAT5 Sheen Charlie roughness `[0..1]`.
    pub sheen_roughness: f32,
    /// MAT5 Anisotropic GGX tangent/bitangent strength `[-1..1]`.
    pub anisotropy_strength: f32,
    /// MAT5 Anisotropic highlight rotation in radians.
    pub anisotropy_rotation: f32,
    /// MAT5 Optical transmission / refraction blend weight `[0..1]`.
    pub transmission_weight: f32,
    /// MAT5 Base dielectric index of refraction (default `1.5`).
    pub ior: f32,
    /// MAT5 Beer-Lambert volume attenuation colour RGB `[0..1]`.
    pub attenuation_color: [f32; 3],
    /// MAT5 Beer-Lambert attenuation distance in metres (`0` = no absorption).
    pub attenuation_distance: f32,
    /// MAT5 Thin-walled dielectric surface flag (disables solid-volume refraction).
    pub thin_walled: bool,
    /// MAT5 Thin-film iridescence thickness in nanometres (`0` = disabled).
    pub thin_film_nm: f32,
    /// MAT5 Parallax Occlusion Mapping (POM) height depth `[0..0.15]`.
    pub height_scale: f32,
    /// MAT5 World-scale micro-detail spatial scale in metres (`0` = disabled).
    pub detail_scale_m: f32,
    /// MAT5 World-scale micro-detail normal perturbation strength `[0..4]`.
    pub detail_normal_strength: f32,
    /// MAT5 World-scale micro-detail roughness breakup amplitude `[0..1]`.
    pub detail_roughness_strength: f32,
    /// MAT5 explicit flag: heightfield for POM is packed in `normal_map.a`.
    pub normal_alpha_height: bool,
    /// MAT5 explicit flag: heightfield for POM is packed in `occlusion_map.r`.
    pub occlusion_red_height: bool,
}

/// 48-byte POD companion record binding a `MAT4` `material_id` to a `.emf` (`Q42EMF64`)
/// BLAKE3 digest, epistemic class, and spectral band validity mask.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct Mat4EmfCompanionBinding {
    pub material_id: u64,
    pub emf_companion_blake3: [u8; 32],
    pub epistemic_class: u8,
    pub band_validity_mask: u8,
    pub flags: u16,
    pub reserved: [u8; 4],
}

const _: () =
    assert!(core::mem::size_of::<Mat4EmfCompanionBinding>() == MAT4_EMF_COMPANION_BINDING_SIZE);

impl MaterialRecord {
    /// Compatibility material for legacy static meshes without a material section.
    pub const fn legacy_default() -> Self {
        Self {
            id: crate::q_hash("urn:qualia:material:legacy-default"),
            shading_model: ShadingModel::MetallicRoughness,
            opacity_mode: OpacityMode::Opaque,
            double_sided: false,
            casts_shadow: true,
            receives_shadow: true,
            pickable: true,
            multiply_vertex_color: true,
            wind_animated: false,
            base_color: [1.0, 1.0, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0],
            metallic: 0.0,
            roughness: 1.0,
            specular: 1.0,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            alpha_cutoff: 0.5,
            base_color_texture: [0; 32],
            normal_texture: [0; 32],
            metallic_roughness_texture: [0; 32],
            occlusion_texture: [0; 32],
            emissive_texture: [0; 32],
            stylized_ramp_texture: [0; 32],
            texture_transforms: [TextureTransform::IDENTITY; 6],
            texture_samplers: [TextureSampler::GLTF_DEFAULT; 6],
            emf_companion_bound: false,
            emf_companion_blake3: [0; 32],
            epistemic_class: EPISTEMIC_CLASS_EMPIRICAL,
            band_validity_mask: 0,
            clearcoat_weight: 0.0,
            clearcoat_roughness: 0.0,
            clearcoat_ior: 1.5,
            subsurface_weight: 0.0,
            subsurface_radius_rgb: [1.0, 0.2, 0.1],
            subsurface_anisotropy: 0.0,
            sheen_color: [0.0, 0.0, 0.0],
            sheen_roughness: 0.5,
            anisotropy_strength: 0.0,
            anisotropy_rotation: 0.0,
            transmission_weight: 0.0,
            ior: 1.5,
            attenuation_color: [1.0, 1.0, 1.0],
            attenuation_distance: 0.0,
            thin_walled: false,
            thin_film_nm: 0.0,
            height_scale: 0.0,
            detail_scale_m: 0.0,
            detail_normal_strength: 0.0,
            detail_roughness_strength: 0.0,
            normal_alpha_height: false,
            occlusion_red_height: false,
        }
    }

    /// True when any `MAT5` extended optical BSDF, POM, or micro-detail parameter diverges from
    /// legacy `MAT4` defaults.
    #[inline]
    pub fn uses_mat5_extensions(&self) -> bool {
        self.clearcoat_weight > 0.0
            || self.clearcoat_roughness > 0.0
            || (self.clearcoat_ior - 1.5).abs() > 1e-6
            || self.subsurface_weight > 0.0
            || (self.subsurface_radius_rgb[0] - 1.0).abs() > 1e-6
            || (self.subsurface_radius_rgb[1] - 0.2).abs() > 1e-6
            || (self.subsurface_radius_rgb[2] - 0.1).abs() > 1e-6
            || self.subsurface_anisotropy.abs() > 1e-6
            || self.sheen_color.iter().any(|&c| c > 0.0)
            || (self.sheen_roughness - 0.5).abs() > 1e-6
            || self.anisotropy_strength.abs() > 1e-6
            || self.anisotropy_rotation.abs() > 1e-6
            || self.transmission_weight > 0.0
            || (self.ior - 1.5).abs() > 1e-6
            || self.attenuation_distance > 0.0
            || self.attenuation_color.iter().any(|&c| (c - 1.0).abs() > 1e-6)
            || self.thin_walled
            || self.thin_film_nm > 0.0
            || self.height_scale > 0.0
            || self.detail_scale_m > 0.0
            || self.detail_normal_strength > 0.0
            || self.detail_roughness_strength > 0.0
            || self.normal_alpha_height
            || self.occlusion_red_height
    }

    /// Bind a `.emf` (`Q42EMF64`) companion BLAKE3 digest, epistemic class, and band validity mask.
    #[inline]
    pub fn bind_emf_companion(
        &mut self,
        emf_companion_blake3: [u8; 32],
        epistemic_class: u8,
        band_validity_mask: u8,
    ) {
        self.emf_companion_bound = true;
        self.emf_companion_blake3 = emf_companion_blake3;
        self.epistemic_class = epistemic_class;
        self.band_validity_mask = band_validity_mask;
    }

    /// True when an `.emf` companion flag or non-zero BLAKE3 digest is bound to this material.
    #[inline]
    pub const fn has_emf_companion(&self) -> bool {
        self.emf_companion_bound || !is_zero_digest(&self.emf_companion_blake3)
    }

    /// True when the specified spectral band bit (`0..8`) is valid on this material's companion.
    #[inline]
    pub const fn is_spectral_band_valid(&self, band_index: u8) -> bool {
        band_index < 8 && (self.band_validity_mask & (1u8 << band_index)) != 0
    }

    /// Export this material's `.emf` companion metadata as a 48-byte [`Mat4EmfCompanionBinding`].
    #[inline]
    pub const fn to_emf_companion_binding(&self) -> Option<Mat4EmfCompanionBinding> {
        if !self.has_emf_companion() {
            return None;
        }
        let mut flags = FLAG_MAT4_EMF_COMPANION_BOUND;
        if self.band_validity_mask != 0 {
            flags |= FLAG_MAT4_SPECTRAL_BAND_GATED;
        }
        Some(Mat4EmfCompanionBinding {
            material_id: self.id,
            emf_companion_blake3: self.emf_companion_blake3,
            epistemic_class: self.epistemic_class,
            band_validity_mask: self.band_validity_mask,
            flags,
            reserved: [0u8; 4],
        })
    }

    /// Apply a decoded [`Mat4EmfCompanionBinding`] when `binding.material_id == self.id`.
    #[inline]
    pub fn apply_emf_companion_binding(&mut self, binding: &Mat4EmfCompanionBinding) -> bool {
        if binding.material_id != self.id {
            return false;
        }
        self.bind_emf_companion(
            binding.emf_companion_blake3,
            binding.epistemic_class,
            binding.band_validity_mask,
        );
        true
    }
}

const fn is_zero_digest(digest: &[u8; 32]) -> bool {
    let mut i = 0;
    while i < 32 {
        if digest[i] != 0 {
            return false;
        }
        i += 1;
    }
    true
}

/// A contiguous triangle-index interval bound to one stable material identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubmeshRange {
    pub first_index: u32,
    pub index_count: u32,
    pub material_id: u64,
    /// Optional stable semantic entity hash; zero means no per-submesh identity.
    pub semantic_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaterialSectionError {
    Empty,
    CountLimit,
    SizeOverflow,
    OutputTooSmall { needed: usize, got: usize },
    Header,
    Version(u16),
    Layout,
    UnknownFlags(u16),
    InvalidModel(u8),
    InvalidOpacity(u8),
    InvalidMaterial { index: usize },
    MaterialOrder { index: usize },
    UnknownMaterial { range: usize, id: u64 },
    InvalidRange { index: usize },
    RangeOrder { index: usize },
    PayloadLength { expected: usize, got: usize },
    OutputCountTooSmall,
}

impl std::fmt::Display for MaterialSectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, ".10d MAT5/MAT4/MAT3/MAT2/MAT1 material section: {self:?}")
    }
}

impl std::error::Error for MaterialSectionError {}

/// Exact encoded size for a compact MAT4 section. `None` means an invalid count or arithmetic overflow.
pub fn encoded_len(material_count: usize, range_count: usize) -> Option<usize> {
    if material_count == 0
        || range_count == 0
        || material_count > MAX_MATERIALS
        || range_count > MAX_SUBMESH_RANGES
    {
        return None;
    }
    MATERIAL_SECTION_HEADER_SIZE
        .checked_add(material_count.checked_mul(MATERIAL_RECORD_SIZE)?)?
        .checked_add(range_count.checked_mul(SUBMESH_RANGE_SIZE)?)
}

/// Write a canonical MAT4 or MAT5 section (auto-selecting MAT5 when any material uses MAT5 optical
/// extensions) into a caller-owned output buffer.
pub fn encode_material_section(
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    mesh_index_count: u32,
    out: &mut [u8],
) -> Result<usize, MaterialSectionError> {
    super::material_section_codec::encode(materials, ranges, mesh_index_count, out)
}

/// Decode MAT1 through MAT5 into caller-owned arrays. Both outputs must fit the encoded counts.
pub fn decode_material_section_into(
    bytes: &[u8],
    mesh_index_count: u32,
    materials_out: &mut [MaterialRecord],
    ranges_out: &mut [SubmeshRange],
) -> Result<(usize, usize), MaterialSectionError> {
    super::material_section_codec::decode(bytes, mesh_index_count, materials_out, ranges_out)
}

/// Inspect validated MAT1–MAT5 layout/counts without allocating output records.
pub fn material_section_counts(bytes: &[u8]) -> Result<(usize, usize), MaterialSectionError> {
    super::material_section_codec::counts(bytes)
}

/// Validate material/range arrays with the exact rules used by MAT4/MAT5 encoding.
pub fn validate_material_bindings(
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    mesh_index_count: u32,
) -> Result<(), MaterialSectionError> {
    validate_records(materials, ranges, mesh_index_count)
}

/// Shared record/range validator behind `validate_material_bindings`.
///
/// Fails closed on: empty inputs, counts above `MAX_MATERIALS` /
/// `MAX_SUBMESH_RANGES`, `id == 0` or non-monotonic material ordering,
/// non-finite or out-of-bounds scalar fields (colour 0–1, emissive
/// 0–`MAX_EMISSIVE_FACTOR`, normal scale 0–8, etc.), unsupported
/// `tex_coord` values, and submesh ranges that are non-triangle-aligned,
/// out of `mesh_index_count`, reference an unknown material, or do not
/// tile `[0, mesh_index_count)` contiguously in declared order.
pub(super) fn validate_records(
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    mesh_index_count: u32,
) -> Result<(), MaterialSectionError> {
    if materials.is_empty() || ranges.is_empty() {
        return Err(MaterialSectionError::Empty);
    }
    if materials.len() > MAX_MATERIALS || ranges.len() > MAX_SUBMESH_RANGES {
        return Err(MaterialSectionError::CountLimit);
    }
    for (index, material) in materials.iter().enumerate() {
        let floats = material
            .base_color
            .iter()
            .chain(material.emissive.iter())
            .copied()
            .chain([
                material.metallic,
                material.roughness,
                material.specular,
                material.normal_scale,
                material.occlusion_strength,
                material.alpha_cutoff,
            ]);
        if material.id == 0
            || floats.clone().any(|value| !value.is_finite())
            || material
                .base_color
                .iter()
                .any(|&value| !(0.0..=1.0).contains(&value))
            || material
                .emissive
                .iter()
                .any(|&value| !(0.0..=MAX_EMISSIVE_FACTOR).contains(&value))
            || !(0.0..=1.0).contains(&material.metallic)
            || !(0.0..=1.0).contains(&material.roughness)
            || !(0.0..=1.0).contains(&material.specular)
            || !(0.0..=8.0).contains(&material.normal_scale)
            || !(0.0..=1.0).contains(&material.occlusion_strength)
            || !(0.0..=1.0).contains(&material.alpha_cutoff)
            || material.texture_transforms.iter().any(|transform| {
                transform
                    .offset
                    .iter()
                    .chain(transform.scale.iter())
                    .chain(std::iter::once(&transform.rotation))
                    .any(|value| !value.is_finite() || value.abs() > 1_000_000.0)
                    || transform.tex_coord != 0
            })
            || (index > 0 && materials[index - 1].id >= material.id)
        {
            return Err(if index > 0 && materials[index - 1].id >= material.id {
                MaterialSectionError::MaterialOrder { index }
            } else {
                MaterialSectionError::InvalidMaterial { index }
            });
        }
        super::material_mat5::validate_mat5_fields(material, index)?;
    }
    let mut previous_end = 0u32;
    for (index, range) in ranges.iter().enumerate() {
        if materials
            .binary_search_by_key(&range.material_id, |material| material.id)
            .is_err()
        {
            return Err(MaterialSectionError::UnknownMaterial {
                range: index,
                id: range.material_id,
            });
        }
        let Some(end) = range.first_index.checked_add(range.index_count) else {
            return Err(MaterialSectionError::InvalidRange { index });
        };
        if range.index_count == 0
            || range.first_index % 3 != 0
            || range.index_count % 3 != 0
            || end > mesh_index_count
        {
            return Err(MaterialSectionError::InvalidRange { index });
        }
        if range.first_index != previous_end {
            return Err(MaterialSectionError::RangeOrder { index });
        }
        previous_end = end;
    }
    if previous_end != mesh_index_count {
        return Err(MaterialSectionError::RangeOrder {
            index: ranges.len(),
        });
    }
    Ok(())
}

/// Exact encoded byte size for a MAT4 `.emf` companion binding sidecar (`MAGIC_MEMF`).
pub fn mat4_emf_companion_encoded_len(count: usize) -> Option<usize> {
    if count > MAX_MATERIALS {
        return None;
    }
    MAT4_EMF_COMPANION_HEADER_SIZE
        .checked_add(count.checked_mul(MAT4_EMF_COMPANION_BINDING_SIZE)?)
}

/// Encode MAT4 `.emf` (`Q42EMF64`) companion bindings into caller-owned `out`. Zero heap.
pub fn encode_mat4_emf_companion_bindings(
    bindings: &[Mat4EmfCompanionBinding],
    out: &mut [u8],
) -> Result<usize, MaterialSectionError> {
    let needed = mat4_emf_companion_encoded_len(bindings.len())
        .ok_or(MaterialSectionError::CountLimit)?;
    if out.len() < needed {
        return Err(MaterialSectionError::OutputTooSmall {
            needed,
            got: out.len(),
        });
    }
    out[..MAT4_EMF_COMPANION_HEADER_SIZE].fill(0);
    out[..4].copy_from_slice(&MAGIC_MEMF);
    out[4..6].copy_from_slice(&MAT4_EMF_COMPANION_VERSION.to_le_bytes());
    out[6..8].copy_from_slice(&(bindings.len() as u16).to_le_bytes());

    let mut offset = MAT4_EMF_COMPANION_HEADER_SIZE;
    for (index, binding) in bindings.iter().enumerate() {
        if binding.material_id == 0 || binding.epistemic_class > EPISTEMIC_CLASS_FICTIONAL {
            return Err(MaterialSectionError::InvalidMaterial { index });
        }
        out[offset..offset + MAT4_EMF_COMPANION_BINDING_SIZE]
            .copy_from_slice(bytemuck::bytes_of(binding));
        offset += MAT4_EMF_COMPANION_BINDING_SIZE;
    }
    Ok(needed)
}

/// Decode a MAT4 `.emf` companion binding sidecar into caller-owned `out`. Zero heap.
pub fn decode_mat4_emf_companion_bindings_into(
    bytes: &[u8],
    out: &mut [Mat4EmfCompanionBinding],
) -> Result<usize, MaterialSectionError> {
    if bytes.len() < MAT4_EMF_COMPANION_HEADER_SIZE || bytes[..4] != MAGIC_MEMF {
        return Err(MaterialSectionError::Header);
    }
    let version = read_u16(bytes, 4);
    if version != MAT4_EMF_COMPANION_VERSION {
        return Err(MaterialSectionError::Version(version));
    }
    let count = read_u16(bytes, 6) as usize;
    if count > MAX_MATERIALS {
        return Err(MaterialSectionError::CountLimit);
    }
    let expected = MAT4_EMF_COMPANION_HEADER_SIZE + count * MAT4_EMF_COMPANION_BINDING_SIZE;
    if bytes.len() != expected {
        return Err(MaterialSectionError::PayloadLength {
            expected,
            got: bytes.len(),
        });
    }
    if out.len() < count {
        return Err(MaterialSectionError::OutputCountTooSmall);
    }
    for (index, dst) in out.iter_mut().take(count).enumerate() {
        let start = MAT4_EMF_COMPANION_HEADER_SIZE + index * MAT4_EMF_COMPANION_BINDING_SIZE;
        let binding: Mat4EmfCompanionBinding =
            bytemuck::pod_read_unaligned(&bytes[start..start + MAT4_EMF_COMPANION_BINDING_SIZE]);
        if binding.material_id == 0 || binding.epistemic_class > EPISTEMIC_CLASS_FICTIONAL {
            return Err(MaterialSectionError::InvalidMaterial { index });
        }
        *dst = binding;
    }
    Ok(count)
}

/// Serialise the MAT1-compatible 256-byte record: `id`, shading/opacity
/// tags, the packed flag word, 13 LE `f32` PBR scalars, then six 32-byte
/// texture digests. `out` must be at least `MATERIAL_V1_RECORD_SIZE`.
pub(super) fn encode_material(material: &MaterialRecord, out: &mut [u8]) {
    out[..8].copy_from_slice(&material.id.to_le_bytes());
    out[8] = material.shading_model as u8;
    out[9] = material.opacity_mode as u8;
    let flags = u16::from(material.double_sided) * FLAG_DOUBLE_SIDED
        | u16::from(material.casts_shadow) * FLAG_CASTS_SHADOW
        | u16::from(material.receives_shadow) * FLAG_RECEIVES_SHADOW
        | u16::from(material.pickable) * FLAG_PICKABLE
        | u16::from(material.multiply_vertex_color) * FLAG_VERTEX_COLOR_MULTIPLY
        | u16::from(material.has_emf_companion()) * FLAG_MAT4_EMF_COMPANION_BOUND
        | u16::from(material.band_validity_mask != 0) * FLAG_MAT4_SPECTRAL_BAND_GATED;
    out[10..12].copy_from_slice(&flags.to_le_bytes());
    let mut offset = 12;
    for value in material.base_color.into_iter().chain(material.emissive) {
        write_f32(out, &mut offset, value);
    }
    for value in [
        material.metallic,
        material.roughness,
        material.specular,
        material.normal_scale,
        material.occlusion_strength,
        material.alpha_cutoff,
    ] {
        write_f32(out, &mut offset, value);
    }
    for digest in [
        material.base_color_texture,
        material.normal_texture,
        material.metallic_roughness_texture,
        material.occlusion_texture,
        material.emissive_texture,
        material.stylized_ramp_texture,
    ] {
        out[offset..offset + 32].copy_from_slice(&digest);
        offset += 32;
    }
}

/// Decode one MAT1-compatible record. Fails on unknown shading/opacity
/// tags, flag bits outside `KNOWN_FLAGS`, or `id == 0` (reported as
/// `InvalidMaterial { index }` using the caller's record position).
/// Fields beyond the v1 layout (transforms, samplers, `wind_animated`)
/// come back as defaults for the versioned wrapper to overwrite.
pub(super) fn decode_material(
    bytes: &[u8],
    index: usize,
) -> Result<MaterialRecord, MaterialSectionError> {
    let model =
        ShadingModel::from_raw(bytes[8]).ok_or(MaterialSectionError::InvalidModel(bytes[8]))?;
    let opacity =
        OpacityMode::from_raw(bytes[9]).ok_or(MaterialSectionError::InvalidOpacity(bytes[9]))?;
    let flags = read_u16(bytes, 10);
    if flags & !KNOWN_FLAGS != 0 {
        return Err(MaterialSectionError::UnknownFlags(flags));
    }
    let mut offset = 12;
    let mut values = [0.0f32; 13];
    for value in &mut values {
        *value = read_f32(bytes, offset);
        offset += 4;
    }
    let record = MaterialRecord {
        id: read_u64(bytes, 0),
        shading_model: model,
        opacity_mode: opacity,
        double_sided: flags & FLAG_DOUBLE_SIDED != 0,
        casts_shadow: flags & FLAG_CASTS_SHADOW != 0,
        receives_shadow: flags & FLAG_RECEIVES_SHADOW != 0,
        pickable: flags & FLAG_PICKABLE != 0,
        multiply_vertex_color: flags & FLAG_VERTEX_COLOR_MULTIPLY != 0,
        wind_animated: false,
        base_color: values[..4].try_into().expect("fixed material base color"),
        emissive: values[4..7].try_into().expect("fixed material emissive"),
        metallic: values[7],
        roughness: values[8],
        specular: values[9],
        normal_scale: values[10],
        occlusion_strength: values[11],
        alpha_cutoff: values[12],
        base_color_texture: bytes[64..96].try_into().expect("checked record bounds"),
        normal_texture: bytes[96..128].try_into().expect("checked record bounds"),
        metallic_roughness_texture: bytes[128..160].try_into().expect("checked record bounds"),
        occlusion_texture: bytes[160..192].try_into().expect("checked record bounds"),
        emissive_texture: bytes[192..224].try_into().expect("checked record bounds"),
        stylized_ramp_texture: bytes[224..256].try_into().expect("checked record bounds"),
        texture_transforms: [TextureTransform::IDENTITY; 6],
        texture_samplers: [TextureSampler::GLTF_DEFAULT; 6],
        emf_companion_bound: flags & FLAG_MAT4_EMF_COMPANION_BOUND != 0,
        emf_companion_blake3: [0; 32],
        epistemic_class: EPISTEMIC_CLASS_EMPIRICAL,
        band_validity_mask: 0,
        ..MaterialRecord::legacy_default()
    };
    if record.id == 0 {
        return Err(MaterialSectionError::InvalidMaterial { index });
    }
    Ok(record)
}

fn write_f32(out: &mut [u8], offset: &mut usize, value: f32) {
    out[*offset..*offset + 4].copy_from_slice(&value.to_le_bytes());
    *offset += 4;
}
/// Little-endian `u16` at `offset`; panics if `bytes[offset..offset+2]`
/// is out of range (callers pre-validate record bounds).
pub(super) fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}
/// Little-endian `u32` at `offset`; panics on out-of-range slice.
pub(super) fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("checked record bounds"),
    )
}
/// Little-endian `u64` at `offset`; panics on out-of-range slice.
pub(super) fn read_u64(bytes: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(
        bytes[offset..offset + 8]
            .try_into()
            .expect("checked record bounds"),
    )
}
fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("checked record bounds"),
    )
}

#[cfg(test)]
#[path = "material_section_tests.rs"]
mod tests;

#[cfg(test)]
mod emf_companion_tests {
    use super::*;

    #[test]
    fn mat4_emf_companion_binding_flags_and_sidecar_roundtrip() {
        let mut mat = MaterialRecord::legacy_default();
        mat.id = 4242;
        assert!(!mat.has_emf_companion());
        assert_eq!(mat.to_emf_companion_binding(), None);

        let digest = [0xCD; 32];
        mat.bind_emf_companion(digest, EPISTEMIC_CLASS_MODEL_ESTIMATE, 0b0001_0111);
        assert!(mat.has_emf_companion());
        assert!(mat.is_spectral_band_valid(0));
        assert!(!mat.is_spectral_band_valid(3));
        assert!(mat.is_spectral_band_valid(4));

        let binding = mat.to_emf_companion_binding().unwrap();
        assert_eq!(binding.material_id, 4242);
        assert_eq!(binding.emf_companion_blake3, digest);
        assert_eq!(binding.epistemic_class, EPISTEMIC_CLASS_MODEL_ESTIMATE);
        assert_eq!(binding.band_validity_mask, 0b0001_0111);
        assert_eq!(
            binding.flags,
            FLAG_MAT4_EMF_COMPANION_BOUND | FLAG_MAT4_SPECTRAL_BAND_GATED
        );

        let sidecar_len = mat4_emf_companion_encoded_len(1).unwrap();
        let mut sidecar = [0u8; 64];
        let written = encode_mat4_emf_companion_bindings(&[binding], &mut sidecar).unwrap();
        assert_eq!(written, sidecar_len);

        let mut decoded_bindings = [Mat4EmfCompanionBinding::zeroed(); 2];
        let count =
            decode_mat4_emf_companion_bindings_into(&sidecar[..written], &mut decoded_bindings)
                .unwrap();
        assert_eq!(count, 1);
        assert_eq!(decoded_bindings[0], binding);

        // Verify MAT4 encodes the FLAG_MAT4_EMF_COMPANION_BOUND flag cleanly and applies back.
        let ranges = [SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: 4242,
            semantic_id: 0,
        }];
        let mut mat4_bytes = vec![0u8; encoded_len(1, 1).unwrap()];
        encode_material_section(&[mat], &ranges, 3, &mut mat4_bytes).unwrap();
        let mut decoded_mats = [MaterialRecord::legacy_default(); 1];
        let mut decoded_ranges = ranges;
        decode_material_section_into(&mat4_bytes, 3, &mut decoded_mats, &mut decoded_ranges)
            .unwrap();
        assert!(decoded_mats[0].emf_companion_bound);
        assert!(decoded_mats[0].apply_emf_companion_binding(&decoded_bindings[0]));
        assert_eq!(decoded_mats[0].emf_companion_blake3, digest);
        assert_eq!(
            decoded_mats[0].epistemic_class,
            EPISTEMIC_CLASS_MODEL_ESTIMATE
        );
        assert_eq!(decoded_mats[0].band_validity_mask, 0b0001_0111);
    }
}
