// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! GPU ABI types, configuration, and fail-closed errors for the curved Earth-surface
//! PMTiles/MVT vector overlay and MSDF/SDF label atlas pipeline (`vector_types.rs`).

use bytemuck::{Pod, Zeroable};

/// Default GPU capacity for vector feature vertices (`65,536` vertices = `3 MiB`).
pub const DEFAULT_MAX_VECTOR_VERTICES: u32 = 65_536;
/// Default GPU capacity for vector feature triangle indices (`196,608` indices).
pub const DEFAULT_MAX_VECTOR_INDICES: u32 = 196_608;
/// Default GPU capacity for curved MSDF/SDF glyph instances (`8,192` glyphs).
pub const DEFAULT_MAX_SDF_GLYPHS: u32 = 8_192;

/// Semantic vector layer classification driving shader casing, ripple, and lighting branches.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorFeatureKind {
    Road = 0,
    Waterway = 1,
    BuildingFootprint = 2,
    Contour = 3,
}

/// `48`-byte GPU vertex for curved Earth-surface vector geometry (`vs_vector_feature`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct VectorOverlayVertex {
    pub rel_pos_m: [f32; 3],
    pub feature_kind: u32,
    pub normal_enu: [f32; 3],
    pub layer_bias_m: f32,
    pub edge_uv: [f32; 2],
    pub fill_rgba8: u32,
    pub casing_rgba8: u32,
}

const _: () = assert!(core::mem::size_of::<VectorOverlayVertex>() == 48);

/// `48`-byte GPU instance descriptor for curve-following MSDF/SDF glyphs (`vs_sdf_label`).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct SdfGlyphInstanceGpu {
    /// `xyz` = 3D world-rel ENU anchor when `w > 0.5`; `xy` = 2D screen pixel center when `w <= 0.5`.
    pub anchor_and_mode: [f32; 4],
    /// `[half_w_px, half_h_px, cos_angle, sin_angle]`.
    pub quad_metrics: [f32; 4],
    /// `[atlas_glyph_slot, fill_rgba8, halo_rgba8, flags]`.
    pub glyph_and_colors: [u32; 4],
}

const _: () = assert!(core::mem::size_of::<SdfGlyphInstanceGpu>() == 48);

/// `144`-byte `std140`-aligned uniform block shared by vector features and SDF labels.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct VectorOverlayUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub camera_rel_pos_and_planet_r: [f32; 4],
    pub viewport_and_zoom: [f32; 4],
    pub sun_and_time: [f32; 4],
    pub style_and_sdf_params: [f32; 4],
    pub aerial_inscatter_and_haze: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<VectorOverlayUniforms>() == 144);

impl Default for VectorOverlayUniforms {
    fn default() -> Self {
        Self {
            view_proj: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            camera_rel_pos_and_planet_r: [0.0, 2.0, 0.0, 6_371_008.8],
            viewport_and_zoom: [1920.0, 1080.0, 14.0, 1.0],
            sun_and_time: [0.35, 0.86, 0.37, 0.0],
            style_and_sdf_params: [0.76, 0.08, 0.06, 0.22],
            aerial_inscatter_and_haze: [0.58, 0.72, 0.88, 2.4e-5],
        }
    }
}

/// Fail-closed capacity and atlas upload errors for `VectorOverlayPipeline`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VectorPipelineError {
    VertexCapacityExceeded { requested: usize, capacity: u32 },
    IndexCapacityExceeded { requested: usize, capacity: u32 },
    GlyphCapacityExceeded { requested: usize, capacity: u32 },
    InvalidAtlasDimensions { width: u32, height: u32, byte_len: usize },
}

impl core::fmt::Display for VectorPipelineError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::VertexCapacityExceeded {
                requested,
                capacity,
            } => write!(f, "vector vertices {requested} exceed capacity {capacity}"),
            Self::IndexCapacityExceeded {
                requested,
                capacity,
            } => write!(f, "vector indices {requested} exceed capacity {capacity}"),
            Self::GlyphCapacityExceeded {
                requested,
                capacity,
            } => write!(f, "SDF glyphs {requested} exceed capacity {capacity}"),
            Self::InvalidAtlasDimensions {
                width,
                height,
                byte_len,
            } => write!(
                f,
                "invalid RGBA8 SDF atlas dimensions {width}x{height} for {byte_len} bytes"
            ),
        }
    }
}

impl std::error::Error for VectorPipelineError {}

/// Pipeline creation configuration for `VectorOverlayPipeline`.
#[derive(Debug, Clone, Copy)]
pub struct VectorPipelineConfig {
    pub color_format: etalon::TextureFormat,
    pub depth_format: Option<etalon::TextureFormat>,
    pub reverse_z: bool,
    pub sample_count: u32,
    pub max_vertices: u32,
    pub max_indices: u32,
    pub max_glyphs: u32,
}

impl Default for VectorPipelineConfig {
    fn default() -> Self {
        Self {
            color_format: etalon::TextureFormat::Rgba8Unorm,
            depth_format: Some(etalon::TextureFormat::Depth32Float),
            reverse_z: true,
            sample_count: 1,
            max_vertices: DEFAULT_MAX_VECTOR_VERTICES,
            max_indices: DEFAULT_MAX_VECTOR_INDICES,
            max_glyphs: DEFAULT_MAX_SDF_GLYPHS,
        }
    }
}
