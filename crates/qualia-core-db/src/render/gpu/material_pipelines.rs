//! Two bounded forward variants with lazy secondary compilation for fast startup.
use std::sync::OnceLock;

pub(super) struct MaterialPipelines {
    primary: etalon::RenderPipeline,
    primary_is_missing: bool,
    secondary: OnceLock<etalon::RenderPipeline>,
    deferred: Option<Box<dyn Fn() -> etalon::RenderPipeline + Send + Sync>>,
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
    pub fn new(device: &etalon::Device, descriptor: &etalon::RenderPipelineDescriptor<'_>) -> Self {
        let complete = device.create_render_pipeline(descriptor);
        let mut guarded = descriptor.clone();
        guarded
            .fragment
            .as_mut()
            .expect("forward material fragment stage")
            .compilation_options
            .constants = &[("SKIP_ABSENT_MATERIAL_MAPS", 1.0)];
        let missing = device.create_render_pipeline(&guarded);
        let secondary = OnceLock::new();
        let _ = secondary.set(missing);
        Self {
            primary: complete,
            primary_is_missing: false,
            secondary,
            deferred: None,
        }
    }

    /// Compiles only one variant eagerly at boot (`primary_missing = true` suits typical scenes
    /// with at least one absent optional map on WebGL2) and builds the alternate variant lazily
    /// on first draw demand.
    pub fn new_lazy(
        device: etalon::Device,
        shader: etalon::ShaderModule,
        layout: etalon::PipelineLayout,
        label: String,
        target_format: etalon::TextureFormat,
        depth_stencil: Option<etalon::DepthStencilState>,
        cull_mode: Option<etalon::Face>,
        vertex_buffers: Vec<etalon::VertexBufferLayout<'static>>,
        target_blend: Option<etalon::BlendState>,
        primary_missing: bool,
    ) -> Self {
        let make = move |missing: bool| -> etalon::RenderPipeline {
            let constants: &[(&str, f64)] = if missing {
                &[("SKIP_ABSENT_MATERIAL_MAPS", 1.0)]
            } else {
                &[]
            };
            device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
                label: Some(&label),
                layout: Some(&layout),
                vertex: etalon::VertexState {
                    module: &shader,
                    entry_point: Some("vertex_main"),
                    compilation_options: Default::default(),
                    buffers: &vertex_buffers
                        .iter()
                        .cloned()
                        .map(Some)
                        .collect::<Vec<_>>(),
                },
                fragment: Some(etalon::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment_main"),
                    compilation_options: etalon::PipelineCompilationOptions {
                        constants,
                        ..Default::default()
                    },
                    targets: &[Some(etalon::ColorTargetState {
                        format: target_format,
                        blend: target_blend,
                        write_mask: etalon::ColorWrites::ALL,
                    })],
                }),
                primitive: etalon::PrimitiveState {
                    topology: etalon::PrimitiveTopology::TriangleList,
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: depth_stencil.clone(),
                multisample: etalon::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let make = std::sync::Arc::new(make);
        let primary = make(primary_missing);
        let make_sec = make.clone();
        Self {
            primary,
            primary_is_missing: primary_missing,
            secondary: OnceLock::new(),
            deferred: Some(Box::new(move || make_sec(!primary_missing))),
        }
    }

    pub fn select(&self, missing_maps: bool) -> &etalon::RenderPipeline {
        if missing_maps == self.primary_is_missing {
            &self.primary
        } else {
            self.secondary.get_or_init(|| {
                if let Some(ref f) = self.deferred {
                    f()
                } else {
                    unreachable!("non-lazy MaterialPipelines always initializes secondary")
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::has_missing_maps;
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
}
