// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Fixed WebGPU texture slots, `@group(1)` SVT default fallbacks, WebGL2 4-layer
//! `RGBA8Unorm` `texture_2d_array` packing, bounded sampler cache, and fallback texels.

use crate::container_10d::{
    TextureAddressMode, TextureFilterMode, TextureMinFilter, TextureSampler,
};

pub(super) const SAMPLER_VARIANTS: usize = 3 * 3 * 2 * 6;
pub(super) const SVT_GROUP1_INDIRECTION_BINDING: u32 = 3;
pub(super) const SVT_GROUP1_ATLAS_BINDING: u32 = 4;
pub(super) const SVT_GROUP1_SAMPLER_BINDING: u32 = 5;
pub(crate) const WEBGL2_MATERIAL_ARRAY_LAYERS: u32 = 4;

/// Pass/model `@group(1)` SVT resources (`@binding(3..=5)`), freeing `@group(2) @binding(5)` for `emissive_map`.
#[derive(Clone, Copy)]
pub(crate) struct SvtGroup1Bindings<'a> {
    pub indirection_view: &'a etalon::TextureView,
    pub physical_atlas_view: &'a etalon::TextureView,
    pub atlas_sampler: &'a etalon::Sampler,
}

/// Returns the three `@group(1)` layout entries (`3=indirection`, `4=physical atlas`, `5=sampler`).
#[allow(dead_code)]
pub(crate) fn svt_group1_layout_entries() -> [etalon::BindGroupLayoutEntry; 3] {
    let tex = |binding| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable: true },
            view_dimension: etalon::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    [
        tex(SVT_GROUP1_INDIRECTION_BINDING),
        tex(SVT_GROUP1_ATLAS_BINDING),
        etalon::BindGroupLayoutEntry {
            binding: SVT_GROUP1_SAMPLER_BINDING,
            visibility: etalon::ShaderStages::FRAGMENT,
            ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
            count: None,
        },
    ]
}

/// Creates a material sampler honoring min/mag filter, wrapping modes, and anisotropy.
pub(super) fn create_sampler(device: &etalon::Device, state: TextureSampler) -> etalon::Sampler {
    let address = |mode| match mode {
        TextureAddressMode::ClampToEdge => etalon::AddressMode::ClampToEdge,
        TextureAddressMode::MirroredRepeat => etalon::AddressMode::MirrorRepeat,
        TextureAddressMode::Repeat => etalon::AddressMode::Repeat,
    };
    let (min_filter, mipmap_filter) = match state.min_filter {
        TextureMinFilter::Nearest => (etalon::FilterMode::Nearest, etalon::MipmapFilterMode::Nearest),
        TextureMinFilter::Linear => (etalon::FilterMode::Linear, etalon::MipmapFilterMode::Nearest),
        TextureMinFilter::NearestMipmapNearest => (etalon::FilterMode::Nearest, etalon::MipmapFilterMode::Nearest),
        TextureMinFilter::LinearMipmapNearest => (etalon::FilterMode::Linear, etalon::MipmapFilterMode::Nearest),
        TextureMinFilter::NearestMipmapLinear => (etalon::FilterMode::Nearest, etalon::MipmapFilterMode::Linear),
        TextureMinFilter::LinearMipmapLinear => (etalon::FilterMode::Linear, etalon::MipmapFilterMode::Linear),
    };
    let mag_filter = match state.mag_filter {
        TextureFilterMode::Nearest => etalon::FilterMode::Nearest,
        TextureFilterMode::Linear => etalon::FilterMode::Linear,
    };
    let anisotropy_clamp = if mag_filter == etalon::FilterMode::Linear
        && min_filter == etalon::FilterMode::Linear
        && mipmap_filter == etalon::MipmapFilterMode::Linear
    {
        16
    } else {
        1
    };
    device.create_sampler(&etalon::SamplerDescriptor {
        label: Some("portal-material-sampler"),
        address_mode_u: address(state.wrap_s),
        address_mode_v: address(state.wrap_t),
        address_mode_w: etalon::AddressMode::ClampToEdge,
        mag_filter,
        min_filter,
        mipmap_filter,
        anisotropy_clamp,
        ..Default::default()
    })
}

pub(super) struct MaterialTextureDefaults {
    _textures: [etalon::Texture; 6],
    views: [etalon::TextureView; 6],
    samplers: [etalon::Sampler; SAMPLER_VARIANTS],
    _svt_default_indirection_tex: etalon::Texture,
    svt_default_indirection_view: etalon::TextureView,
    _svt_default_atlas_tex: etalon::Texture,
    svt_default_atlas_view: etalon::TextureView,
    svt_default_atlas_sampler: etalon::Sampler,
    _resident_reservation: crate::gpu_context::VramReservation<'static>,
}

impl MaterialTextureDefaults {
    pub fn view(&self, slot: usize) -> &etalon::TextureView {
        &self.views[slot]
    }
    pub fn sampler(&self, state: TextureSampler) -> &etalon::Sampler {
        &self.samplers[state.cache_index()]
    }
    pub fn filtering_sampler(&self, state: TextureSampler) -> &etalon::Sampler {
        self.sampler(if state.needs_filtering() { state } else { state.filtering_variant() })
    }
    /// Uniform 1x1 fallback `@group(1)` SVT bindings when no SVT virtual texture is active.
    #[allow(dead_code)]
    pub(crate) fn svt_default_group1_bindings(&self) -> SvtGroup1Bindings<'_> {
        SvtGroup1Bindings {
            indirection_view: &self.svt_default_indirection_view,
            physical_atlas_view: &self.svt_default_atlas_view,
            atlas_sampler: &self.svt_default_atlas_sampler,
        }
    }
}

pub(super) fn create_layout(device: &etalon::Device) -> etalon::BindGroupLayout {
    let entries = layout_entries(0);
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-material-texture-layout"),
        entries: &entries,
    })
}

pub(super) fn layout_entries(binding_offset: u32) -> Vec<etalon::BindGroupLayoutEntry> {
    etalon_render::materials::layout_entries(binding_offset).to_vec()
}

fn upload_1x1_rgba8(
    device: &etalon::Device,
    queue: &etalon::Queue,
    label: &str,
    format: etalon::TextureFormat,
    pixel: &[u8; 4],
) -> (etalon::Texture, etalon::TextureView) {
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some(label),
        size: etalon::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        etalon::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: etalon::Origin3d::ZERO, aspect: etalon::TextureAspect::All },
        pixel,
        etalon::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) },
        etalon::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
    );
    let view = tex.create_view(&etalon::TextureViewDescriptor::default());
    (tex, view)
}

pub(super) fn create_defaults(
    device: &etalon::Device,
    queue: &etalon::Queue,
) -> Result<MaterialTextureDefaults, String> {
    const DEFAULTS: [[u8; 4]; 6] = [
        [255, 255, 255, 255], [128, 128, 255, 255], [0, 255, 255, 255],
        [255, 255, 255, 255], [0, 0, 0, 255], [255, 255, 255, 255],
    ];
    let resident = crate::gpu_context::global_vram_ledger()
        .try_reserve_graphics(crate::gpu_context::VramResourceClass::TextureResidency, 32)
        .map_err(|error| format!("material fallback texture reservation failed: {error}"))?;
    let staging = crate::gpu_context::global_vram_ledger()
        .try_reserve_graphics(crate::gpu_context::VramResourceClass::UploadStaging, 32)
        .map_err(|error| format!("material fallback upload reservation failed: {error}"))?;
    let mut textures = Vec::with_capacity(6);
    let mut views = Vec::with_capacity(6);
    for (index, pixel) in DEFAULTS.iter().enumerate() {
        let fmt = if matches!(index, 0 | 4 | 5) { etalon::TextureFormat::Rgba8UnormSrgb } else { etalon::TextureFormat::Rgba8Unorm };
        let (t, v) = upload_1x1_rgba8(device, queue, "portal-material-semantic-fallback", fmt, pixel);
        textures.push(t);
        views.push(v);
    }
    let (svt_ind_tex, svt_ind_view) = upload_1x1_rgba8(
        device, queue, "portal-svt-default-indirection-1x1", etalon::TextureFormat::Rgba8Unorm, &[0, 0, 0, 0],
    );
    let (svt_atlas_tex, svt_atlas_view) = upload_1x1_rgba8(
        device, queue, "portal-svt-default-atlas-1x1", etalon::TextureFormat::Rgba8UnormSrgb, &[255, 255, 255, 255],
    );
    let svt_default_atlas_sampler = device.create_sampler(&etalon::SamplerDescriptor {
        label: Some("portal-svt-default-atlas-sampler"),
        address_mode_u: etalon::AddressMode::ClampToEdge,
        address_mode_v: etalon::AddressMode::ClampToEdge,
        address_mode_w: etalon::AddressMode::ClampToEdge,
        mag_filter: etalon::FilterMode::Linear,
        min_filter: etalon::FilterMode::Linear,
        mipmap_filter: etalon::MipmapFilterMode::Nearest,
        ..Default::default()
    });
    queue.submit(std::iter::empty());
    queue.on_submitted_work_done(move || drop(staging));
    let views: [etalon::TextureView; 6] = views.try_into().map_err(|_| "material fallback texture view count mismatch".to_string())?;
    let textures: [etalon::Texture; 6] = textures.try_into().map_err(|_| "material fallback texture count mismatch".to_string())?;
    const ADDRESSES: [TextureAddressMode; 3] = [TextureAddressMode::ClampToEdge, TextureAddressMode::MirroredRepeat, TextureAddressMode::Repeat];
    const MAG_FILTERS: [TextureFilterMode; 2] = [TextureFilterMode::Nearest, TextureFilterMode::Linear];
    const MIN_FILTERS: [TextureMinFilter; 6] = [
        TextureMinFilter::Nearest, TextureMinFilter::Linear, TextureMinFilter::NearestMipmapNearest,
        TextureMinFilter::LinearMipmapNearest, TextureMinFilter::NearestMipmapLinear, TextureMinFilter::LinearMipmapLinear,
    ];
    let samplers = std::array::from_fn(|index| {
        create_sampler(device, TextureSampler {
            wrap_s: ADDRESSES[(index / 36) % 3],
            wrap_t: ADDRESSES[(index / 12) % 3],
            mag_filter: MAG_FILTERS[(index / 6) % 2],
            min_filter: MIN_FILTERS[index % 6],
        })
    });
    Ok(MaterialTextureDefaults {
        _textures: textures, views, samplers,
        _svt_default_indirection_tex: svt_ind_tex, svt_default_indirection_view: svt_ind_view,
        _svt_default_atlas_tex: svt_atlas_tex, svt_default_atlas_view: svt_atlas_view,
        svt_default_atlas_sampler,
        _resident_reservation: resident,
    })
}

/// Exact piecewise IEC 61966-2-1 sRGB decode matching `gl_srgb_to_linear` in `mesh_webgl2_fast.wgsl`.
#[inline]
pub(crate) fn srgb_u8_to_linear_f32(byte: u8) -> f32 {
    let c = (byte as f32 / 255.0).clamp(0.0, 1.0);
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// Exact piecewise IEC 61966-2-1 linear-to-sRGB encode for CPU texture packing and tests.
#[inline]
pub(crate) fn linear_f32_to_srgb_u8(linear: f32) -> u8 {
    let c = linear.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Borrowed RGBA8 source image for one material texture slot.
#[derive(Clone, Copy)]
pub(crate) struct WebGl2MaterialLayerInput<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba8: &'a [u8],
}

impl<'a> WebGl2MaterialLayerInput<'a> {
    fn validate(self, slot: &str) -> Result<(), String> {
        if self.width == 0 || self.height == 0 {
            return Err(format!("WebGL2 material layer '{slot}' has zero dimension"));
        }
        let expected = (self.width as usize)
            .checked_mul(self.height as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| format!("WebGL2 material layer '{slot}' size overflow"))?;
        if self.rgba8.len() != expected {
            return Err(format!("WebGL2 material layer '{slot}' byte length {} != expected {expected}", self.rgba8.len()));
        }
        Ok(())
    }
}

/// Packed 4-layer `RGBA8Unorm` texture array matching `mesh_webgl2_fast.wgsl`:
/// `[0] BaseColor` (sRGB bytes decoded in shader), `[1] Normal`, `[2] ORM`, `[3] Emissive`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WebGl2PackedMaterialArray {
    pub width: u32,
    pub height: u32,
    pub emissive_scale: f32,
    pub data: Vec<u8>,
}

impl WebGl2PackedMaterialArray {
    pub(crate) fn layer_slice(&self, layer: usize) -> &[u8] {
        let stride = (self.width as usize) * (self.height as usize) * 4;
        let start = layer * stride;
        &self.data[start..start + stride]
    }

    pub(crate) fn mip_level_count(&self) -> u32 {
        webgl2_mips::mip_level_count(self.width, self.height)
    }

    pub(crate) fn build_mip_chain(&self) -> Vec<webgl2_mips::WebGl2PackedMaterialMip> {
        webgl2_mips::build_packed_mip_chain(self.width, self.height, &self.data)
    }

    pub(crate) fn total_mip_chain_bytes(&self) -> u64 {
        let mut w = self.width;
        let mut h = self.height;
        let mut total = 0u64;
        let count = self.mip_level_count();
        for _ in 0..count {
            total = total.saturating_add(
                u64::from(w)
                    .saturating_mul(u64::from(h))
                    .saturating_mul(4 * u64::from(WEBGL2_MATERIAL_ARRAY_LAYERS)),
            );
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        total
    }
}

#[path = "material_textures_webgl2_mips.rs"]
mod webgl2_mips;
#[allow(unused_imports)]
pub(crate) use webgl2_mips::{pack_emissive_hdr_linear_to_rgba8, WebGl2PackedMaterialMip};

#[allow(clippy::too_many_arguments)]
pub(crate) fn pack_webgl2_material_layers_rgba8(
    width: u32,
    height: u32,
    base_color: Option<WebGl2MaterialLayerInput<'_>>,
    normal: Option<WebGl2MaterialLayerInput<'_>>,
    metallic_roughness: Option<WebGl2MaterialLayerInput<'_>>,
    occlusion: Option<WebGl2MaterialLayerInput<'_>>,
    emissive: Option<WebGl2MaterialLayerInput<'_>>,
    emissive_scale: f32,
) -> Result<WebGl2PackedMaterialArray, String> {
    if width == 0 || height == 0 {
        return Err("WebGL2 packed material array requires non-zero width and height".into());
    }
    if !emissive_scale.is_finite() || emissive_scale < 0.0 {
        return Err(format!("WebGL2 packed material array invalid emissive_scale {emissive_scale}"));
    }
    if let Some(m) = base_color { m.validate("base_color")?; }
    if let Some(m) = normal { m.validate("normal")?; }
    if let Some(m) = metallic_roughness { m.validate("metallic_roughness")?; }
    if let Some(m) = occlusion { m.validate("occlusion")?; }
    if let Some(m) = emissive { m.validate("emissive")?; }

    let layer_bytes = (width as usize)
        .checked_mul(height as usize)
        .and_then(|p| p.checked_mul(4))
        .ok_or_else(|| "WebGL2 packed material layer byte size overflow".to_string())?;
    let total_bytes = layer_bytes
        .checked_mul(WEBGL2_MATERIAL_ARRAY_LAYERS as usize)
        .ok_or_else(|| "WebGL2 packed material array total byte size overflow".to_string())?;

    let base_resampled = base_color.map(|m| webgl2_mips::resample_layer_rgba8(m, width, height, webgl2_mips::LayerFilterMode::SrgbColor));
    let norm_resampled = normal.map(|m| webgl2_mips::resample_layer_rgba8(m, width, height, webgl2_mips::LayerFilterMode::NormalMap));
    let mr_resampled = metallic_roughness.map(|m| webgl2_mips::resample_layer_rgba8(m, width, height, webgl2_mips::LayerFilterMode::LinearData));
    let occ_resampled = occlusion.map(|m| webgl2_mips::resample_layer_rgba8(m, width, height, webgl2_mips::LayerFilterMode::LinearData));
    let em_resampled = emissive.map(|m| webgl2_mips::resample_layer_rgba8(m, width, height, webgl2_mips::LayerFilterMode::SrgbColor));

    let mut data = vec![0u8; total_bytes];
    for p in (0..layer_bytes).step_by(4) {
        let base_px = base_resampled.as_deref().map_or([255, 255, 255, 255], |b| [b[p], b[p + 1], b[p + 2], b[p + 3]]);
        let norm_px = norm_resampled.as_deref().map_or([128, 128, 255, 255], |b| [b[p], b[p + 1], b[p + 2], b[p + 3]]);
        let mr_px = mr_resampled.as_deref().map_or([0, 255, 0, 255], |b| [b[p], b[p + 1], b[p + 2], b[p + 3]]);
        let ao = occ_resampled.as_deref().map_or(255, |b| b[p]);
        let orm_px = [ao, mr_px[1], mr_px[2], 255];
        let em_px = em_resampled.as_deref().map_or([0, 0, 0, 255], |b| [b[p], b[p + 1], b[p + 2], b[p + 3]]);
        data[p..p + 4].copy_from_slice(&base_px);
        data[layer_bytes + p..layer_bytes + p + 4].copy_from_slice(&norm_px);
        data[layer_bytes * 2 + p..layer_bytes * 2 + p + 4].copy_from_slice(&orm_px);
        data[layer_bytes * 3 + p..layer_bytes * 3 + p + 4].copy_from_slice(&em_px);
    }
    Ok(WebGl2PackedMaterialArray { width, height, emissive_scale, data })
}

/// Bind-group layout entries matching `mesh_webgl2_fast.wgsl` `@group(2)` (collapses 4 maps to 1 TU).
#[allow(dead_code)]
pub(crate) fn create_webgl2_array_layout(
    device: &etalon::Device,
    environment_bytes: u64,
) -> etalon::BindGroupLayout {
    let tex = |binding, dim| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    };
    let samp = |binding| etalon::BindGroupLayoutEntry {
        binding,
        visibility: etalon::ShaderStages::FRAGMENT,
        ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
        count: None,
    };
    let entries = [
        etalon::BindGroupLayoutEntry {
            binding: 0,
            visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: std::num::NonZeroU64::new(super::materials::MATERIAL_UNIFORM_STRIDE),
            },
            count: None,
        },
        tex(1, etalon::TextureViewDimension::D2Array),
        tex(2, etalon::TextureViewDimension::D2),
        samp(3),
        samp(4),
        etalon::BindGroupLayoutEntry {
            binding: 5,
            visibility: etalon::ShaderStages::FRAGMENT,
            ty: etalon::BindingType::Buffer {
                ty: etalon::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(environment_bytes),
            },
            count: None,
        },
    ];
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-webgl2-packed-material-array-layout"),
        entries: &entries,
    })
}

/// Uploads a packed 4-layer `RGBA8Unorm` `texture_2d_array` with a full mip chain for WebGL2 `mesh_webgl2_fast.wgsl`.
#[allow(dead_code)]
pub(crate) fn create_webgl2_packed_material_texture(
    device: &etalon::Device,
    queue: &etalon::Queue,
    packed: &WebGl2PackedMaterialArray,
) -> Result<(etalon::Texture, etalon::TextureView), String> {
    let expected = (packed.width as usize)
        .checked_mul(packed.height as usize)
        .and_then(|p| p.checked_mul(4 * WEBGL2_MATERIAL_ARRAY_LAYERS as usize))
        .ok_or_else(|| "packed texture dimension overflow".to_string())?;
    if packed.data.len() != expected {
        return Err("packed texture buffer size mismatch".into());
    }
    let mip_chain = packed.build_mip_chain();
    let tex = device.create_texture(&etalon::TextureDescriptor {
        label: Some("portal-webgl2-material-array-rgba8unorm"),
        size: etalon::Extent3d {
            width: packed.width,
            height: packed.height,
            depth_or_array_layers: WEBGL2_MATERIAL_ARRAY_LAYERS,
        },
        mip_level_count: mip_chain.len() as u32,
        sample_count: 1,
        dimension: etalon::TextureDimension::D2,
        format: etalon::TextureFormat::Rgba8Unorm,
        usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level_idx, mip) in mip_chain.iter().enumerate() {
        queue.write_texture(
            etalon::TexelCopyTextureInfo { texture: &tex, mip_level: level_idx as u32, origin: etalon::Origin3d::ZERO, aspect: etalon::TextureAspect::All },
            &mip.data,
            etalon::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(mip.width * 4), rows_per_image: Some(mip.height) },
            etalon::Extent3d { width: mip.width, height: mip.height, depth_or_array_layers: WEBGL2_MATERIAL_ARRAY_LAYERS },
        );
    }
    let view = tex.create_view(&etalon::TextureViewDescriptor {
        dimension: Some(etalon::TextureViewDimension::D2Array),
        ..Default::default()
    });
    Ok((tex, view))
}
