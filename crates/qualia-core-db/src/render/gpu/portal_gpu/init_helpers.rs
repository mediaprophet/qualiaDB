// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Async yield hooks, HDR/bloom pipeline assembly, and shadow pipeline helpers for `PortalGpu::from_device`.

use super::super::init_pipelines::{
    create_hdr_base_pipelines, create_hdr_mesh_pipeline, SHADOW_SPECS,
};
use super::super::init_resources::InitCoreResources;
use super::super::super::{create_bloom_chain, shadows};

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
pub(super) async fn wasm_yield_init() {
    use wasm_bindgen::{closure::Closure, JsCast, JsValue};
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let resolve_cb = resolve.clone();
        let cb = Closure::once(move || {
            let _ = resolve_cb.call0(&JsValue::NULL);
        });
        if let Some(win) = web_sys::window() {
            let _ = win.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                0,
            );
            cb.forget();
        } else {
            let _ = resolve.call0(&JsValue::NULL);
        }
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

#[cfg(not(all(target_arch = "wasm32", feature = "portal")))]
pub(super) async fn wasm_yield_init() {}

#[cfg(all(target_arch = "wasm32", feature = "portal"))]
pub(super) fn init_aborted() -> bool {
    super::super::super::portal_gpu_init_aborted()
}

#[cfg(not(all(target_arch = "wasm32", feature = "portal")))]
pub(super) fn init_aborted() -> bool {
    false
}

pub(super) async fn create_shadow_pipelines(
    device: &etalon::Device,
    shadow_pipeline_layout: &etalon::PipelineLayout,
    local_shadow_pipeline_layout: &etalon::PipelineLayout,
    shadow_shader: &etalon::ShaderModule,
    shadow_vertex_buffers: &[Option<etalon::VertexBufferLayout<'static>>],
    is_wasm_emulated_gl: bool,
) -> Result<([etalon::RenderPipeline; 4], etalon::RenderPipeline), String> {
    let mut shadow_vec = Vec::with_capacity(4);
    for (label, entry_point) in SHADOW_SPECS {
        shadow_vec.push(shadows::create_depth_shadow_pipeline(
            device,
            label,
            shadow_pipeline_layout,
            shadow_shader,
            entry_point,
            shadow_vertex_buffers,
        ));
        if is_wasm_emulated_gl {
            wasm_yield_init().await;
            if init_aborted() {
                return Err("aborted".into());
            }
        }
    }
    let shadow_pipelines: [etalon::RenderPipeline; 4] = shadow_vec
        .try_into()
        .expect("four CSM shadow pipelines");
    let local_shadow_pipeline = shadows::create_depth_shadow_pipeline(
        device,
        "portal-local-shadow-atlas-depth",
        local_shadow_pipeline_layout,
        shadow_shader,
        "shadow_vertex_near",
        shadow_vertex_buffers,
    );
    Ok((shadow_pipelines, local_shadow_pipeline))
}

pub(super) type HdrPipelineSet = (
    Option<etalon::RenderPipeline>,
    Option<etalon::RenderPipeline>,
    Option<etalon::RenderPipeline>,
    Option<super::super::super::material_pipelines::MaterialPipelines>,
    Option<super::super::super::material_pipelines::MaterialPipelines>,
    Option<super::super::super::BloomChain>,
);

#[allow(clippy::too_many_arguments)]
pub(super) async fn build_hdr_pipeline_set(
    device: &etalon::Device,
    core: &InitCoreResources,
    mesh_pipeline_layout: &etalon::PipelineLayout,
    mesh_vb_vec: &[etalon::VertexBufferLayout<'static>],
    transparent_depth_state: &etalon::DepthStencilState,
    width: u32,
    height: u32,
    format: etalon::TextureFormat,
    hdr_pipeline_wanted: bool,
    bloom_wanted: bool,
) -> Result<HdrPipelineSet, String> {
    if !hdr_pipeline_wanted {
        return Ok((None, None, None, None, None, None));
    }
    let (ambient_hdr, projector_hdr, sky_hdr) = create_hdr_base_pipelines(
        device,
        &core.projector_camera_layout,
        &core.ambient_pipeline_layout,
        &core.ambient_shader,
        &core.projector_pipeline_layout,
        &core.projector_shader,
        &core.depth_state,
    );
    wasm_yield_init().await;
    if init_aborted() {
        return Err("aborted".into());
    }
    let mesh_hdr = create_hdr_mesh_pipeline(
        device,
        "portal-mesh-hdr",
        mesh_pipeline_layout,
        &core.mesh_shader,
        mesh_vb_vec,
        &core.depth_state,
        false,
    );
    wasm_yield_init().await;
    if init_aborted() {
        return Err("aborted".into());
    }
    let mesh_hdr_blend = create_hdr_mesh_pipeline(
        device,
        "portal-mesh-hdr-transparent",
        mesh_pipeline_layout,
        &core.mesh_shader,
        mesh_vb_vec,
        transparent_depth_state,
        true,
    );
    let bloom = bloom_wanted
        .then(|| {
            create_bloom_chain(
                device,
                width,
                height,
                format,
                crate::render::output::DEFAULT_HDR_EXPOSURE_EV,
            )
        })
        .flatten();
    Ok((
        Some(ambient_hdr),
        Some(projector_hdr),
        Some(sky_hdr),
        Some(mesh_hdr),
        Some(mesh_hdr_blend),
        bloom,
    ))
}
