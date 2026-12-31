// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Non-blocking 2-slot `16x16` RGBA8 GPU downsample & `MAP_READ` staging ring for
//! `OUT-05` Harding `< 3.0 Hz` photosensitive-flash readback (`1,024 B` tightly packed).
//! Never blocks on `PollType::wait_indefinitely()` or `mpsc::Receiver::recv()`.

use std::sync::{Arc, Mutex};

pub(super) const HARDING_DIM: u32 = 16;
pub(super) const HARDING_UNPADDED_BPR: usize = (HARDING_DIM as usize) * 4;
pub(super) const HARDING_PADDED_BPR: u32 = 256;
pub(super) const HARDING_COMPACT_BYTES: usize = HARDING_UNPADDED_BPR * (HARDING_DIM as usize);
const HARDING_SLOT_BYTES: u64 = (HARDING_PADDED_BPR as u64) * (HARDING_DIM as u64);
const HARDING_RING_SLOTS: usize = 2;

const HARDING_DOWNSAMPLE_WGSL: &str = r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_harding_16(@builtin(vertex_index) vid: u32) -> VsOut {
    let x = f32((vid << 1u) & 2u);
    let y = f32(vid & 2u);
    return VsOut(vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0), vec2<f32>(x, y));
}
@fragment fn fs_harding_16(v: VsOut) -> @location(0) vec4<f32> {
    let uv = clamp(v.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let c = textureSampleLevel(src_tex, src_samp, uv, 0.0);
    return vec4<f32>(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;

#[derive(Clone, Debug, PartialEq, Eq)]
enum SlotState {
    Idle,
    SubmittedWaitingArm,
    MappingPending,
    MappedOk,
    MappedErr,
}

struct ReadbackSlot {
    buf: etalon::Buffer,
    state: Arc<Mutex<SlotState>>,
}

pub(super) struct HardingReadbackGpu {
    layout: etalon::BindGroupLayout,
    pipe: etalon::RenderPipeline,
    tex: etalon::Texture,
    view: etalon::TextureView,
    slots: [ReadbackSlot; HARDING_RING_SLOTS],
    write_cursor: usize,
    pending_arm_slot: Option<usize>,
    latest_ready: Option<Vec<u8>>,
}

impl HardingReadbackGpu {
    pub(super) fn new(device: &etalon::Device) -> Self {
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-harding-16x16-layout"),
            entries: &[
                etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Texture {
                        sample_type: etalon::TextureSampleType::Float { filterable: true },
                        view_dimension: etalon::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                etalon::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-harding-16x16-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-harding-16x16-shader"),
            source: etalon::ShaderSource::Wgsl(HARDING_DOWNSAMPLE_WGSL.into()),
        });
        let pipe = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("portal-harding-16x16-pipe"),
            layout: Some(&pl),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_harding_16"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_harding_16"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: etalon::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-harding-16x16-tex"),
            size: etalon::Extent3d {
                width: HARDING_DIM,
                height: HARDING_DIM,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D2,
            format: etalon::TextureFormat::Rgba8Unorm,
            usage: etalon::TextureUsages::RENDER_ATTACHMENT | etalon::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&etalon::TextureViewDescriptor::default());
        let mk_slot = |idx: usize| ReadbackSlot {
            buf: device.create_buffer(&etalon::BufferDescriptor {
                label: Some(if idx == 0 {
                    "portal-harding-16x16-ring-0"
                } else {
                    "portal-harding-16x16-ring-1"
                }),
                size: HARDING_SLOT_BYTES,
                usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            state: Arc::new(Mutex::new(SlotState::Idle)),
        };
        Self {
            layout,
            pipe,
            tex,
            view,
            slots: [mk_slot(0), mk_slot(1)],
            write_cursor: 0,
            pending_arm_slot: None,
            latest_ready: None,
        }
    }

    pub(super) fn record_downsample_and_copy(
        &mut self,
        device: &etalon::Device,
        encoder: &mut etalon::CommandEncoder,
        src_view: &etalon::TextureView,
        sampler: &etalon::Sampler,
    ) {
        if self.pending_arm_slot.is_some() {
            return;
        }
        let mut chosen = None;
        for off in 0..HARDING_RING_SLOTS {
            let idx = (self.write_cursor + off) % HARDING_RING_SLOTS;
            let idle = self.slots[idx]
                .state
                .lock()
                .map(|g| *g == SlotState::Idle)
                .unwrap_or(false);
            if idle {
                self.write_cursor = (idx + 1) % HARDING_RING_SLOTS;
                chosen = Some(idx);
                break;
            }
        }
        let Some(slot_idx) = chosen else { return };
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-harding-16x16-bg"),
            layout: &self.layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: etalon::BindingResource::TextureView(src_view),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::Sampler(sampler),
                },
            ],
        });
        {
            let mut rpass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-harding-16x16-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color::BLACK),
                        store: etalon::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            rpass.set_pipeline(&self.pipe);
            rpass.set_bind_group(0, &bg, &[]);
            rpass.draw(0..3, 0..1);
        }
        encoder.copy_texture_to_buffer(
            etalon::TexelCopyTextureInfo {
                texture: &self.tex,
                mip_level: 0,
                origin: etalon::Origin3d::ZERO,
                aspect: etalon::TextureAspect::All,
            },
            etalon::TexelCopyBufferInfo {
                buffer: &self.slots[slot_idx].buf,
                layout: etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(HARDING_PADDED_BPR),
                    rows_per_image: Some(HARDING_DIM),
                },
            },
            etalon::Extent3d {
                width: HARDING_DIM,
                height: HARDING_DIM,
                depth_or_array_layers: 1,
            },
        );
        if let Ok(mut g) = self.slots[slot_idx].state.lock() {
            *g = SlotState::SubmittedWaitingArm;
        }
        self.pending_arm_slot = Some(slot_idx);
    }

    /// Arms `map_async(Read)` strictly after `queue.submit(...)` completes encoding.
    pub(super) fn arm_after_submit(&mut self) {
        let Some(slot_idx) = self.pending_arm_slot.take() else { return };
        let slot = &self.slots[slot_idx];
        if let Ok(mut g) = slot.state.lock() {
            *g = SlotState::MappingPending;
        }
        let state_cb = Arc::clone(&slot.state);
        slot.buf.slice(..).map_async(etalon::MapMode::Read, move |res| {
            if let Ok(mut g) = state_cb.lock() {
                *g = if res.is_ok() { SlotState::MappedOk } else { SlotState::MappedErr };
            }
        });
    }

    /// Non-blocking poll draining any completed `16x16` RGBA8 (`1,024 B`) GPU readback frame.
    pub(super) fn poll_latest_rgba8(&mut self, device: &etalon::Device) -> Option<Vec<u8>> {
        let _ = device.poll(etalon::PollType::Poll);
        for slot in &mut self.slots {
            let cur = slot.state.lock().map(|g| g.clone()).unwrap_or(SlotState::Idle);
            match cur {
                SlotState::MappedOk => {
                    if let Ok(view) = slot.buf.slice(..).get_mapped_range() {
                        let mut compact = Vec::with_capacity(HARDING_COMPACT_BYTES);
                        let stride = HARDING_PADDED_BPR as usize;
                        for row in 0..(HARDING_DIM as usize) {
                            let start = row * stride;
                            let end = start + HARDING_UNPADDED_BPR;
                            if end <= view.len() {
                                compact.extend_from_slice(&view[start..end]);
                            }
                        }
                        if compact.len() == HARDING_COMPACT_BYTES {
                            self.latest_ready = Some(compact);
                        }
                    }
                    slot.buf.unmap();
                    if let Ok(mut g) = slot.state.lock() { *g = SlotState::Idle; }
                }
                SlotState::MappedErr => {
                    if let Ok(mut g) = slot.state.lock() { *g = SlotState::Idle; }
                }
                _ => {}
            }
        }
        self.latest_ready.take()
    }
}
