//! 2D screen-space drawing primitives, epistemic anchor picking, and ambient controls.

#[cfg(not(feature = "qualia"))]
use super::pipelines::AmbientConfig;
use super::pipelines::ScreenVertex;
#[cfg(not(feature = "qualia"))]
use super::vegetation_effects;
use super::{Camera, ScreenPoint, Vec3, WgpuRenderer};

impl<'a> WgpuRenderer<'a> {
    /// Parse CSS color string to RGBA.
    pub(super) fn parse_color(color: &str, alpha: f64) -> [f32; 4] {
        let (r, g, b, a) = if color.starts_with('#') {
            let hex = color.trim_start_matches('#');
            let len = hex.len();
            if len == 6 {
                let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
                let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
                let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
                (r, g, b, (alpha * 255.0) as u8)
            } else if len == 3 {
                let r = u8::from_str_radix(&hex[0..1], 16).unwrap_or(0) * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).unwrap_or(0) * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).unwrap_or(0) * 17;
                (r, g, b, (alpha * 255.0) as u8)
            } else {
                (0, 0, 0, (alpha * 255.0) as u8)
            }
        } else if color.starts_with("rgb(") {
            let parts: Vec<&str> = color
                .trim_start_matches("rgb(")
                .trim_start_matches("rgba(")
                .trim_end_matches(')')
                .split(',')
                .collect();
            let r = parts
                .first()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .unwrap_or(0);
            let g = parts
                .get(1)
                .and_then(|s| s.trim().parse::<u8>().ok())
                .unwrap_or(0);
            let b = parts
                .get(2)
                .and_then(|s| s.trim().parse::<u8>().ok())
                .unwrap_or(0);
            let a = if parts.len() > 3 {
                parts
                    .get(3)
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .unwrap_or(alpha)
            } else {
                alpha
            };
            (r, g, b, (a * 255.0) as u8)
        } else {
            (0, 0, 0, (alpha * 255.0) as u8)
        };

        [
            r as f32 / 255.0,
            g as f32 / 255.0,
            b as f32 / 255.0,
            a as f32 / 255.0,
        ]
    }

    /// Get current viewport size.
    pub fn viewport(&self) -> (f64, f64) {
        self.viewport_size
    }

    /// Set the active camera.
    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = camera;
    }

    /// Configure ambient visualization options.
    #[cfg(not(feature = "qualia"))]
    pub fn set_ambient_config(&mut self, config: AmbientConfig) {
        self.ambient_config = config;
    }

    /// Get current ambient configuration.
    #[cfg(not(feature = "qualia"))]
    pub fn get_ambient_config(&self) -> AmbientConfig {
        self.ambient_config
    }

    /// Queue a bounded ambient effect. Events are admitted without allocation;
    /// the pool replaces the lowest-priority/oldest slot when it is saturated.
    /// The GPU buffer is refreshed only on this event path, never every frame.
    #[cfg(not(feature = "qualia"))]
    pub fn emit_ambient_effect(
        &mut self,
        event: vegetation_effects::EffectEvent,
        time_seconds: f32,
    ) -> vegetation_effects::SpawnOutcome {
        let outcome = self.ambient_effects.emit(event);
        if matches!(outcome, vegetation_effects::SpawnOutcome::Queued) {
            let frame = vegetation_effects::WorldFrame::from_time(
                time_seconds,
                vegetation_effects::DEFAULT_WORLD_SEED,
            );
            let telemetry = vegetation_effects::SystemTelemetry::default();
            self.ambient_effects.update(
                frame,
                vegetation_effects::WindField::from_telemetry(&telemetry),
            );
            if let Some(buffer) = &self.particle_buffer {
                self.queue.write_buffer(
                    buffer,
                    0,
                    bytemuck::cast_slice(self.ambient_effects.particles()),
                );
            }
        }
        outcome
    }

    /// Compute `(vertex_offset, next_cursor)` inside a ring buffer of `capacity` vertices.
    /// Wraps to `0` when the incoming batch does not fit in the tail of the ring.
    pub(super) fn ring_alloc_offset(cursor: usize, count: usize, capacity: usize) -> (usize, usize) {
        if capacity == 0 || count == 0 {
            return (0, cursor.min(capacity));
        }
        if count >= capacity {
            return (0, 0);
        }
        if cursor.saturating_add(count) <= capacity {
            (cursor, cursor + count)
        } else {
            (0, count)
        }
    }

    /// Begin accumulating 2D primitives into a single batched `RenderPass` until [`Self::end_frame`].
    pub fn begin_batch(&self) {
        if let Ok(mut batch) = self.batch.lock() {
            batch.in_frame = true;
            batch.clear_color = None;
            batch.vertices.clear();
        }
    }

    /// Number of queued `ScreenVertex` items awaiting flush.
    pub fn pending_vertex_count(&self) -> usize {
        self.batch.lock().map(|b| b.vertices.len()).unwrap_or(0)
    }

    /// Flush all queued primitives and any pending clear in one `RenderPass`, submitting and presenting once.
    pub fn flush_batch(&self) -> Result<(), String> {
        let mut batch = self
            .batch
            .lock()
            .map_err(|_| "webizen-render batch lock poisoned".to_string())?;
        self.flush_batch_locked(&mut batch)
    }

    /// End an explicit frame batch started with [`Self::begin_batch`], acquiring, submitting, and presenting once.
    pub fn end_frame(&self) -> Result<(), String> {
        let mut batch = self
            .batch
            .lock()
            .map_err(|_| "webizen-render batch lock poisoned".to_string())?;
        batch.in_frame = false;
        self.flush_batch_locked(&mut batch)
    }

    fn flush_batch_locked(
        &self,
        batch: &mut super::renderer::DrawBatchState,
    ) -> Result<(), String> {
        let clear_color = batch.clear_color.take();
        if clear_color.is_none() && batch.vertices.is_empty() {
            return Ok(());
        }
        let queued = std::mem::take(&mut batch.vertices);
        let frame = self.begin_frame()?;
        let max_tri_verts = (self.max_vertices / 3).max(1) * 3;
        let stride = std::mem::size_of::<ScreenVertex>() as u64;

        if queued.is_empty() {
            if let Some(rgba) = clear_color {
                let mut encoder =
                    self.device
                        .create_command_encoder(&etalon::CommandEncoderDescriptor {
                            label: Some("webizen-clear-encoder"),
                        });
                {
                    let _render_pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                        label: Some("webizen-clear-pass"),
                        color_attachments: &[Some(etalon::RenderPassColorAttachment {
                            view: frame.view(),
                            depth_slice: None,
                            resolve_target: None,
                            ops: etalon::Operations {
                                load: etalon::LoadOp::Clear(etalon::Color {
                                    r: rgba[0] as f64,
                                    g: rgba[1] as f64,
                                    b: rgba[2] as f64,
                                    a: rgba[3] as f64,
                                }),
                                store: etalon::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                }
                self.queue.submit(Some(encoder.finish()));
            }
            frame.present(&self.queue);
            return Ok(());
        }

        let mut pending_clear = clear_color;
        for chunk in queued.chunks(max_tri_verts) {
            let (offset_verts, next_cursor) =
                Self::ring_alloc_offset(batch.ring_cursor, chunk.len(), self.max_vertices);
            batch.ring_cursor = next_cursor;
            let byte_offset = offset_verts as u64 * stride;
            let byte_len = chunk.len() as u64 * stride;
            self.queue.write_buffer(
                &self.vertex_buffer,
                byte_offset,
                bytemuck::cast_slice(chunk),
            );

            let load_op = match pending_clear.take() {
                Some(rgba) => etalon::LoadOp::Clear(etalon::Color {
                    r: rgba[0] as f64,
                    g: rgba[1] as f64,
                    b: rgba[2] as f64,
                    a: rgba[3] as f64,
                }),
                None => etalon::LoadOp::Load,
            };

            let mut encoder =
                self.device
                    .create_command_encoder(&etalon::CommandEncoderDescriptor {
                        label: Some("webizen-render-batch-encoder"),
                    });
            {
                let mut render_pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                    label: Some("webizen-render-batch-pass"),
                    color_attachments: &[Some(etalon::RenderPassColorAttachment {
                        view: frame.view(),
                        depth_slice: None,
                        resolve_target: None,
                        ops: etalon::Operations {
                            load: load_op,
                            store: etalon::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                render_pass.set_pipeline(&self.render_pipeline);
                render_pass.set_vertex_buffer(
                    0,
                    self.vertex_buffer
                        .slice(byte_offset..byte_offset + byte_len),
                );
                render_pass.draw(0..chunk.len() as u32, 0..1);
            }
            self.queue.submit(Some(encoder.finish()));
        }

        frame.present(&self.queue);
        Ok(())
    }

    /// Clear the frame to a solid background color.
    /// When called between [`Self::begin_batch`] and [`Self::end_frame`], the clear is
    /// fused into the single frame `RenderPass`.
    pub fn clear(&self, color: &str) {
        let rgba = Self::parse_color(color, 1.0);
        let Ok(mut batch) = self.batch.lock() else {
            return;
        };
        batch.clear_color = Some(rgba);
        batch.vertices.clear();
        if !batch.in_frame {
            let _ = self.flush_batch_locked(&mut batch);
        }
    }

    /// Project a world-space point to screen space.
    pub fn project(&self, world: Vec3) -> Option<ScreenPoint> {
        self.camera.project(world, self.viewport_size)
    }

    /// Clear tracked node positions (call before each render).
    pub fn clear_node_positions(&mut self) {
        self.node_positions.clear();
    }

    /// Get tracked node positions (for epistemic anchor coordination).
    pub fn get_node_positions(&self) -> &[(usize, ScreenPoint, f64)] {
        &self.node_positions
    }

    /// Hit test: find which node contains the given screen point.
    ///
    /// Returns the binary node index if a hit is found, `None` otherwise.
    /// Zero-heap: uses stack-allocated `f64` values for ray calculations.
    pub fn hit_test(&self, point: ScreenPoint) -> Option<usize> {
        for (index, pos, radius) in self.node_positions.iter().rev() {
            let dx = point.x - pos.x;
            let dy = point.y - pos.y;
            let distance_squared = dx * dx + dy * dy;
            let radius_squared = *radius * *radius;

            if distance_squared <= radius_squared {
                return Some(*index);
            }
        }
        None
    }

    /// Coordinate epistemic anchor at screen coordinates (`x`, `y` in physical pixels).
    pub fn pick_anchor(&self, x: f64, y: f64) -> Option<usize> {
        let point = ScreenPoint { x, y };
        self.hit_test(point)
    }

    /// Legacy method for backward compatibility - use `pick_anchor()` for epistemic anchor coordination.
    #[deprecated(note = "Use pick_anchor() for epistemic anchor coordination")]
    pub fn pick(&self, x: f64, y: f64) -> Option<usize> {
        self.pick_anchor(x, y)
    }

    /// Check if mouse is hovering over epistemic anchor at screen coordinates (`x`, `y` in physical pixels).
    pub fn hover_anchor(&self, x: f64, y: f64) -> Option<usize> {
        let point = ScreenPoint { x, y };
        self.hit_test(point)
    }

    /// Legacy method for backward compatibility - use `hover_anchor()` for epistemic anchor coordination.
    #[deprecated(note = "Use hover_anchor() for epistemic anchor coordination")]
    pub fn hover(&self, x: f64, y: f64) -> Option<usize> {
        self.hover_anchor(x, y)
    }

    pub(super) fn push_line_triangles(
        out: &mut Vec<ScreenVertex>,
        viewport: (f64, f64),
        a: ScreenPoint,
        b: ScreenPoint,
        rgba: [f32; 4],
        width: f64,
    ) {
        let width_px = viewport.0.max(1.0) as f32;
        let height_px = viewport.1.max(1.0) as f32;

        let x1 = ((a.x as f32 / width_px) * 2.0 - 1.0) * (width_px / height_px);
        let y1 = 1.0 - (a.y as f32 / height_px) * 2.0;
        let x2 = ((b.x as f32 / width_px) * 2.0 - 1.0) * (width_px / height_px);
        let y2 = 1.0 - (b.y as f32 / height_px) * 2.0;

        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt();
        if !len.is_finite() || len <= f32::EPSILON {
            return;
        }
        let line_width = width as f32 / width_px;
        let nx = -dy / len * line_width;
        let ny = dx / len * line_width;

        let v0 = ScreenVertex {
            position: [x1 + nx, y1 + ny],
            color: rgba,
        };
        let v1 = ScreenVertex {
            position: [x1 - nx, y1 - ny],
            color: rgba,
        };
        let v2 = ScreenVertex {
            position: [x2 + nx, y2 + ny],
            color: rgba,
        };
        let v3 = ScreenVertex {
            position: [x2 - nx, y2 - ny],
            color: rgba,
        };
        out.extend_from_slice(&[v0, v1, v2, v2, v1, v3]);
    }

    pub(super) fn push_disc_triangles(
        out: &mut Vec<ScreenVertex>,
        viewport: (f64, f64),
        p: ScreenPoint,
        radius: f64,
        rgba: [f32; 4],
    ) {
        let width_px = viewport.0.max(1.0) as f32;
        let height_px = viewport.1.max(1.0) as f32;

        let cx = ((p.x as f32 / width_px) * 2.0 - 1.0) * (width_px / height_px);
        let cy = 1.0 - (p.y as f32 / height_px) * 2.0;
        let r = (radius as f32 / width_px) * 2.0;
        let center = ScreenVertex {
            position: [cx, cy],
            color: rgba,
        };

        let segments = 16usize;
        out.reserve(segments * 3);
        let mut prev_x = cx + r;
        let mut prev_y = cy;
        for i in 1..=segments {
            let angle = (i as f32 / segments as f32) * std::f32::consts::PI * 2.0;
            let x = cx + angle.cos() * r;
            let y = cy + angle.sin() * r;
            out.push(center);
            out.push(ScreenVertex {
                position: [prev_x, prev_y],
                color: rgba,
            });
            out.push(ScreenVertex {
                position: [x, y],
                color: rgba,
            });
            prev_x = x;
            prev_y = y;
        }
    }

    pub(super) fn push_polygon_triangles(
        out: &mut Vec<ScreenVertex>,
        viewport: (f64, f64),
        points: &[ScreenPoint],
        rgba: [f32; 4],
    ) {
        if points.len() < 3 {
            return;
        }
        let width_px = viewport.0.max(1.0) as f32;
        let height_px = viewport.1.max(1.0) as f32;
        let to_vertex = |p: &ScreenPoint| ScreenVertex {
            position: [
                ((p.x as f32 / width_px) * 2.0 - 1.0) * (width_px / height_px),
                1.0 - (p.y as f32 / height_px) * 2.0,
            ],
            color: rgba,
        };
        let v0 = to_vertex(&points[0]);
        out.reserve((points.len() - 2) * 3);
        let mut prev = to_vertex(&points[1]);
        for p in &points[2..] {
            let curr = to_vertex(p);
            out.push(v0);
            out.push(prev);
            out.push(curr);
            prev = curr;
        }
    }

    /// Draw a screen-space line segment.
    pub fn line(&self, a: ScreenPoint, b: ScreenPoint, color: &str, alpha: f64, width: f64) {
        let rgba = Self::parse_color(color, alpha);
        let mut vertices = Vec::with_capacity(6);
        Self::push_line_triangles(&mut vertices, self.viewport_size, a, b, rgba, width);
        self.render_vertices(&vertices, etalon::PrimitiveTopology::TriangleList);
    }

    /// Draw a filled screen-space disc (billboarded point).
    pub fn point(&self, p: ScreenPoint, radius: f64, color: &str, alpha: f64) {
        let rgba = Self::parse_color(color, alpha);
        let mut vertices = Vec::with_capacity(48);
        Self::push_disc_triangles(&mut vertices, self.viewport_size, p, radius, rgba);
        self.render_vertices(&vertices, etalon::PrimitiveTopology::TriangleList);
    }

    /// Fill a screen-space polygon.
    pub fn fill_polygon(&self, points: &[ScreenPoint], color: &str, alpha: f64) {
        if points.len() < 3 {
            return;
        }
        let rgba = Self::parse_color(color, alpha);
        let mut vertices = Vec::with_capacity((points.len() - 2) * 3);
        Self::push_polygon_triangles(&mut vertices, self.viewport_size, points, rgba);
        self.render_vertices(&vertices, etalon::PrimitiveTopology::TriangleList);
    }

    fn render_vertices(&self, vertices: &[ScreenVertex], _topology: etalon::PrimitiveTopology) {
        if vertices.is_empty() {
            return;
        }
        let Ok(mut batch) = self.batch.lock() else {
            return;
        };
        batch.vertices.extend_from_slice(vertices);
        if !batch.in_frame {
            let _ = self.flush_batch_locked(&mut batch);
        }
    }
}
