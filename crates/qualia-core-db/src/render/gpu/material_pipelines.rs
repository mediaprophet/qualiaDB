// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Forward material pipeline variants with backface culling (`Some(Face::Back)` for closed
//! opaque meshes, `None` strictly for `double_sided`/`Blend`), lazy secondary compilation,
//! `u_encode_srgb` WebGL2 override, and `4×` MSAA + `alpha_to_coverage_enabled: true` for
//! `OpacityMode::Mask` foliage on supported tiers (`SHD-09`).

use crate::container_10d::OpacityMode;
use std::sync::{Arc, OnceLock};

/// Material texture binding layout selected by backend (`Decision #7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum MaterialBindingMode {
    /// WebGPU/Native: `@group(1) @binding(3..=5)` SVT, `@group(2) @binding(1..=6)` separate maps.
    Group1SvtSeparateMaps,
    /// WebGL2: 4-layer `RGBA8Unorm` `texture_2d_array` `[BaseColor, Normal, ORM, Emissive]` at `@group(2) @binding(1)`.
    WebGl2Packed4LayerArray,
}

#[inline]
#[allow(dead_code)]
pub(crate) const fn resolve_material_binding_mode(is_wasm_emulated_gl: bool) -> MaterialBindingMode {
    if is_wasm_emulated_gl {
        MaterialBindingMode::WebGl2Packed4LayerArray
    } else {
        MaterialBindingMode::Group1SvtSeparateMaps
    }
}

impl MaterialBindingMode {
    #[inline]
    #[allow(dead_code)]
    pub(crate) const fn material_texture_units(self) -> u32 {
        match self {
            Self::Group1SvtSeparateMaps => 8, // 6 material maps + 2 SVT maps in @group(1)
            Self::WebGl2Packed4LayerArray => 2, // 1x 4-layer array + 1x stylized ramp
        }
    }
}

/// Resolved rasterization & multisample policy for a forward mesh material draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MaterialPipelinePolicy {
    pub cull_mode: Option<etalon::Face>,
    pub sample_count: u32,
    pub alpha_to_coverage_enabled: bool,
}

/// Resolves canonical backface culling and `4×` MSAA alpha-to-coverage state for a draw.
/// Closed opaque/masked meshes enforce `Some(Face::Back)`; `None` is reserved strictly for
/// `double_sided` leaf cards / cloth / thin sheets and transparent `Blend` draws.
#[inline]
pub(crate) const fn resolve_material_pipeline_policy(
    opacity_mode: OpacityMode,
    double_sided: bool,
    msaa4_a2c_supported: bool,
) -> MaterialPipelinePolicy {
    match opacity_mode {
        OpacityMode::Opaque => MaterialPipelinePolicy {
            cull_mode: if double_sided {
                None
            } else {
                Some(etalon::Face::Back)
            },
            sample_count: 1,
            alpha_to_coverage_enabled: false,
        },
        OpacityMode::Mask => MaterialPipelinePolicy {
            cull_mode: if double_sided {
                None
            } else {
                Some(etalon::Face::Back)
            },
            sample_count: if msaa4_a2c_supported { 4 } else { 1 },
            alpha_to_coverage_enabled: msaa4_a2c_supported,
        },
        OpacityMode::Blend => MaterialPipelinePolicy {
            cull_mode: None,
            sample_count: 1,
            alpha_to_coverage_enabled: false,
        },
    }
}

type VariantBuilder =
    Arc<dyn Fn(bool, MaterialPipelinePolicy, bool) -> etalon::RenderPipeline + Send + Sync>;

pub(super) struct MaterialPipelines {
    is_transparent: bool,
    // [missing_maps: 0|1][double_sided: 0|1][msaa4_a2c: 0|1]
    variants: [[[OnceLock<etalon::RenderPipeline>; 2]; 2]; 2],
    // Reverse-Z (`CompareFunction::GreaterEqual`) lazy variants with identical indexing.
    variants_rev_z: [[[OnceLock<etalon::RenderPipeline>; 2]; 2]; 2],
    builder: VariantBuilder,
}

pub(super) fn has_missing_maps(shading_model: u32, flags: [u32; 4], extra: [u32; 4]) -> bool {
    flags
        .into_iter()
        .chain(
            extra[..if shading_model == 1 { 2 } else { 1 }]
                .iter()
                .copied(),
        )
        .any(|flag| flag == 0)
}

impl MaterialPipelines {
    /// Builds a lazy variant set covering backface-culled opaque, `double_sided` (`cull_mode: None`),
    /// `4×` MSAA + `alpha_to_coverage_enabled: true` foliage mask, and Reverse-Z `GreaterEqual` pipelines.
    #[allow(clippy::too_many_arguments)]
    pub fn new_variant_set(
        device: etalon::Device,
        shader: etalon::ShaderModule,
        layout: etalon::PipelineLayout,
        label: String,
        target_format: etalon::TextureFormat,
        depth_stencil: Option<etalon::DepthStencilState>,
        vertex_buffers: Vec<etalon::VertexBufferLayout<'static>>,
        target_blend: Option<etalon::BlendState>,
        is_transparent: bool,
        primary_missing: bool,
        encode_srgb_override: Option<f64>,
    ) -> Self {
        let builder: VariantBuilder =
            Arc::new(move |missing: bool, policy: MaterialPipelinePolicy, reverse_z: bool| {
                let mut constants_vec: Vec<(&str, f64)> = Vec::with_capacity(2);
                if missing {
                    constants_vec.push(("SKIP_ABSENT_MATERIAL_MAPS", 1.0));
                }
                if let Some(srgb_val) = encode_srgb_override {
                    constants_vec.push(("u_encode_srgb", srgb_val));
                }
                let buffers: Vec<Option<etalon::VertexBufferLayout<'static>>> =
                    vertex_buffers.iter().cloned().map(Some).collect();
                let blend = if policy.alpha_to_coverage_enabled {
                    None
                } else {
                    target_blend
                };
                let multisample = etalon::MultisampleState {
                    count: policy.sample_count,
                    mask: !0,
                    alpha_to_coverage_enabled: policy.alpha_to_coverage_enabled,
                };
                let effective_depth = depth_stencil.clone().map(|mut ds| {
                    if reverse_z {
                        ds.depth_compare = Some(etalon::CompareFunction::GreaterEqual);
                    }
                    ds
                });
                device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                    label: Some(&label),
                    layout: Some(&layout),
                    vertex: etalon::VertexState {
                        module: &shader,
                        entry_point: Some("vertex_main"),
                        compilation_options: Default::default(),
                        buffers: &buffers,
                    },
                    fragment: Some(etalon::FragmentState {
                        module: &shader,
                        entry_point: Some("fragment_main"),
                        compilation_options: etalon::PipelineCompilationOptions {
                            constants: &constants_vec,
                            ..Default::default()
                        },
                        targets: &[Some(etalon::ColorTargetState {
                            format: target_format,
                            blend,
                            write_mask: etalon::ColorWrites::ALL,
                        })],
                    }),
                    primitive: etalon::PrimitiveState {
                        topology: etalon::PrimitiveTopology::TriangleList,
                        front_face: etalon::FrontFace::Ccw,
                        cull_mode: policy.cull_mode,
                        ..Default::default()
                    },
                    depth_stencil: effective_depth,
                    multisample,
                    multiview_mask: None,
                    cache: None,
                })
            });
        let variants: [[[OnceLock<etalon::RenderPipeline>; 2]; 2]; 2] = Default::default();
        let variants_rev_z: [[[OnceLock<etalon::RenderPipeline>; 2]; 2]; 2] = Default::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let default_opacity = if is_transparent {
                OpacityMode::Blend
            } else {
                OpacityMode::Opaque
            };
            let primary_policy =
                resolve_material_pipeline_policy(default_opacity, is_transparent, false);
            let _ = variants[usize::from(primary_missing)][usize::from(is_transparent)][0]
                .get_or_init(|| (builder)(primary_missing, primary_policy, false));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = primary_missing;
        Self {
            is_transparent,
            variants,
            variants_rev_z,
            builder,
        }
    }

    /// Selects the single-sample pipeline for a draw honoring `double_sided` and `reverse_z`.
    pub fn select_for_draw_depth(
        &self,
        missing_maps: bool,
        double_sided: bool,
        reverse_z: bool,
    ) -> &etalon::RenderPipeline {
        let opacity_mode = if self.is_transparent {
            OpacityMode::Blend
        } else {
            OpacityMode::Opaque
        };
        let policy = resolve_material_pipeline_policy(opacity_mode, double_sided, false);
        let effective_ds = policy.cull_mode.is_none();
        let table = if reverse_z {
            &self.variants_rev_z
        } else {
            &self.variants
        };
        table[usize::from(missing_maps)][usize::from(effective_ds)][0]
            .get_or_init(|| (self.builder)(missing_maps, policy, reverse_z))
    }

    /// Selects the single-sample standard-Z pipeline for a draw honoring `double_sided`.
    pub fn select_for_draw(
        &self,
        missing_maps: bool,
        double_sided: bool,
    ) -> &etalon::RenderPipeline {
        self.select_for_draw_depth(missing_maps, double_sided, false)
    }

    /// Selects the `4×` MSAA + `alpha_to_coverage_enabled: true` pipeline honoring `reverse_z`.
    pub fn select_mask_msaa4_a2c_depth(
        &self,
        missing_maps: bool,
        double_sided: bool,
        reverse_z: bool,
    ) -> &etalon::RenderPipeline {
        let policy = resolve_material_pipeline_policy(OpacityMode::Mask, double_sided, true);
        let effective_ds = policy.cull_mode.is_none();
        let table = if reverse_z {
            &self.variants_rev_z
        } else {
            &self.variants
        };
        table[usize::from(missing_maps)][usize::from(effective_ds)][1]
            .get_or_init(|| (self.builder)(missing_maps, policy, reverse_z))
    }

    /// Selects the `4×` MSAA + `alpha_to_coverage_enabled: true` standard-Z pipeline.
    #[allow(dead_code)]
    pub fn select_mask_msaa4_a2c(
        &self,
        missing_maps: bool,
        double_sided: bool,
    ) -> &etalon::RenderPipeline {
        self.select_mask_msaa4_a2c_depth(missing_maps, double_sided, false)
    }

    /// Compatibility selector using default single-sample backface culling state.
    #[allow(dead_code)]
    pub fn select(&self, missing_maps: bool) -> &etalon::RenderPipeline {
        self.select_for_draw(missing_maps, self.is_transparent)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        has_missing_maps, resolve_material_binding_mode, resolve_material_pipeline_policy,
        MaterialBindingMode,
    };
    use crate::container_10d::OpacityMode;

    #[test]
    fn decision7_material_binding_mode_collapses_webgl2_texture_units() {
        let gl = resolve_material_binding_mode(true);
        let gpu = resolve_material_binding_mode(false);
        assert_eq!(gl, MaterialBindingMode::WebGl2Packed4LayerArray);
        assert_eq!(gpu, MaterialBindingMode::Group1SvtSeparateMaps);
        assert_eq!(gl.material_texture_units(), 2);
        assert_eq!(gpu.material_texture_units(), 8);
    }

    #[test]
    fn routing_checks_exactly_six_presence_lanes_for_every_mask() {
        for mask in 0..64u32 {
            let flags = std::array::from_fn(|i| (mask >> i) & 1);
            for parameters in [
                [0, 0],
                [1f32.to_bits(), 0.5f32.to_bits()],
                [u32::MAX, u32::MAX],
            ] {
                let extra = [
                    (mask >> 4) & 1,
                    (mask >> 5) & 1,
                    parameters[0],
                    parameters[1],
                ];
                assert_eq!(has_missing_maps(0, flags, extra), mask & 31 != 31);
                assert_eq!(has_missing_maps(1, flags, extra), mask != 63);
            }
        }
        assert!(!has_missing_maps(1, [2, 3, 4, 5], [6, 7, 0, 0]));
        assert!(!has_missing_maps(0, [1; 4], [1, 0, 0, 0]));
        assert!(has_missing_maps(1, [1; 4], [1, 0, 0, 0]));
    }

    #[test]
    fn pipeline_policy_enforces_backface_culling_and_msaa4_a2c_for_mask_foliage() {
        let closed_opaque = resolve_material_pipeline_policy(OpacityMode::Opaque, false, true);
        assert_eq!(closed_opaque.cull_mode, Some(etalon::Face::Back));
        assert_eq!(closed_opaque.sample_count, 1);
        assert!(!closed_opaque.alpha_to_coverage_enabled);

        let ds_cloth = resolve_material_pipeline_policy(OpacityMode::Opaque, true, true);
        assert_eq!(ds_cloth.cull_mode, None);

        let foliage_mask = resolve_material_pipeline_policy(OpacityMode::Mask, true, true);
        assert_eq!(foliage_mask.cull_mode, None);
        assert_eq!(foliage_mask.sample_count, 4);
        assert!(foliage_mask.alpha_to_coverage_enabled);

        let foliage_mask_closed = resolve_material_pipeline_policy(OpacityMode::Mask, false, true);
        assert_eq!(foliage_mask_closed.cull_mode, Some(etalon::Face::Back));
        assert_eq!(foliage_mask_closed.sample_count, 4);
        assert!(foliage_mask_closed.alpha_to_coverage_enabled);

        let foliage_mask_fallback = resolve_material_pipeline_policy(OpacityMode::Mask, true, false);
        assert_eq!(foliage_mask_fallback.sample_count, 1);
        assert!(!foliage_mask_fallback.alpha_to_coverage_enabled);

        let blend = resolve_material_pipeline_policy(OpacityMode::Blend, false, true);
        assert_eq!(blend.cull_mode, None);
        assert_eq!(blend.sample_count, 1);
        assert!(!blend.alpha_to_coverage_enabled);
    }
}
