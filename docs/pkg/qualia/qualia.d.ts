/* tslint:disable */
/* eslint-disable */

/**
 * The Federated Node Manager handles discovery and WebRTC offloading
 */
export class FederatedNodeManager {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Probes the local network/IPC for an installed 64-bit native daemon
     */
    discover_capabilities(): boolean;
    /**
     * Creates the node manager.
     */
    constructor();
    /**
     * Attempts to route a heavy mathematical payload to the native daemon
     */
    offload_intent(intent: WasmOffloadIntent): string;
}

/**
 * Browser canvas HUD. Place its transparent canvas above the Portal canvas.
 * Coordinates are in canvas pixels, independent of CSS scaling.
 */
export class QualiaHud {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Move focus between enabled buttons and return the focused action ID.
     */
    focus_next(reverse: boolean): string;
    /**
     * Focused HUD action.
     */
    focused_action(): string;
    /**
     * Return an action ID for a button under the pointer, in canvas pixels.
     */
    hit_test(x: number, y: number): string;
    layout_items_flex(viewport_w: number, viewport_h: number): void;
    /**
     * Creates `QualiaHud` with the given state.
     */
    constructor(canvas: HTMLCanvasElement);
    /**
     * Repaint the current document. Uses no Rust heap allocations.
     */
    paint(): void;
    /**
     * Sets `camera_near_plane`.
     */
    set_camera_near_plane(near: number): void;
    /**
     * Use the same orbit camera as Portal to project world markers into HUD pixels.
     */
    set_camera_target(yaw: number, pitch: number, zoom: number, x: number, y: number, z: number): void;
    /**
     * Solves flex layout for all HUD items using the Etalon 2D vector HUD layout engine.
     * Updates position and dimensions for auto-sized items (`w == 0.0` or `h == 0.0`).
     * Replace the presentation document directly from binary W3C CBOR-LD (`0xD9 0x0501`).
     */
    set_document_cbor_ld(bytes: Uint8Array): void;
    /**
     * Replace the presentation document. Bounds and size are checked before adoption.
     */
    set_document_json(json: string): void;
}

/**
 * Portal tier: 0 = CPU canvas2d fallback, 1 = tensor projection, 2 = WebGPU ambient.
 */
export class QualiaPortal {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Whether the U3 AcousticPlane is effectively on — user flag AND
     * the operational-mode gate (off in Reserve).
     */
    acoustic_enabled(): boolean;
    /**
     * SharedArrayBuffer byte length for zero-copy U3 handoff (requires COOP/COEP).
     */
    acoustic_sab_byte_length(): number;
    /**
     * Serialized `AcousticUniform` bytes for AudioWorklet `SharedArrayBuffer` handoff.
     */
    acoustic_uniform_bytes(): Uint8Array;
    /**
     * Phenomenal U3 float uniform count (18 scalars + 64 preview bins).
     */
    acoustic_uniform_float_count(): number;
    /**
     * Flat `f32` uniform for AudioWorklet message port (18 scalars + 64 preview bins).
     */
    acoustic_uniform_floats(): Float32Array;
    /**
     * Ambient light intensity.
     */
    ambient_intensity(): number;
    /**
     * Phase 2 — drive the loaded mesh artefact with a kinematic joint (visible physics). `kind` is
     * `"prismatic"` (slide) or anything else = `"revolute"` (spin); `(ax,ay,az)` is the axis
     * (normalised here; defaults to +Y if zero); `rate` is rad/s (revolute) or units/s (prismatic).
     */
    animate_artefact(kind: string, ax: number, ay: number, az: number, rate: number): void;
    /**
     * Serializes current animation state to JSON.
     */
    animation_snapshot_json(): string;
    /**
     * Phase 2 — whether the artefact's proposed motion is currently being refused (clamped).
     */
    artefact_refused(): boolean;
    /**
     * Bind an admitted branch to its Etalon aeroelastic wind oscillator.
     */
    bind_hmc_aeroelastic_wind(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Bind a Q42/M64 serial hinge chain rooted at `actor_group_iri` on the
     * resident skin's first frame, whose chain pose must agree with bind.
     * Joint IRIs are JSON strings in Q42 slot order.
     * The solver waits for a base-frame metre target before its first step.
     */
    bind_hmc_dca_chain(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string, joint_iris_json: string): number;
    /**
     * Run one Q42 `MuscleRecruitment` track targeting the admitted FEMC cage.
     * An optional verified N3 source derives the track's keyframes at setup.
     */
    bind_hmc_femc_macro(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string, rule_source?: string | null): void;
    /**
     * Bind a standalone quantized mesh's FEMC surface to an EONT-authorized
     * Q42 cage and its verified M64 rest vertices.
     */
    bind_hmc_femc_motion(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Bind fitted hydraulic nodes to resident skin joints or assembly leaves.
     * The node and edge arguments are JSON string arrays in Q42 slot order.
     */
    bind_hmc_hydraulic_motion(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string, node_iris_json: string, edge_iris_json: string): number;
    /**
     * Bind an admitted six-DOF hull to a single unit-scale IOVR leaf whose
     * authored rest pose agrees with the Q42 world pose in metres.
     */
    bind_hmc_marine_vehicle(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Start one Q42 and M64 torsional controller on the mounted actor.
     */
    bind_hmc_semantic_feedback(hmc: Uint8Array, asset_key: string, material_key: string, action_iri: string, context_iri: string, actor_group_iri: string): void;
    /**
     * Start an EONT-authorized public kinematic macro on the mounted actor.
     * Returns the number of bound rotation, morph-weight and blend-axis tracks.
     */
    bind_hmc_semantic_macro(hmc: Uint8Array, asset_key: string, action_iri: string, context_iri: string, actor_group_iri: string): number;
    /**
     * Execute one strict N3 keyframe rule already present in the mounted Q42
     * semantic model's rule sources for `context_iri`.
     */
    bind_hmc_semantic_rule_macro(hmc: Uint8Array, asset_key: string, action_iri: string, context_iri: string, actor_group_iri: string, rule_source: string): number;
    /**
     * Cold-path Scene / Anatomy lifecycle receipt. Success requires a retained upload
     * and at least one presented renderer frame.
     */
    body_render_receipt(): any;
    /**
     * Phase 5 (affordability rail) — whether a device tier (`0`=Full, `1`=Eco, `2`=Reserve)
     * collapses a qapp's 3D scene to its 2D pane under the budget rule. Pure (no state change);
     * the qapp planner (`render::authoring`) uses the same `OperationalMode::supports_3d` source.
     */
    budget_collapses_3d(mode_code: number): boolean;
    /**
     * Camera orbit pitch (radians).
     */
    camera_pitch(): number;
    /**
     * X of the camera look-at target.
     */
    camera_target_x(): number;
    /**
     * Y of the camera look-at target.
     */
    camera_target_y(): number;
    /**
     * Z of the camera look-at target.
     */
    camera_target_z(): number;
    /**
     * Camera orbit yaw (radians).
     */
    camera_yaw(): number;
    /**
     * Camera zoom (eye distance in world units).
     */
    camera_zoom(): number;
    /**
     * Clear the retained `.emf` companion field and restore the uncoloured appearance
     * of any currently mounted anatomy surface or cutaway.
     */
    clear_emf(): void;
    clear_hmc_semantic_motion(): void;
    clear_qac(): void;
    /**
     * Clears scene activities idle since `idle`.
     */
    clear_scene_activities(idle: bigint): void;
    /**
     * Wavefunction collapse — set node `q` to 0 in the resident session manifold.
     */
    collapse_node_q(index: number): void;
    /**
     * Compact ABI-v2 records by stable visible indices into caller-owned bytes, preserving IDs.
     */
    compact_mesh_instance_records(source_records: Uint8Array, visible_indices: Uint32Array, compacted_output: Uint8Array): number;
    /**
     * Complete a host recovery attempt. The host reports `webgpu`, `webgl2`,
     * or `canvas2d`; recovered GPU backends re-upload the retained reduced
     * mesh and full semantic tensor on the next frame.
     */
    complete_graphics_recovery(backend: string): void;
    /**
     * Pending ICP commands in the SPSC ring.
     */
    control_pending(): number;
    /**
     * Allocate zeroed acoustic SAB with Q3AS header.
     */
    create_acoustic_sab(): SharedArrayBuffer;
    /**
     * Select visible source instances without allocating. Bounds use three floats per record,
     * transforms use 16 column-major floats, and the view-projection matrix uses 16 floats.
     * Invalid bounds fail open; returned indices preserve source order.
     */
    cull_mesh_instance_indices(bounds_min: Float32Array, bounds_max: Float32Array, transforms_column_major: Float32Array, view_projection_column_major: Float32Array, visible_indices: Uint32Array): number;
    /**
     * Observable sky / water / mesh occupancy and GLES unpack counters.
     * Cold diagnostic path only (host receipt cadence). HAL counters on the
     * render submit path are atomics.
     */
    debug_scene_snapshot(): any;
    /**
     * Phase 2 — visible **deterministic refusal**: slide the artefact along +X (prismatic joint)
     * into a world bound; the admission gate refuses poses that would leave the bound, so the
     * artefact deterministically halts at the wall instead of passing through.
     */
    demo_artefact_refusal(): void;
    /**
     * Drain up to `max` control commands and apply to this portal. Returns count applied.
     */
    drain_control_commands(max: number): number;
    /**
     * Drain pending sonic tokens into a JS `BigUint64Array` or `Array` of token raw values.
     */
    drain_sonic_tokens(max: number): any;
    /**
     * Field residency: 0 empty, 1 pending WebGPU, 2 uploaded, 3 unavailable.
     * Upload is not a claim that a browser frame has presented field pixels.
     */
    emf_display_state(): number;
    /**
     * Spatially encode a JSON scene, upload the resulting tensor
     * buffer, and return the parsed scene record.
     */
    encode_geometry(json: string): any;
    /**
     * Standpoint epistemic-quality scalar ∈ [0, 1].
     */
    epistemic_q(): number;
    /**
     * Dedicated GPU worker recovery session generation.
     */
    etalon_session_generation(): number;
    /**
     * Operational transport mode for dedicated WebWorker IPC.
     */
    etalon_transport_mode(): string;
    /**
     * Dedicated GPU worker steward lifecycle state (0=Initializing, 1=Ready, 2=Running, 3=Suspended, 4=Terminated).
     */
    etalon_worker_state(): number;
    /**
     * Configured compensation in stops (EV), including while GPU rendering is unavailable.
     */
    exposure_compensation(): number;
    /**
     * True while an active WebGPU or WebGL2 path applies scene exposure and the SDR transform.
     */
    exposure_transform_available(): boolean;
    /**
     * Poll completed GPU timestamps without blocking. Call at diagnostic cadence, not per frame.
     */
    gpu_pass_timings(): any;
    /**
     * The last hardware backend refused even reduced geometry. The host must
     * replace the context-bound canvas and settle on Canvas2D for this scene.
     */
    graphics_recovery_canvas_only(): boolean;
    /**
     * True when the browser host must replace the context-bound canvas and
     * recreate a renderer before ticking this portal again.
     */
    graphics_recovery_requested(): boolean;
    /**
     * True only while the HDR bloom composite path is active.
     */
    hdr_exposure_available(): boolean;
    /**
     * Compatibility alias for hosts using the original HDR-specific API name.
     */
    hdr_exposure_compensation(): number;
    /**
     * True when the active WebGPU or WebGL2 scene target preserves radiance above SDR white.
     */
    hdr_scene_available(): boolean;
    /**
     * Metre residuals from the last solved frame for the current pair,
     * ordered as primary IK, primary tracking, secondary IK, secondary tracking.
     * Returns an empty array until a paired frame is solved.
     */
    hmc_dca_pair_residuals(): Float64Array;
    /**
     * Packed `[angle radians, angular velocity rad/s]` pairs in joint slot order.
     */
    hmc_dca_state(): Float64Array;
    /**
     * Last solved `[minimum determinant, maximum determinant, enthesis drift in m]`.
     * Returns an empty array before the first solved frame.
     */
    hmc_femc_frame(): Float64Array;
    /**
     * Packed `[flow m³/s, wall shear Pa, conductance fraction]` triples in
     * Q42 edge slot order. Returns an empty array until the first solved frame.
     */
    hmc_hydraulic_edges(): Float64Array;
    /**
     * Pressure readings in Pa, in the supplied Q42 node slot order.
     */
    hmc_hydraulic_pressures(): Float64Array;
    /**
     * Last solved sample in order: time, wxyz rotor, xyz metres, xyz m/s,
     * body-local xyz rad/s, submerged m³, buoyancy N, propulsive W.
     * Returns an empty array until the first solved frame.
     */
    hmc_marine_state(): Float64Array;
    /**
     * Screen-space name chips for in-field labels. Ingest/JS receipt may allocate.
     */
    holograph_label_overlays(canvas_w: number, canvas_h: number): any;
    /**
     * Inspect physical interpretation and original PCM without applying a
     * display or listening conversion. Exact clock integers remain in metadata_tlv_le.
     */
    inspect_emf(bytes: Uint8Array): any;
    inspect_qac(bytes: Uint8Array): any;
    /**
     * Drop accumulated temporal history (e.g. after a camera cut or
     * scene swap) so the next frame isn't ghosted.
     */
    invalidate_temporal_history(): void;
    /**
     * The most recently parsed scene payload, if any.
     */
    last_parsed(): any | undefined;
    /**
     * P9.2 — Load a `.10d` container asset: parse the section table, extract
     * the QuantizedMesh, optional SurfaceReading (per-vertex colour), optional
     * UV01, optional MAT3/MAT4, Tensor10DNodes (provenance), and mesh frames;
     * upload to the GPU. Texture bytes stay in HMC/deps (`load_texture_encoded`).
     *
     * **Governance fail-closed:** if the header carries
     * `FLAG_DEFAULT_DISPOSITION_REFUSE` (bit 0) and no attestation section is
     * present, the mesh is loaded for display but `description` marks it as
     * governance-refused — not citable as provenance until attested.
     *
     * Returns a JS object `{ vertex_count, triangle_count, provenance_mu, tier }`.
     * Pass `true` for a registered authored exterior. Section planes always
     * evaluate the signed-distance field from the same bytes.
     */
    load_10d(bytes: Uint8Array, prefer_authored_exterior?: boolean | null): any;
    /**
     * S5.1 colour-by-load — like [`load_10d`] but paints the whole organ mesh a single uniform linear
     * RGBA. The host resolves each organ's body-system percept
     * (`qualia-client-core … AnatomyViewReport::paint_organs`) and passes that system's σ-derived colour
     * (`OrganPercept.percept.rgba`) here, so the 3D body is coloured by accumulated burden. Same
     * governance fail-closed as `load_10d`. (Deliberately parallels `load_10d` rather than sharing a
     * refactored helper: the portal path is wasm+GPU-only and not runtime-testable here, so the proven
     * `load_10d` is left untouched — unify them in the browser-test pass when the anatomy GLBs land.)
     */
    load_10d_colored(bytes: Uint8Array, r: number, g: number, b: number, a: number): any;
    /**
     * Load a multi-asset scene: `Array<{bytes: .10d, r,g,b,a, id?}>` (QG-20).
     * General scene asset loader for environment/game scenes, town layouts,
     * vehicles, and user props.
     */
    load_assets_colored(assets: Array<any>): any;
    /**
     * S5.8 (web) — load the whole body directly from a `.hmc` **anatomy pack**
     * bundle (see [`crate::bundle`]). Parses the bundle with the *shared* Rust
     * reader (the same code the native host uses — "one reader, both channels"),
     * reads each organ's sealed `.10d` plus its
     * [`AnatomyOrganMeta`](crate::render::anatomy_pack::AnatomyOrganMeta) (system
     * colour + anatomical position), and hands them to
     * [`Self::load_body_organs_colored`]. This is the pure-web render path — no
     * Tauri host / `webizen://` needed: the browser fetches one `.hmc` file and
     * renders the real body. Returns the same `{organs_loaded, organs_refused,
     * total_triangles}` summary.
     */
    load_body_from_qualia_bundle(bytes: Uint8Array): any;
    /**
     * Like [`Self::load_body_from_qualia_bundle`] but honours the **mixer's per-body-system
     * channels**: `system_levels` is a JS object `{ <system_id>: <level 0..1> }`. An organ whose
     * system level is ≤ 0 is omitted (muted); otherwise its colour alpha is scaled by the level.
     * (The mesh pipeline is currently opaque, so a nonzero level acts as show; smooth opacity lands
     * when the mesh pipeline gains alpha blending — mixer plan P2.) An absent/empty map shows every
     * system at full — so `load_body_from_qualia_bundle` is exactly this with no mixer applied.
     *
     * Decodes organs **in Rust** from the pack buffer — no per-organ JS `Uint8Array` materialisation.
     * That cut peak heap by ~1–2× pack size and is the phone-safe path.
     */
    load_body_from_qualia_bundle_mixed(bytes: Uint8Array, system_levels: any, disabled_parts: any): any;
    /**
     * S5.8 — load the **whole body** as a set of per-organ `.10d` meshes, each painted its body-system's
     * σ-derived RGBA, accumulated into one combined GPU mesh. This is the real-mesh render path.
     *
     * The CCF/HRA reference organs are authored in ONE shared body coordinate space (a brain's vertices
     * sit at the head, a bladder's at the pelvis, skin envelops the whole body), so this **preserves
     * each organ's TRUE position and relative size**: it accumulates the whole-body bounds across all
     * organs and applies **one global centre + scale**, rather than normalising each organ separately
     * (which would flatten proportions and shrink the full-body skin mesh to a dot). Governance
     * fail-closed per organ, as in `load_10d_colored`.
     *
     * `organs` is a JS `Array` of objects: `{ bytes: Uint8Array, r: f32, g: f32, b: f32, a: f32 }`
     * (per-organ colour). Any `x/y/z` fields are ignored — the mesh already carries its position.
     * Returns `{ organs_loaded, organs_refused, total_triangles }`.
     *
     * Prefer [`Self::load_body_from_qualia_bundle_mixed`] for packs — that path never materialises a
     * per-organ JS `Uint8Array` copy (critical on phones).
     */
    load_body_organs_colored(organs: Array<any>): any;
    /**
     * Load a current typed field, retaining original bytes independently of display.
     * Rendering is a declared electric-field-magnitude derivative in local grid coordinates.
     */
    load_emf(bytes: Uint8Array): any;
    /**
     * Select a field explicitly when a recording contains several grids or streams.
     */
    load_emf_selected(bytes: Uint8Array, descriptor_id: number, frame_id: number, clock_id: number, stream_id: number): any;
    /**
     * Load a verified `.10d` asset or native leaf assembly from an HMC bundle.
     * Replaying the resident digest returns its receipt without another upload.
     */
    load_hmc_mesh(hmc_bytes: Uint8Array, asset_key: string): any;
    /**
     * Slice a verified HMC assembly in its authored metre frame. An empty
     * mask selects all SDFB leaves. Slots use terminal occurrence order and
     * the response includes their authored paths through the assembly.
     */
    load_hmc_section_cutaway(hmc: Uint8Array, assembly_key: string, plane_abcd: Float64Array, slab_thickness_m: number, leaf_slots: Uint32Array): any;
    /**
     * Parse a JSON scene payload, stash it as `last_parsed`, and
     * return the parsed record.
     */
    load_json_scene(json: string): any;
    /**
     * Parse a `.q42` (CBOR-LD) payload, stash it as `last_parsed`,
     * and return the parsed record.
     */
    load_q42(bytes: Uint8Array): any;
    /**
     * Admit and retain an explicitly selected actual PCM/STFT entry; no autoplay.
     */
    load_qac(bytes: Uint8Array, selected_entry: number): any;
    /**
     * Layout an RDF document as a holographic semantic graph and upload it to
     * the active theatre: WebGL2 (RGBA32F, required on mobile) or WebGPU (SSBO).
     *
     * `content_type` is a media type (`text/turtle`) or Qualia format id (`turtle`).
     * Scene construction uses the bundled cinema-graph.vibe (Qualia host Scene.*).
     * Returns `{ node_count, triple_count, truncated, backend, labels, layout }`.
     */
    load_rdf_graph(payload: Uint8Array, content_type: string): any;
    /**
     * UTF-8 RDF document helper for `load_rdf_graph`.
     */
    load_rdf_graph_text(payload: string, content_type: string): any;
    /**
     * Hot-edit theatre: evaluate `vibe_src` (`construct_theatre`) then pack GPU nodes.
     * Empty `vibe_src` uses the bundled cinema-graph.vibe.
     */
    load_rdf_graph_vibe(payload: string, content_type: string, vibe_src: string): any;
    /**
     * Generic scene asset alias for [`Self::load_assets_colored`] (QG-20).
     */
    load_scene_assets(assets: Array<any>): any;
    /**
     * Hydrate one content-addressed PNG/JPEG/KTX2 dependency. Role 0 is sRGB
     * base colour, 1 a linear tangent-space normal, 2 linear packed data and
     * 3 sRGB alpha-masked colour. Returns false for an unavailable GPU backend
     * or a KTX2/BasisU payload the adapter cannot transcode (mesh still draws).
     * Call before scene submission so the material bind groups see residency.
     */
    load_texture_encoded(digest: Uint8Array, mime: string, encoded: Uint8Array, role: number, cutoff: number): boolean;
    /**
     * Byte stride of the packed mesh-instance record ABI exposed by `set_mesh_instances`.
     */
    mesh_instance_record_stride(): number;
    /**
     * Version of the packed ABI accepted by `set_mesh_instances`.
     */
    mesh_instance_record_version(): number;
    /**
     * Mount a minimal qapp document into the DOM element `root_id`:
     * clears it, emits a header with the description line, and appends
     * the parsed scene (or a "load a scene first" hint).
     */
    mount_qapp(root_id: string): void;
    /**
     * Frame the camera on a tensor node (`Maps_to_node`).
     */
    navigate_to_node(index: number): void;
    constructor(canvas: HTMLCanvasElement);
    /**
     * Lightweight paint-free QAC container reader: no DOM canvas, WebGPU, or paint loop.
     */
    static new_qac_reader(): QualiaPortal;
    /**
     * Select at pixel; returns index immediately on CPU fallback, else `-1` until next `tick`.
     */
    observe_node_at(x: number, y: number, canvas_w: number, canvas_h: number): number;
    /**
     * VRAM-ledger operational mode as its `u8` code
     * (0 = Full, 1 = Eco, 2 = Reserve).
     */
    operational_mode(): number;
    /**
     * Read a `.hmc` pack's **manifest** without rendering — the list of parts the UI builds its
     * dynamic system + part selectors from. Returns a JS array of `{ key, label, system, systems }`
     * (one per `.10d` entry), so the demo can offer per-system *and* per-part select/deselect driven by
     * what is actually in the loaded pack, not a hardcoded list. Read-only.
     */
    pack_manifest(bytes: Uint8Array): any;
    /**
     * Build the packed ABI from caller-owned column-major transforms and low/high ID words.
     * Output must hold `instance_count * mesh_instance_record_stride()` bytes.
     */
    pack_mesh_instance_records(transforms_column_major: Float32Array, semantic_id_words: Uint32Array, packed_output: Uint8Array): number;
    /**
     * Pick the nearest resource crystal at canvas pixels. `-1` on miss.
     */
    pick_holograph_at(x: number, y: number, canvas_w: number, canvas_h: number): number;
    /**
     * Returns selected tensor index, or `-1` if none / pick still pending.
     */
    poll_selected_node(): number;
    /**
     * A timed presentation cue from an accepted game event. This changes no
     * campaign facts; completed and pending cues survive scene replacement.
     */
    present_scene_activity(token: bigint, joint: bigint, clip: bigint, idle: bigint, duration: number, fade: number): number;
    /**
     * Phase 1.4 — the **2D view** of the resident manifold: each tensor node's `project(.., Plane2D)`
     * shadow as a flat `[x0,y0,x1,y1,...]` array (world units, ~[-1,1]). The 3D scene draws the same
     * nodes through the GPU projector (the `Volume3D` view); both are the *one* manifold projection
     * seen two ways (see `manifold_project`). JS paints this on the 2D companion canvas.
     */
    project_resident_plane2d(time: number): Float32Array;
    /**
     * Publish phenomenal uniform + pending sonic tokens into SAB.
     */
    publish_acoustic_sab(sab: SharedArrayBuffer): void;
    /**
     * Push a packed Interface Control Plane command (`PortalControlCommand` raw `u64`).
     */
    push_control_command(raw: bigint): boolean;
    /**
     * Push a raw `u64` sonic token onto the acoustic ring; `false`
     * when the ring is full.
     */
    push_sonic_token_raw(raw: bigint): boolean;
    /**
     * Exact little-endian bytes plus layout; decimal index avoids JS Number rounding.
     */
    qac_window(start_record_decimal: string, records: number, channel: number): any;
    /**
     * Draw the current EMF slice on a portal GPU canvas no larger than 1024²,
     * preserving the uploaded field's projection mode (`0` volumetric spectral +
     * Stokes when optical carrier/sigma data is present, `1` electric-magnitude
     * grayscale diagnostic when static). The receipt reports submission, the
     * actual active backend, applied projection mode, and selected field/frame/time.
     */
    render_emf_preview(amplitude_gain: number): any;
    /**
     * Draw the current EMF slice with an explicit projection mode (`0` volumetric
     * spectral + Stokes, `1` electric-magnitude grayscale diagnostic).
     */
    render_emf_preview_with_mode(amplitude_gain: number, projection_mode: number): any;
    /**
     * Resize the canvas backing store (and the GPU surface when
     * active), then repaint.
     */
    resize(canvas: HTMLCanvasElement, width: number, height: number): void;
    /**
     * Restores animation state from `json`.
     */
    restore_animation_snapshot_json(json: string): void;
    /**
     * Sample browser ambient telemetry (perf/memory probes) as JS.
     */
    sample_telemetry(): any;
    /**
     * Returns an attestation receipt of current animation state.
     */
    scene_animation_receipt(): any;
    /**
     * Generic scene alias for [`Self::body_render_receipt`] (QG-20).
     */
    scene_render_receipt(): any;
    /**
     * Whether the backend supports the SSAO pass at all.
     */
    screen_space_ao_available(): boolean;
    /**
     * Whether SSAO is currently enabled on the GPU backend
     * (`false` without an active GPU).
     */
    screen_space_ao_enabled(): boolean;
    /**
     * SSAO target height (0 without an active GPU pass).
     */
    screen_space_ao_height(): number;
    /**
     * SSAO target width (0 without an active GPU pass).
     */
    screen_space_ao_width(): number;
    /**
     * Resolve a canonical RDF IRI for the exact currently resident section tuple.
     * Returns an empty string if the tuple is outside the resident section.
     */
    section_iri_for_pick(instance_slot: number, semantic_id_hex: string, surface_region: number): string;
    /**
     * Invert an admitted IRI to one or more stable section pick tuples.
     */
    section_picks_for_iri(iri: string): any;
    /**
     * Seeks scene animation to `time`.
     */
    seek_scene_animation(time: number): void;
    /**
     * Spotlight a holographic resource (`-1` recedes the query light).
     */
    select_holograph_index(index: number): void;
    /**
     * Queue GPU picking at canvas pixel `(x, y)`. Result available after the next `tick`.
     */
    select_node_at(x: number, y: number, canvas_w: number, canvas_h: number): void;
    /**
     * Joint IDs group the pieces of one actor without game-specific naming.
     */
    select_scene_animation_clip(joint_id: bigint, clip_id: bigint, fade_seconds: number): number;
    /**
     * Queue the nearest visible pixel within a radius of 0 to 3 canvas pixels.
     * Region codes are 0 for uncut surface, 1 for cut tissue, and 2 for lumen.
     * Selection completes on a later tick and uses the existing pick accessors.
     */
    select_section_at(x: number, y: number, radius_px: number, surface_region: number): void;
    /**
     * Selected tensor-node index, or `-1` while none/pick pending.
     */
    selected_node_index(): number;
    /**
     * Canonical RDF IRI of the latest admitted section pick.
     */
    selected_section_pick_iri(): string;
    /**
     * Selected mesh semantic identity as hexadecimal, or an empty string while absent/pending.
     */
    selected_semantic_id(): string;
    /**
     * The latest mesh pick, including its source slot and two-bit surface region.
     * The semantic ID remains hexadecimal so JavaScript never truncates a u64.
     */
    selected_semantic_pick(): any;
    /**
     * Enable or mute U3 AcousticPlane (automatically off in Reserve mode).
     */
    set_acoustic_enabled(enabled: boolean): void;
    /**
     * Enable/disable the **ambient particle field** — the mixer's "ambient" channel. Off by
     * default and opt-in: a plain mesh/anatomy view (or a game scene) keeps it off, and a
     * Tensor10D upload never forces it on. Hosts that want the tensor-node particle view
     * enable it explicitly.
     */
    set_ambient_enabled(on: boolean): void;
    /**
     * Sets reduced-motion accessibility flag.
     */
    set_animation_reduced_motion(reduced: boolean): void;
    /**
     * Toggle auto temporal smoothing; a change invalidates the
     * temporal history so the first frame isn't blended from stale data.
     */
    set_auto_temporal_enabled(enabled: boolean): void;
    /**
     * Replace the person-authored body fit. Pass JSON matching wellfare `BodyFit`.
     * Applied on the next `load_body_*` upload. Empty / invalid JSON resets to identity.
     */
    set_body_fit_json(json: string): void;
    /**
     * Orbit camera IPC from the UI shell (yaw/pitch in radians, zoom = eye distance).
     */
    set_camera(yaw: number, pitch: number, zoom: number): void;
    /**
     * Shared native lens state for hardware rendering and CPU picking.
     */
    set_camera_near_plane(near: number): void;
    /**
     * RTS camera pan IPC (moves look-at center point in world space).
     */
    set_camera_pan(target_x: number, target_y: number, target_z: number): void;
    /**
     * Full camera placement (yaw, pitch, zoom, and world-space target center).
     */
    set_camera_target(yaw: number, pitch: number, zoom: number, target_x: number, target_y: number, target_z: number): void;
    /**
     * Configure viewport background / sky clear color (r, g, b, a in 0.0..1.0).
     */
    set_clear_color(r: number, g: number, b: number, a: number): void;
    /**
     * Set the display mode by name (`DisplayMode::from_str`;
     * unrecognised names fall back to its default).
     */
    set_display_mode(mode: string): void;
    /**
     * Upload packed IBL probe coefficients plus a fallback radiance
     * colour; `false`/error when the GPU backend can't take them.
     */
    set_environment_probe_data(packed_probes: Float32Array, fallback_radiance: Float32Array): boolean;
    /**
     * Configure manual exposure compensation in stops (EV), clamped to -8…+8.
     * The configured value is retained while the GPU output path is unavailable.
     */
    set_exposure_compensation(ev: number): boolean;
    set_gpu_pass_timing_enabled(enabled: boolean): void;
    /**
     * Compatibility alias for hosts using the original HDR-specific API name.
     */
    set_hdr_exposure_compensation(ev: number): boolean;
    /**
     * Select a single base-frame target in metres on the next playback frame.
     */
    set_hmc_dca_target(x_m: number, y_m: number, z_m: number): void;
    /**
     * Select two base-frame target points in metres, with the three primary
     * coordinates followed by the three secondary coordinates. The second
     * point must match the Q42-authored marker separation.
     */
    set_hmc_dca_target_pair(targets_m: Float64Array): void;
    /**
     * Set the persistent muscle activation fraction for the resident cage.
     */
    set_hmc_femc_activation(fraction: number): void;
    /**
     * Set persistent signed source flows in m³/s, one per admitted node.
     */
    set_hmc_hydraulic_sources(sources: Float64Array): void;
    /**
     * Set signed throttle and rudder fractions, each in `[-1,1]`.
     */
    set_hmc_marine_control(throttle: number, rudder: number): void;
    set_hmc_semantic_feedback_goal(radians: number): void;
    /**
     * Configure directional sun lighting (direction vector, sun intensity, and ambient intensity).
     */
    set_lighting(sun_x: number, sun_y: number, sun_z: number, sun_intensity: number, ambient_intensity: number): void;
    /**
     * Bind exact prototype triangle spans to disjoint native instance-record spans.
     */
    set_mesh_instance_groups(abi_version: number, descriptors: Uint32Array, packed_records: Uint8Array): any;
    /**
     * Replace the current WebGPU mesh instance stream from caller-owned packed records.
     * Each 128-byte record is the native `GpuInstanceRecord` ABI: column-major world transform,
     * inverse-transpose normal frame, low/high `u32` semantic identity words, orientation sign,
     * and zero padding. Callers may compact by CPU visibility indices before passing this slice.
     */
    set_mesh_instances(abi_version: number, packed_records: Uint8Array): number;
    /**
     * Apply an authored atmospheric sky preset:
     * - 0: Cyber-Dark / Deep Void
     * - 1: Daylight (clear sky, high warm sun, balanced ambient)
     * - 2: Sunset / Golden Hour (warm orange sky, low golden sun)
     * - 3: Night / Moonlight (dark indigo sky, cold moonlight)
     * Keep the next `load_body_*` upload in authored coordinates.
     * Anatomy stays false (orbit frame). A town scene sets this so the
     * camera and the mesh share one frame.
     */
    set_preserve_authored_frame(on: boolean): void;
    /**
     * Tune SSAO kernel parameters (world-space radius, strength,
     * depth bias); forwarded to the GPU when active.
     */
    set_screen_space_ao(radius: number, strength: number, bias: number): void;
    /**
     * Enable the budgeted half-resolution screen-space AO pass when available.
     */
    set_screen_space_ao_enabled(enabled: boolean): void;
    /**
     * Set the SSAO per-pixel sample count.
     */
    set_screen_space_ao_sample_count(samples: number): void;
    /**
     * Cut a sealed SDFB .10d in authored metres. The first three values form
     * the normal; the fourth is the offset. A zero slab retains the negative
     * half-space, and a positive slab retains its centered finite thickness.
     */
    set_section_plane(sdfb_10d: Uint8Array, plane_abcd: Float64Array, slab_thickness_m: number): any;
    /**
     * Toggle the shadow pass on the GPU renderer when present.
     */
    set_shadows_enabled(enabled: boolean): void;
    /**
     * Select an authored sky preset index
     * (0 = deep void, 1 = daylight, 2 = sunset, 3 = moonlight).
     */
    set_sky_preset(preset: number): void;
    /**
     * Human-Centric observer standpoint IPC (independent of camera lens).
     *
     * `standpoint_class`: 0=spectator, 1=ephemeral, 2=identifier (DID), 3=vault.
     * `identifier_did`: empty for spectator/ephemeral; supply DID IRI to bind a verified
     * identifier. Vault standpoints require a sealed local data plane (not exposed here).
     */
    set_standpoint(standpoint_class: number, epistemic_q: number, t_slice: number, t_window: number, identifier_did: string): void;
    /**
     * Apply a flat `f32` telemetry sample block to the HUD model.
     */
    set_telemetry(floats: Float32Array): void;
    /**
     * Replace the standpoint temporal slice/window and push it to the
     * GPU when active.
     */
    set_temporal_slice(t_slice: number, t_window: number): void;
    /**
     * Show or hide semantic tensor nodes while retaining uploaded data for picking.
     */
    set_tensor_projection_enabled(on: boolean): void;
    /**
     * Replace the water surface mesh using world-space XYZ triples and triangle indices.
     */
    set_water_geometry(positions_xyz: Float32Array, indices: Uint32Array): boolean;
    /**
     * Set water-surface appearance — RGBA colour, wave amplitude and
     * frequency, and mesh `quality` tier.
     */
    set_water_surface(r: number, g: number, b: number, alpha: number, wave_amplitude: number, wave_frequency: number, quality: number): void;
    /**
     * Set linear-light temperature/tint biases in stops, each bounded to -1…+1.
     * Temperature warms red while cooling blue; positive tint favours green.
     * The value is retained and replayed when a renderer is initialized or recovered.
     */
    set_white_balance(temperature_ev: number, tint_ev: number): boolean;
    /**
     * Whether the active backend supports the shadow pass.
     */
    shadows_available(): boolean;
    /**
     * Number of sonic tokens currently queued in the SPSC ring.
     */
    sonic_token_pending(): number;
    /**
     * Spatially encode a JSON scene without uploading —
     * [`spatial_encode_wasm`] passthrough.
     */
    spatial_encode(json: string): any;
    /**
     * Current standpoint class (observer role code).
     */
    standpoint_class(): number;
    /**
     * Phase 2 — freeze the artefact (joint → identity, no world clamp).
     */
    stop_artefact_animation(): void;
    /**
     * Directional (sun) light intensity.
     */
    sun_intensity(): number;
    /**
     * Standpoint temporal-slice position ∈ [0, 1].
     */
    t_slice(): number;
    /**
     * Standpoint temporal-window width ∈ (0, 1].
     */
    t_window(): number;
    /**
     * Temporal-graphics execution receipt for honesty reporting.
     */
    temporal_graphics_receipt(): any;
    /**
     * Per-frame advance: device-loss check, scene animation, ICP
     * control drain (≤16), time/telemetry/acoustic updates, camera-fly
     * interpolation, then paint.
     */
    tick(canvas: HTMLCanvasElement, dt_ms: number): void;
    /**
     * Device tier — 0 = Canvas2D, 1 = WebGPU-capable, 2 = phenomenal
     * viewport (tensor upload confirmed).
     */
    tier(): number;
    /**
     * Import a 3D mesh asset (OBJ / STL / GLB bytes) and render it as a solid surface (Phase 1.2).
     * The mesh is centred on its bounding-box centroid and scaled so its largest extent is ~1.6
     * units — fitting the orbit camera's default frame (eye at distance 3.5, looking at the origin)
     * — then uploaded to the GPU. `hint` is an optional lowercase extension ("obj"/"stl"/"glb");
     * empty = sniff from the bytes. Returns the triangle count (0 if the GPU path isn't active).
     */
    upload_mesh_asset(bytes: Uint8Array, hint: string): number;
    /**
     * Upload a packed tensor buffer: stores it, feeds the resident
     * substrate and VRAM ledger, forwards to the GPU (promoting the
     * tier to 2 on success), and updates the description line.
     */
    upload_tensor_buffer(bytes: Uint8Array): void;
    /**
     * Configured temperature/tint bias in stops, including while graphics is unavailable.
     */
    white_balance(): Float32Array;
    /**
     * Write posed XYZ triples into an authored scene span. Compact backends
     * receive the replay mesh's mapped positions, never original offsets.
     */
    write_part_vertices(start: number, xyz: Float32Array): void;
}

/**
 * WASM edge offload descriptor — distinct from governance [`crate::llm_agent::AgentIntent`].
 */
export class WasmOffloadIntent {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Creates `WasmOffloadIntent` with the given state.
     */
    constructor(opcode: number, priority: number, payload_size: number);
    /**
     * Builder: `string-payload`.
     */
    static with_string_payload(opcode: number, priority: number, payload: string): WasmOffloadIntent;
    opcode: number;
    payload_size: number;
    priority: number;
}

export class WasmQ42Session {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Number of quins in the session's active state.
     */
    active_quin_count(): number;
    /**
     * Advances the session clock to `tick` (Lamport-style; must be monotone).
     */
    advance_tick(tick: bigint): void;
    /**
     * Commits staged mutations to the journal under `command_hash`/`actor_did`
     * provenance; returns the committed tick/sequence.
     */
    commit_transaction(command_hash: bigint, actor_did: bigint): number;
    /**
     * The session's current logical tick.
     */
    current_tick(): bigint;
    /**
     * Export all currently active Quins as a flat contiguous 48-byte buffer.
     */
    export_active_quins_bytes(): Uint8Array;
    /**
     * Exports the underlying journal's raw bytes (durable serialization).
     */
    export_journal_bytes(): Uint8Array;
    /**
     * Load an existing durable Q42 session from journal bytes and optional base Quin snapshot bytes.
     */
    static load_from_bytes(journal_bytes: Uint8Array, base_quins_bytes: Uint8Array): WasmQ42Session;
    /**
     * Creates a new durable Q42 session for `world_did_hash` over an
     * in-memory journal; `base_digest_bytes` supplies the 32-byte base digest
     * (shorter inputs error).
     */
    constructor(world_did_hash: bigint, base_digest_bytes: Uint8Array);
    /**
     * Check if a Quin matching the given pattern exists in the active session (0 = wildcard).
     */
    query_has_quin(s: bigint, p: bigint, o: bigint): boolean;
    /**
     * Query the object value for a given (subject, predicate) pair.
     */
    query_object_for_predicate(s: bigint, p: bigint): bigint | undefined;
    /**
     * Rewind session state to a specific simulation/historical tick.
     */
    rewind_to_tick(base_quins_bytes: Uint8Array, target_tick: bigint): void;
    /**
     * Discards all staged adds/removes in the open transaction.
     */
    rollback_staged(): void;
    /**
     * Stages an add of the quin built from `(s,p,o,c,m)` — parity is computed
     * as the XOR fold — into the current transaction.
     */
    stage_add_quin(s: bigint, p: bigint, o: bigint, c: bigint, m: bigint): void;
    /**
     * Stages a remove of the quin built from `(s,p,o,c,m)` (XOR-fold parity
     * computed) in the current transaction.
     */
    stage_remove_quin(s: bigint, p: bigint, o: bigint, c: bigint, m: bigint): void;
}

export class WasmSimulationWorld {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Compute group formation destinations for `count` agents (QG-11).
     * Returns interleaved destination coordinates: [x0, y0, x1, y1, ...].
     */
    compute_group_formation(target_x: number, target_y: number, count: number, obstacles: Uint8Array, width: number, height: number): Int32Array;
    /**
     * Deterministic hash of the world state (for replay verification).
     */
    compute_state_hash(): bigint;
    /**
     * The current simulation tick.
     */
    current_tick(): bigint;
    /**
     * Deterministic 2D grid pathfinder (QG-11).
     * Returns interleaved waypoint coordinates: [x0, y0, x1, y1, ...].
     */
    find_path_grid(start_x: number, start_y: number, target_x: number, target_y: number, obstacles: Uint8Array, width: number, height: number): Int32Array;
    /**
     * X position of `entity_id` in millimetres, or `None` if unregistered.
     */
    get_agent_pos_x_mm(entity_id: bigint): bigint | undefined;
    /**
     * Y position of `entity_id` in millimetres, or `None` if unregistered.
     */
    get_agent_pos_y_mm(entity_id: bigint): bigint | undefined;
    /**
     * Creates a deterministic fixed-tick simulation world with RNG `seed`.
     */
    constructor(seed: bigint);
    /**
     * Spatial box query returning matching entity IDs as strings (for u64 JS precision).
     */
    query_agents_in_bounds(min_x_mm: bigint, min_y_mm: bigint, max_x_mm: bigint, max_y_mm: bigint): string[];
    /**
     * Registers `entity_id` at position `(x_mm, y_mm)`; `false` if the entity
     * table is full.
     */
    register_agent(entity_id: bigint, x_mm: bigint, y_mm: bigint): boolean;
    /**
     * Advances the simulation one tick, draining the command queue; returns
     * the number of receipts produced.
     */
    step_tick(): number;
    /**
     * Queues a `SimulationCommand` for `target_tick`; rejected commands
     * return a JS error describing the rejection reason.
     */
    submit_command(target_tick: bigint, sequence: number, actor_did: bigint, command_opcode: number, target_entity: bigint, arg0: bigint, arg1: bigint): void;
}

/**
 * Legacy alias — prefer `QualiaPortal`.
 */
export class WebEngine {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Last parsed document handle.
     */
    last_parsed(): any | undefined;
    /**
     * Loads a JSON scene document.
     */
    load_json_scene(json: string): any;
    /**
     * Loads a `.q42` volume from bytes.
     */
    load_q42(bytes: Uint8Array): any;
    /**
     * Mounts a QApp under DOM `root_id`.
     */
    mount_qapp(root_id: string): void;
    /**
     * Creates `WebEngine` with the given state.
     */
    constructor();
    /**
     * Renders the loaded scene to the bound canvas.
     */
    render_to_canvas(): void;
}

/**
 * WASM bridge: align-sequences.
 */
export function align_sequences_wasm(val: any): any;

/**
 * Black-Scholes European option pricing with full Greeks.
 */
export function black_scholes_wasm(val: any): any;

/**
 * Evaluates input-output multipliers and total requirements via the Leontief inverse (I - A)^(-1).
 */
export function calculate_leontief_multipliers_wasm(val: any): any;

/**
 * Evaluates distributional and welfare metrics (Gini, Atkinson index, Palma ratio,
 * mean, median, P10, P90) and emits an auditable `CalculationReceipt`.
 */
export function calculate_welfare_metrics_wasm(val: any): any;

/**
 * Symbolic derivative. Input `{ expr, var }` (e.g. `{ "expr":"x^3 - 2*x^2 + 5",
 * "var":"x" }`) → `{ derivative }`. The result is simplified, then rendered with the
 * `Expr` `Display` (fully parenthesised). Errors on a parse failure.
 */
export function cas_differentiate_wasm(val: any): any;

/**
 * Numerically evaluate an expression given variable bindings. Input
 * `{ expr, bindings }` where `bindings` is an object of `name -> number`
 * (e.g. `{ "expr":"x^2 + 3*x + 2", "bindings":{ "x":4 } }`) → `{ value }`.
 * Errors if a referenced variable is unbound, or the result is non-finite
 * (division by zero, √negative, ln of a non-positive value).
 */
export function cas_evaluate_wasm(val: any): any;

/**
 * Distribute products over sums and expand small (≤ 8) positive integer powers, so the
 * result has no product/power over an additive child. Value-preserving. Input
 * `{ expr }` → `{ expanded }`. Errors on a parse failure.
 */
export function cas_expand_wasm(val: any): any;

/**
 * Factor a real quadratic `a·x² + b·x + c` into `a·(x − r₁)·(x — r₂)` (roots snapped to
 * integers/halves when numerically close). Input `{ a, b, c, var }` (`var` defaults to
 * `"x"`) → `{ factored }`. Errors when `a = 0` or the discriminant is negative (no real
 * factorisation).
 */
export function cas_factor_wasm(val: any): any;

/**
 * Algebraic simplification (constant folding + identity elimination, to a bounded
 * fixpoint). Input `{ expr }` → `{ simplified }`. Errors on a parse failure.
 */
export function cas_simplify_wasm(val: any): any;

/**
 * Symbolic roots of `a·x² + b·x + c = 0` as `(-b ± √(b²−4ac)) / (2a)` (simplified
 * `Expr` strings), plus their numeric values when the discriminant is non-negative.
 * Input `{ a, b, c }` → `{ roots:[{ expr, value }] }`. For `a = 0, b ≠ 0` returns the
 * single linear root `-c/b`; for `a = 0, b = 0` returns an empty list. A complex /
 * non-finite root value is reported as `null`.
 */
export function cas_solve_quadratic_wasm(val: any): any;

/**
 * But-for / reachability causation (`causal::caused`).
 */
export function causal_caused_wasm(val: any): any;

/**
 * WASM bridge: check-drug-interactions.
 */
export function check_drug_interactions_wasm(val: any): any;

/**
 * Description-logic subsumption check (`check_subsumption_quin`).
 */
export function check_subsumption_wasm(val: any): any;

/**
 * Compiles a query string (SPARQL WHERE-clause or N-Triples pattern) to a JSON
 * description of the Webizen VM bytecode program.  Useful for playground inspection
 * and benchmarking the compilation pipeline without supplying a database.
 */
export function compile_query_to_json(query: string): string;

/**
 * Compile Turtle / N3 `sh:NodeShape` documents into ShapeSpec-compatible JSON (UE-050).
 */
export function compile_shacl_turtle_wasm(turtle: string): any;

/**
 * WASM bridge: compute-framingham-risk.
 */
export function compute_framingham_risk_wasm(val: any): any;

/**
 * WASM bridge: compute-molecular-descriptors.
 */
export function compute_molecular_descriptors_wasm(val: any): any;

/**
 * Evaluates ordinary least squares regression with complete diagnostics and receipt.
 */
export function compute_ols_diagnostics_wasm(val: any): any;

/**
 * Stateless PID controller step.
 * Returns { output, new_error, new_integral } for chaining into the next step.
 */
export function compute_pid_step_wasm(val: any): any;

/**
 * WASM bridge: compute-reaction-metrics.
 */
export function compute_reaction_metrics_wasm(val: any): any;

/**
 * WASM bridge: compute-thermochemistry.
 */
export function compute_thermochemistry_wasm(val: any): any;

/**
 * Creates `canvas`.
 */
export function create_canvas(width: number, height: number): HTMLCanvasElement;

/**
 * AEAD decrypt + verify. Input `{ algorithm, key:{text|hex}, nonce:{text|hex},
 * ciphertext:{text|hex}, aad?:{text|hex} }` → `{ algorithm, plaintext_hex,
 * plaintext_utf8?, bytes }`. Fails closed on a bad tag / wrong key, nonce, or aad.
 */
export function crypto_aead_decrypt(val: any): any;

/**
 * AEAD encrypt. Input `{ algorithm, key:{text|hex}, nonce:{text|hex},
 * plaintext:{text|hex}, aad?:{text|hex} }` → `{ algorithm, ciphertext_hex, bytes }`.
 * `algorithm` ∈ aes256gcm | chacha20poly1305 | xchacha20poly1305. Key is 32 bytes;
 * nonce 12 (24 for xchacha). The caller owns the nonce — NEVER reuse a (key, nonce).
 */
export function crypto_aead_encrypt(val: any): any;

/**
 * BLAKE3 digest (256-bit).
 */
export function crypto_blake3(val: any): any;

/**
 * HKDF-SHA256 key derivation (RFC 5869). Input
 * `{ ikm:{text|hex}, salt?:{text|hex}, info?:{text|hex}, length }` →
 * `{ algorithm, okm_hex, length }`. `length` is output bytes (1..=8160).
 */
export function crypto_hkdf_sha256(val: any): any;

/**
 * SHA-256 digest of `{ text } | { hex }` → `{ algorithm, hex, bytes }`.
 */
export function crypto_sha256(val: any): any;

/**
 * SHA3-256 (Keccak) digest.
 */
export function crypto_sha3_256(val: any): any;

/**
 * SHA-512 digest.
 */
export function crypto_sha512(val: any): any;

/**
 * Dummy design. `{ categories:number[] }` → matrix + labels.
 */
export function design_dummies_wasm(val: any): any;

/**
 * WASM: encodes a design.
 */
export function design_encode_wasm(json: string): any;

/**
 * WASM bridge: detect-functional-groups.
 */
export function detect_functional_groups_wasm(val: any): any;

/**
 * WASM bridge: device-storage-policy.
 */
export function device_storage_policy_wasm(): any;

/**
 * Enforces the rights ontology prior to transmission (e.g., checking DID constraints)
 */
export function enforce_rights_ontology(subject_did: bigint): boolean;

/**
 * Runs ontological entity verification over a `.10d` container and returns
 * the report as a JS value (`NULL` on serialization failure).
 */
export function entity_verify_10d_wasm(bytes: Uint8Array): any;

/**
 * Runs ontological entity verification over an `.hmc` bundle and returns
 * the report as a JS value (`NULL` on serialization failure).
 */
export function entity_verify_bundle_wasm(bytes: Uint8Array): any;

/**
 * Enumerate ASP stable-model world contexts (`enumerate_stable_models`).
 */
export function enumerate_stable_models_wasm(val: any): any;

/**
 * Query the browser's storage quota and current OPFS usage (bytes).
 *
 * Returns `{ quota: number, usage: number, available: number }`.
 * On mobile PWA the quota is typically 60 % of free disk space (Chrome) or
 * up to 1 GB on iOS Safari. Call this before a large ingest to check headroom.
 */
export function estimate_browser_storage(): Promise<any>;

/**
 * Evaluate deontic norms in a quin frame (`evaluate_deontic_contract`).
 */
export function evaluate_deontic_wasm(val: any): any;

/**
 * Evaluate epistemic claims (`evaluate_epistemic_frame`).
 */
export function evaluate_epistemic_wasm(val: any): any;

/**
 * WASM bridge: evaluate-inference-guard.
 */
export function evaluate_inference_guard_wasm(value: any): any;

/**
 * WASM bridge: evaluate-lipinski.
 */
export function evaluate_lipinski_wasm(val: any): any;

/**
 * Evaluate an LTL formula against a quin trace (`evaluate_ltl_trace`).
 */
export function evaluate_ltl_trace_wasm(val: any): any;

/**
 * Exact sum `a + b`. Input `{ a: String, b: String }` -> `{ result }`.
 */
export function exact_bigint_add(val: any): any;

/**
 * Truncated division with remainder: `a = quotient*b + remainder`, remainder
 * taking the sign of `a` (toward-zero truncation, matching Rust `/` and `%`).
 * Input `{ a: String, b: String }` -> `{ quotient, remainder }`. Fails closed
 * (`Err`) when `b` is zero.
 */
export function exact_bigint_divmod(val: any): any;

/**
 * Factorial `n!` as an exact decimal string. Input `{ n: u32 }` ->
 * `{ result }`. Computed from the wasm-clean `BigInt` primitives (the same
 * `mul` loop the solver's `factorial_100_known_value` test uses), so e.g.
 * `n = 100` returns the full 158-digit value with no overflow.
 */
export function exact_bigint_factorial(val: any): any;

/**
 * Greatest common divisor `gcd(a, b)` (always non-negative; `gcd(0,0) = 0`).
 * Input `{ a: String, b: String }` -> `{ result }`.
 */
export function exact_bigint_gcd(val: any): any;

/**
 * Exact product `a * b`. Input `{ a: String, b: String }` -> `{ result }`.
 */
export function exact_bigint_mul(val: any): any;

/**
 * Exact integer power `base ^ exp`. Input `{ base: String, exp: u32 }` ->
 * `{ result }`. `base` is an arbitrary-precision decimal string; e.g.
 * `base = "2", exp = 100` returns `1267650600228229401496703205376`.
 */
export function exact_bigint_pow(val: any): any;

/**
 * Exact rational sum `a + b`, returned reduced and sign-normalised as `"p/q"`
 * (q > 0). Inputs are `"p/q"` strings (a bare `"p"` is read as `p/1`). Input
 * `{ a: String, b: String }` -> `{ result }`. E.g. `"1/3" + "1/6" = "1/2"`.
 */
export function exact_rational_add(val: any): any;

/**
 * Exact rational product `a * b`, returned reduced and sign-normalised as
 * `"p/q"` (q > 0). Inputs are `"p/q"` strings (a bare `"p"` is read as `p/1`).
 * Input `{ a: String, b: String }` -> `{ result }`. E.g. `"3/4" * "1/4" =
 * "3/16"`.
 */
export function exact_rational_mul(val: any): any;

/**
 * Executes `ntriples-query`.
 */
export function execute_ntriples_query(query: string, db_bytes: Uint8Array, max_results: number): string;

/**
 * WASM: exports a tensor buffer.
 */
export function export_tensor_buffer_wasm(json: string): any;

/**
 * WASM: exports a tensor slice.
 */
export function export_tensor_slice_wasm(max_nodes: number): any;

/**
 * Forward-chaining defeasible inference engine.
 * Input: `{ facts: ["bird", "penguin"], rules: [{ head: "flies", body: ["bird"], defeaters: ["penguin"] }, ...] }`
 * Output: `{ inferred: ["swims"] }`
 */
export function forward_chain_wasm(val: any): any;

/**
 * Fuzzy t-norm (Gödel min / Łukasiewicz / product).
 */
export function fuzzy_t_norm_wasm(val: any): any;

/**
 * Compute the 2-D convex hull of a point set.
 *
 * `points` is a flat `[x0, y0, x1, y1, ...]` array.
 * Returns `{ indices, vertex_count, hull_points }` where `hull_points`
 * is a flat `[x0, y0, ...]` array of hull vertices in order.
 *
 * Over the 5-point fixture `[[0,0],[1,0],[0.5,0.5],[1,1],[0,1]]` this
 * returns `indices = [0,1,3,4]`, `vertex_count = 4` — identical to the
 * native `execute_geometry_tool_json` test.
 */
export function geometry_convex_hull_2(val: any): any;

/**
 * Compute the Delaunay triangulation of a 2-D point set.
 */
export function geometry_delaunay_2(val: any): any;

/**
 * Execute any geometry tool via the JSON boundary — same function as
 * `execute_geometry_tool_json` on native. This is the full op surface
 * (`orientation_2`, `convex_hull_2`, `triangle_topology`, `mesh_topology`,
 * `delaunay_2`, `voronoi_2`, `nearest_site`).
 */
export function geometry_execute_json(args: string): string;

/**
 * Find the nearest site to a query point (brute-force).
 *
 * Returns the index of the nearest site, or -1 if the point set is empty.
 */
export function geometry_nearest_site(points: Float64Array, qx: number, qy: number): number;

/**
 * Robust 2-D orientation predicate.
 *
 * Returns `"clockwise"`, `"collinear"`, or `"counter_clockwise"` —
 * identical to the native `orientation_2` sign.
 */
export function geometry_orientation_2(ax: number, ay: number, bx: number, by: number, cx: number, cy: number): string;

/**
 * Numeric orientation sign (-1, 0, 1) for machine consumption.
 */
export function geometry_orientation_2_sign(ax: number, ay: number, bx: number, by: number, cx: number, cy: number): number;

/**
 * Compute the Voronoi diagram of a 2-D point set.
 */
export function geometry_voronoi_2(val: any): any;

/**
 * WASM: runs a GeoSPARQL op.
 */
export function geosparql_operation_wasm(json: string): any;

/**
 * Structured engine metadata for browser UIs and diagnostics.
 */
export function get_engine_info(): any;

/**
 * Returns the qualia-core-db crate version baked in at compile time (matches daemon `/health`).
 */
export function get_engine_version(): string;

/**
 * Machine-readable SHACL capability and constraint coverage manifest (QW-05).
 */
export function get_shacl_capability_manifest_wasm(): any;

/**
 * Poll WebGPU engine init stage text (same surface as the LLM package).
 * Gets `webgpu-init-status`.
 */
export function get_webgpu_init_status(): string;

/**
 * Fuzzy RDF graph similarity (Ma, Li & Ma) — degree-aware Jaccard and Dice over two
 * sets of weighted triples. Terms are interned term ids (non-negative integers);
 * degrees are membership values in `[0,1]`. Two empty graphs are defined as 1.0.
 *
 * Input `{ g1:[[s,p,o,degree],..], g2:[[s,p,o,degree],..] }` ->
 * `{ jaccard, dice }`.
 */
export function graph_fuzzy_similarity(val: any): any;

/**
 * Knowledge-graph link prediction: score a set of candidate tails for a fixed
 * (head, relation) under TransE / DistMult / ComplEx / RotatE and rank them by
 * plausibility (higher = better). Input
 * `{ model, head:[f64], relation:[f64], candidates:[[f64],…], p?, top_k? }` →
 * `{ model, rank, ranking:[{index, score}] }` sorted best-first.
 */
export function graph_kge_predict(val: any): any;

/**
 * Knowledge-graph embedding plausibility score for a single triple
 * `(head, relation, tail)` under one of the four embedding families. Higher = more
 * plausible (translational models return the negative distance). Vector layout by
 * model (rank `k`):
 * * `transe` / `distmult` — head, relation, tail are length `k`.
 * * `complex` — all three length `2k` (`[re(0..k), im(k..2k)]`).
 * * `rotate` — head/tail length `2k` (`[re, im]`); relation length `k` (phase angles).
 *
 * `k` is inferred from the vector lengths; mismatched lengths fail closed.
 *
 * Input `{ model, head:[f64], relation:[f64], tail:[f64], p? }` -> `{ score, model,
 * rank }`. `p` (1 or 2) is the TransE norm order (default 2); ignored by other models.
 */
export function graph_kge_score(val: any): any;

/**
 * Single-source single-target shortest path over a directed, non-negative weighted
 * graph (Dijkstra, the engine's exact reference). The distance comes straight from
 * `solvers::graph_opt::dijkstra`; the node sequence is reconstructed by backtracking
 * on that distance field (`dist[u] + w == dist[v]`), so the math stays owned by the
 * solver.
 *
 * Input `{ edges:[[u,v,w],..], source, target, n? }` ->
 * `{ distance, reachable, path:[node,..] }` (path empty and reachable=false when
 * `target` is unreachable; `distance` is then null).
 */
export function graph_shortest_path(val: any): any;

/**
 * Spreading activation (Kornai, *Vector Semantics*) — propagate activation from seed
 * concepts through directed weighted edges, decaying each hop and pruning below a
 * threshold. Returns per-node total activation and a top-k relevance ranking.
 *
 * Input `{ edges:[[u,v,w],..], seeds:[[node,activation],..], decay, threshold?,
 * max_hops?, top_k?, n? }` -> `{ activation:[f64;n], ranking:[node,..] }`.
 */
export function graph_spreading_activation(val: any): any;

/**
 * Construct the volumetric renderer on the shared WebGPU device (no canvas).
 */
export function init_offscreen_renderer(width: number, height: number, particle_cap: number): Promise<void>;

/**
 * Initializes `panic-hook`.
 */
export function init_panic_hook(): void;

/**
 * Create the process-wide WebGPU device used by graph accel, offscreen
 * rendering, and LLM decode. Idempotent.
 */
export function init_shared_webgpu(): Promise<void>;

/**
 * Intercepts heavy computational opcodes and constructs a WASM offload intent.
 */
export function intercept_computational_opcode(opcode: number, payload_size: number): WasmOffloadIntent | undefined;

/**
 * `WasmOffloadIntent::intercept_pharmacogenomics_intent`.
 */
export function intercept_pharmacogenomics_intent(smiles: string): WasmOffloadIntent;

/**
 * Check whether a SuperBlock is cached in the OPFS vault.
 * Returns `true` if the `.qblk` file exists, `false` otherwise.
 */
export function is_opfs_block_cached(block_index: number): Promise<boolean>;

/**
 * Return the pinned Qualia JSON-LD 1.1 context + SHA-256 digest (UE-012).
 *
 * Packages should embed `context` and record `digest` on receipts — do not
 * fetch remote `@context` URLs at admission time.
 */
export function jsonld_context_digest_wasm(): any;

/**
 * Hohfeld correlative position for a jural opcode.
 */
export function jural_correlative_wasm(val: any): any;

/**
 * Determinant of a square matrix via LU (partial pivoting).
 * Input `{ rows, cols, data }` (rows==cols) → `{ determinant }`.
 */
export function la_determinant_wasm(val: any): any;

/**
 * Symmetric eigendecomposition (cyclic Jacobi). Input `{ rows, cols, data }`
 * (square, symmetric) → `{ eigenvalues:[..], eigenvectors:{rows,cols,data} }`
 * where eigenvector `j` is column `j` of the row-major `eigenvectors` matrix.
 */
export function la_eigen_symmetric_wasm(val: any): any;

/**
 * General (non-symmetric) eigenvalues via the characteristic polynomial.
 * Input `{ rows, cols, data }` (square) → `{ eigenvalues:[{re,im}] }`.
 */
export function la_eigenvalues_wasm(val: any): any;

/**
 * `C = A · B`. Input `{ a:{rows,cols,data}, b:{rows,cols,data} }`,
 * output `{ rows, cols, data }`. Errors on a shape mismatch (`a.cols != b.rows`).
 */
export function la_matmul_wasm(val: any): any;

/**
 * All complex roots of a real polynomial (Durand–Kerner). Input
 * `{ coeffs:[cₙ,…,c₁,c₀] }` (descending) → `{ degree, roots:[{re,im}] }`.
 */
export function la_polynomial_roots_wasm(val: any): any;

/**
 * Solve `A · x = b` for a square `A` via LU. Input `{ a:{rows,cols,data}, b:[..] }`
 * (b length == a.rows) → `{ x:[..] }`. Errors if `A` is singular.
 */
export function la_solve_wasm(val: any): any;

/**
 * Thin SVD `A = U·Σ·Vᵀ`. Input `{ rows, cols, data }` →
 * `{ singular_values:[..], u:{rows,cols,data}, v:{rows,cols,data} }`
 * (`u` is m×n, `v` is n×n; singular vectors are columns; values descending).
 */
export function la_svd_wasm(val: any): any;

/**
 * Transpose. Input `{ rows, cols, data }` → output `{ rows:cols, cols:rows, data }`.
 */
export function la_transpose_wasm(val: any): any;

/**
 * Capability names available in this WASM build.
 */
export function list_capabilities_wasm(): any;

/**
 * Lists the entries (key, kind, offset, length) of an HMC bundle as a JS
 * array; errors when the bundle fails to parse.
 */
export function list_hmc_bundle_entries_wasm(bundle_bytes: Uint8Array): any;

/**
 * Names that are intentionally native-only (UE-035/044/045) — never stubbed in browser.
 */
export function list_native_only_capabilities_wasm(): any;

/**
 * Airy functions `Ai(x)` and `Bi(x)` (both, from one Maclaurin-series evaluation).
 * Input `{ x }` -> `{ ai, bi }`.
 */
export function num_airy_wasm(val: any): any;

/**
 * Euler's totient `phi(n)`, the Mobius `mu(n)`, divisor count `d(n)` and divisor sum
 * `sigma(n)` — the classic multiplicative arithmetic functions, all from the prime
 * factorization. Input `{ n }` -> `{ totient, mobius, divisor_count, divisor_sum }`.
 */
export function num_arithmetic_functions_wasm(val: any): any;

/**
 * Modified Bessel function of the first kind `I_n(x)`, integer order. Defined for all
 * real `x`. Input `{ n, x }` -> `{ value }`.
 */
export function num_bessel_i_wasm(val: any): any;

/**
 * Bessel function of the first kind `J_n(x)`, integer order (any sign), defined for all
 * real `x`. Input `{ n, x }` -> `{ value }`.
 */
export function num_bessel_j_wasm(val: any): any;

/**
 * Modified Bessel function of the second kind `K_n(x)`, integer order `n >= 0`. Requires
 * `x > 0`. Input `{ n, x }` -> `{ value }`; errors for `x <= 0`.
 */
export function num_bessel_k_wasm(val: any): any;

/**
 * Bessel function of the second kind `Y_n(x)`, integer order `n >= 0`. Requires `x > 0`
 * (singular at the origin) and `J_0(x) != 0`. Input `{ n, x }` -> `{ value }`; errors
 * for `x <= 0` or an ill-posed Wronskian solve.
 */
export function num_bessel_y_wasm(val: any): any;

/**
 * Binomial coefficient `C(n, k)` (exact integer at every step). Result is returned as a
 * decimal **string** since it may exceed `f64`/`u53` precision. Errors (fail closed) on
 * `u128` overflow. Input `{ n, k }` -> `{ value }` (value is a string).
 */
export function num_binomial_wasm(val: any): any;

/**
 * The `n`-th Catalan number, plus the Stirling numbers `S(n,k)` (second kind) and
 * `c(n,k)` (unsigned first kind). All exact integers as decimal **strings**; errors
 * (fail closed) on `u128` overflow. Input `{ n, k }` ->
 * `{ catalan, stirling_second, stirling_first }`.
 */
export function num_combinatorics_wasm(val: any): any;

/**
 * Natural cubic spline through `(xs, ys)` (xs strictly increasing), evaluated at each
 * query in `queries`. Errors on insufficient data, unsorted/duplicate nodes, or a
 * singular tridiagonal system. Input `{ xs:[..], ys:[..], queries:[..] }` ->
 * `{ values:[..] }`.
 */
export function num_cubic_spline_wasm(val: any): any;

/**
 * All positive divisors of `n`, ascending. Input `{ n }` -> `{ divisors:[..] }`.
 */
export function num_divisors_wasm(val: any): any;

/**
 * Factorial `n!` as an exact integer (decimal **string**; `f64` cannot hold it).
 * Errors (fail closed) for `n >= 35` (`35!` overflows `u128`).
 * Input `{ n }` -> `{ value }` (value is a string).
 */
export function num_factorial_wasm(val: any): any;

/**
 * Greatest common divisor and least common multiple of `a` and `b`.
 * Input `{ a, b }` -> `{ gcd, lcm }`.
 */
export function num_gcd_lcm_wasm(val: any): any;

/**
 * Deterministic Miller-Rabin primality test (exact for all `u64`).
 * Input `{ n }` -> `{ prime }`.
 */
export function num_is_prime_wasm(val: any): any;

/**
 * Evaluate the Lagrange interpolating polynomial through `(xs, ys)` at `x`. Errors on
 * empty/mismatched data or duplicate nodes. Input `{ xs:[..], ys:[..], x }` -> `{ value }`.
 */
export function num_lagrange_eval_wasm(val: any): any;

/**
 * Piecewise-linear interpolation of `(xs, ys)` (xs strictly increasing) at `x` (clamped
 * to the endpoints outside the range). Input `{ xs:[..], ys:[..], x }` -> `{ value }`.
 */
export function num_linear_interp_wasm(val: any): any;

/**
 * Minimize a built-in benchmark objective with the Nelder-Mead simplex method
 * (derivative-free, deterministic, zero-allocation `[f64; 4]` simplex).
 *
 * `objective` is one of `"sphere" | "rosenbrock" | "booth" | "matyas" | "sum_abs"`.
 * `start` is the initial 4-D point (missing components default to 0, extras ignored).
 * `max_iterations` (optional, default 1000) and `tolerance` (optional, default 1e-6)
 * configure the solver. Input
 * `{ objective, start:[..], max_iterations?, tolerance? }` ->
 * `{ best_point:[4], best_value, iterations, converged }`. Errors on an unknown objective.
 */
export function num_minimize_wasm(val: any): any;

/**
 * Modular multiplicative inverse: the `x` with `a*x ≡ 1 (mod m)`. Errors (fail closed)
 * when `gcd(a, m) != 1`. Input `{ a, m }` -> `{ inverse }`.
 */
export function num_mod_inverse_wasm(val: any): any;

/**
 * `(base^exp) mod modulus` by repeated squaring (overflow-safe via `u128`).
 * Input `{ base, exp, modulus }` -> `{ value }`.
 */
export function num_mod_pow_wasm(val: any): any;

/**
 * Newton divided-difference interpolation: build the coefficients from `(xs, ys)` and
 * evaluate the interpolant at `x`. Input `{ xs:[..], ys:[..], x }` ->
 * `{ value, coefficients:[..] }`.
 */
export function num_newton_eval_wasm(val: any): any;

/**
 * Smallest prime strictly greater than `n`. Input `{ n }` -> `{ next_prime }`.
 */
export function num_next_prime_wasm(val: any): any;

/**
 * Classical orthogonal polynomial `P_n(x)` by three-term recurrence. `kind` is one of
 * `"legendre" | "chebyshev_t" | "chebyshev_u" | "hermite" | "laguerre"`.
 * Input `{ kind, n, x }` -> `{ value }`; errors on an unknown kind.
 */
export function num_orthopoly_wasm(val: any): any;

/**
 * Number of integer partitions `p(n)` (ways to write `n` as an unordered sum of positive
 * integers). Input `{ n }` -> `{ value }`.
 */
export function num_partitions_wasm(val: any): any;

/**
 * Least-squares polynomial fit of degree `degree` to `(xs, ys)` (via the normal
 * equations). Returns coefficients in **ascending** order `[c0, c1, ..., c_degree]` (so
 * the polynomial is `sum c_k x^k`). Optionally evaluates the fit at each `queries` value.
 * Errors on too few points, `degree + 1 > n`, or a singular system.
 * Input `{ xs:[..], ys:[..], degree, queries?:[..] }` ->
 * `{ coefficients:[..], values:[..] }`.
 */
export function num_poly_fit_wasm(val: any): any;

/**
 * Prime factorization (trial division then Pollard's rho), correct across all `u64`.
 * Input `{ n }` -> `{ factors:[{ prime, exponent }] }`. Empty for `n < 2`.
 */
export function num_prime_factorize_wasm(val: any): any;

/**
 * Riemann zeta function `zeta(s)` for real `s > 1` (Euler-Maclaurin). Input `{ s }` ->
 * `{ value }`; errors for `s <= 1` (needs analytic continuation, out of this domain).
 */
export function num_zeta_wasm(val: any): any;

/**
 * Multiple OLS. Input `{ x:number[][], y:number[], fit_intercept?:bool }` →
 * coefficients, SE, t, p, R², adj-R², F, residuals, fitted, n, k.
 */
export function ols_multiple_wasm(val: any): any;

/**
 * Pack raw NQuin field bytes into a fully-structured SuperBlock with correct ECC parity.
 *
 * `raw_quin_bytes` must be `N × 48` bytes where each 48-byte chunk contains the
 * five semantic `u64` fields (40 bytes) followed by 8 placeholder bytes (ignored —
 * ECC is computed here). `N` must not exceed `QUINS_PER_BLOCK` (850).
 *
 * Returns exactly `BLOCK_MULTIPLIER_SIZE` (40 960) bytes, ready to write to OPFS.
 * This is the canonical packing path — **the JS ingest worker must call this**
 * instead of reimplementing the SuperBlock layout in JavaScript.
 */
export function pack_quins_into_superblock(seq_id: bigint, owner_did: bigint, raw_quin_bytes: Uint8Array): Uint8Array;

/**
 * Package exposure receipt: context + shapes + vibe AST digests (UE-053).
 */
export function package_exposure_manifest_wasm(shapes_json: string, vibe_program_cbor?: Uint8Array | null): any;

/**
 * WASM bridge: parse-cbor-ld.
 */
export function parse_cbor_ld_wasm(payload: Uint8Array): any;

/**
 * Parses CSV text per `CsvParseParams` field mappings into Quins via
 * `csv_parser::parse_csv_to_quins`, returning them as a JS value.
 */
export function parse_csv_wasm(val: any): any;

/**
 * Parses JSON records per a mapping profile (JSONPath-ish field → predicate)
 * into Quins, returned as a JS value.
 */
export function parse_json_mapping_wasm(val: any): any;

/**
 * Parses a JSON array of flat `{s,p,o}` triples and returns them as a JS
 * array of `{subject,predicate,object}` objects; `JsValue::NULL` on parse
 * failure.
 */
export function parse_json_wasm(payload: string): any;

/**
 * Parse JSON-LD 1.1 text into packed quins (Civics primary semantic format).
 *
 * Profile: `application/ld+json`. Context must be embedded/pinned by the caller;
 * this binding does not fetch remote contexts.
 */
export function parse_jsonld_wasm(payload: string): any;

/**
 * WASM bridge: parse-n3logic.
 */
export function parse_n3logic_wasm(payload: string): any;

/**
 * Parse an RDF document by Solid/LDP Content-Type (or Qualia format id).
 */
export function parse_rdf_document_wasm(content_type: string, payload: string): any;

/**
 * WASM bridge: parse-turtle.
 */
export function parse_turtle_wasm(payload: string): any;

/**
 * Parse and compile a yaml-ld-q42 document (workspace pages or HCF HypermediaDocument) into quins and lexicon.
 */
export function parse_yaml_ld_q42_wasm(source: string, namespace?: bigint | null, lamport?: bigint | null): any;

/**
 * WASM bridge: plan-device-storage.
 */
export function plan_device_storage_wasm(val: any): any;

/**
 * Page-side timeout. Stops a late surface from being adopted. If the canvas
 * was already claimed, [`portal_webgpu_canvas_claimed`] is true and the page
 * must replace that element before the proof tick.
 */
export function portal_abort_webgpu(): void;

/**
 * Live backend of the pending or last adopted `PortalGpu`.
 *
 * Reads `gpu_timing_adapter_info()`. Returns `"webgpu"` for
 * `Backend::BrowserWebGpu` / `Backend::Vulkan`, `"webgl2"` for `Backend::Gl`,
 * or `None` if no device is armed. Does not consult `navigator.gpu`.
 */
export function portal_gpu_backend(): string | undefined;

/**
 * Bind a hardware WebGL2 Anatomy renderer before `QualiaPortal` construction.
 * This is selected only after capability probing proves that WebGPU has no
 * usable adapter and WebGL2 context creation succeeds.
 */
export function portal_init_webgl2(canvas: HTMLCanvasElement): boolean;

/**
 * Create the WebGPU device + surface asynchronously and stash it for the render loop to adopt.
 * JS awaits this before constructing the portal and starting the render loop.
 * The canvas must still be context-free (no 2d context yet) so the WebGPU surface
 * can bind to it. Returns `true` if the GPU path is now armed; on `false`/throw the portal keeps
 * the canvas2d fallback. The armed backend is `portal_gpu_backend`, not this boolean.
 */
export function portal_init_webgpu(canvas: HTMLCanvasElement): Promise<boolean>;

/**
 * Create the portal GPU device + surface asynchronously with an explicit backend preference.
 *
 * When `prefer_webgl2` is `true`, forces `Backends::GL` (WebGL2) directly without attempting
 * `Backends::BROWSER_WEBGPU`, even on WebGPU-capable browsers. When `false`, behaves identically
 * to [`portal_init_webgpu`] (prefers WebGPU and retries WebGL2 once on failure).
 * The armed backend is reported by [`portal_gpu_backend`].
 */
export function portal_init_with_backend(canvas: HTMLCanvasElement, prefer_webgl2: boolean): Promise<boolean>;

/**
 * True once WebGPU has called `getContext("webgpu")` on the init canvas.
 * A 2d tick on that same element cannot paint; replace it.
 */
export function portal_webgpu_canvas_claimed(): boolean;

/**
 * WASM bridge: predict-receptor-binding.
 */
export function predict_receptor_binding_wasm(): number;

/**
 * Probe browser graphics APIs without claiming the page's presentation canvas.
 *
 * `recommended_backend` is a recommendation from API/adapter availability only;
 * actual initialization can still fail because of surface compatibility,
 * memory pressure, or device loss. `portal_init_webgpu` remains a boolean so
 * existing JS callers compile. The live backend receipt is `portal_gpu_backend`
 * after a successful init (pending or adopted `PortalGpu` adapter info).
 */
export function probe_portal_graphics(): Promise<any>;

/**
 * Performs topological pruning and validates meshes prior to physics offloading
 */
export function prune_and_validate_mesh(mesh_id: bigint): boolean;

/**
 * RDFC-1.0 graph hash — **honest fail-closed** until a conforming implementation ships (UE-013).
 *
 * Never returns a digest labelled as RDFC-1.0. Optionally includes a
 * `provisional_spo_sha256` under profile `qualia:provisional-spo-sha256-v1`
 * for scaffolding only.
 */
export function rdfc10_graph_hash_wasm(val: any): any;

/**
 * Reads entry `key` from an HMC bundle, verifying its checksum before
 * returning the raw bytes; errors on parse failure, missing key, or checksum
 * mismatch.
 */
export function read_hmc_bundle_entry_wasm(bundle_bytes: Uint8Array, key: string): Uint8Array;

/**
 * Read a cached SuperBlock from the OPFS vault.
 *
 * Returns the raw 40 960 bytes as `Uint8Array`, or `null` if the block has not
 * been written yet (cache miss). Callers should fall back to an HTTP Range
 * request (see the JS `VFS` class) on cache miss.
 */
export function read_opfs_block(block_index: number): Promise<any>;

/**
 * Select the next recovery backend using the shared VibeScript policy.
 */
export function recommend_graphics_recovery(webgpu_retry_allowed: boolean, webgl2_allowed: boolean): string;

/**
 * Resolves two conflicting NQuin entries using Last-Writer-Wins semantics.
 * The Lamport clock is encoded in the metadata field; on ties, higher object wins.
 */
export function resolve_lww_wasm(local_val: any, remote_val: any): any;

/**
 * Route contradictions into an isolated context (`route_paraconsistent`).
 */
export function route_paraconsistent_wasm(val: any): any;

/**
 * Runs `semantic-simulation`.
 */
export function run_semantic_simulation(val: any): any;

/**
 * WASM: samples browser telemetry.
 */
export function sample_browser_telemetry_wasm(): any;

/**
 * Bounded stride sample of packed 48-byte Quins. Browser graphs cannot mmap
 * `.q42` files; this is the WASM-safe equivalent of `mmap_sample_quins`.
 */
export function sample_packed_quins_wasm(db_bytes: Uint8Array, max_quins: number): Uint8Array;

/**
 * Serializes the given Quins to CSV text following the provided column
 * profile, returned as a JS string.
 */
export function serialize_csv_wasm(val: any): any;

/**
 * Continuous Mathematical Serialization into Float64Array
 */
export function serialize_float64_array(data: Float64Array): Float64Array;

/**
 * Packs an array of floats into a Uint8Array strictly typed buffer to avoid IEEE-754 truncation
 */
export function serialize_float_array(data: Float32Array): Uint8Array;

/**
 * Serializes the given Quins to a JSON payload following the provided
 * mapping profile, returned as a JS value.
 */
export function serialize_json_wasm(val: any): any;

/**
 * Serialize quins to RDF. `format` accepts Qualia ids (`turtle`, `jsonld`, `n3`)
 * or Solid MIME types (`text/turtle`, `application/ld+json`, `text/n3`).
 */
export function serialize_rdf_wasm(val: any): any;

/**
 * Simulates a GBM price path and returns the full series together with
 * min_price, max_price, and final_price.
 */
export function simulate_gbm_path_wasm(val: any): any;

/**
 * Negotiate Solid `Accept` → preferred RDF Content-Type.
 */
export function solid_negotiate_accept_wasm(accept: string): any;

/**
 * Solves dy/dt = -k·y via classical RK4, returning t_values, y_values, and final_y.
 */
export function solve_ode_exponential_decay_wasm(val: any): any;

/**
 * Bounded DPLL SAT solver.
 * Input: `{ clauses: [[1, 2, -3], [-1, 3], ...] }` (signed literal convention).
 * Output: `{ satisfiable: bool, assignment: { "1": true, "2": false, ... } }`
 */
export function solve_sat_wasm(val: any): any;

/**
 * WASM: encodes a spatial payload.
 */
export function spatial_encode_wasm(json: string): any;

/**
 * One-way ANOVA F-test for equality of `k` group means. Input
 * `{ groups:[[..],[..],..] }` (≥ 2 groups, each non-empty, total > k) →
 * `{ f_statistic, p_value, df_between, df_within, ss_between, ss_within,
 * ms_between, ms_within }`. Errors on degenerate input.
 */
export function stats_anova_wasm(val: any): any;

/**
 * Breusch–Pagan. `{ residuals, x:number[][] }` (x = original predictors).
 */
export function stats_breusch_pagan_wasm(val: any): any;

/**
 * Pearson χ² goodness-of-fit test, `Σ(Oᵢ−Eᵢ)²/Eᵢ`, dof = k−1. Input
 * `{ observed:[..], expected:[..] }` (equal length ≥ 2, all expected > 0) →
 * `{ statistic, p_value, dof }`. Errors on length mismatch, len < 2, or a
 * non-positive expected count.
 */
export function stats_chi_square_gof_wasm(val: any): any;

/**
 * χ² test of independence on an R×C contingency table of counts. Input
 * `{ table:[[..],[..],..] }` (≥ 2 rows, ≥ 2 cols, rectangular, grand total > 0) →
 * `{ statistic, p_value, dof }` with `dof = (R−1)(C−1)`. Errors on a ragged or
 * undersized table.
 */
export function stats_chi_square_independence_wasm(val: any): any;

/**
 * χ² (chi-squared) distribution pdf/cdf at `x` with `k` degrees of freedom, plus
 * the upper-tail p-value. Input `{ x:f64, k:f64, p?:f64 }` (`k` > 0, `x` ≥ 0) →
 * `{ pdf, cdf, upper_p, quantile }`. `quantile` is the inverse-cdf at `p` when
 * supplied (0<p<1), else `null`.
 */
export function stats_chi_squared_dist_wasm(val: any): any;

/**
 * Chow structural break. `{ x, y, break_index }`.
 */
export function stats_chow_test_wasm(val: any): any;

/**
 * Pearson, Spearman, and Kendall correlation of two equal-length series, plus the
 * two-sided p-value for the Pearson coefficient. Input `{ x:[..], y:[..] }` →
 * `{ pearson, spearman, kendall, pearson_p_value }`. Each coefficient is `null`
 * when undefined (lengths differ, or n < 2); `pearson_p_value` is `null` for n < 3.
 */
export function stats_correlation_wasm(val: any): any;

/**
 * Full descriptive summary of a sample. Input `{ data:[..], sample?:bool }`
 * (`sample` defaults to `true` → Bessel-corrected variance/std) →
 * `{ n, sum, mean, variance, std_dev, min, max, median, q1, q3, skewness, kurtosis }`.
 * `variance`/`std_dev` are `null` when n < 2 in sample mode (no residual dof);
 * `skewness`/`kurtosis` are excess-kurtosis (Fisher) conventions.
 */
export function stats_describe_wasm(val: any): any;

/**
 * Durbin–Watson. `{ residuals:[..] }` → `{ statistic, approx_p_value }`.
 */
export function stats_durbin_watson_wasm(val: any): any;

/**
 * Fisher–Snedecor F-distribution: pdf and cdf at x with (d1, d2) degrees of
 * freedom, plus the inverse-cdf quantile when an optional `p` is supplied.
 * Input `{ x, d1, d2, p? }` → `{ pdf, cdf, quantile? }`.
 */
export function stats_fisher_f_wasm(val: any): any;

/**
 * Friedman test for k treatments across n blocks (e.g. classifiers × datasets).
 * Input `{ blocks:[[m1,…,mk], …] }` (each block length k, higher = better) →
 * `{ chi_square, chi_p_value, df, iman_davenport_f, f_p_value }`.
 */
export function stats_friedman_wasm(val: any): any;

/**
 * Influence (leverage / Cook / studentized). `{ x, y }` — flags only, never drops.
 */
export function stats_influence_wasm(val: any): any;

/**
 * Jarque–Bera on a residual vector. `{ residuals:[..] }` → `{ statistic, p_value, skewness, excess_kurtosis }`.
 */
export function stats_jarque_bera_wasm(val: any): any;

/**
 * LDA. `{ x:number[][], y:number[] (int class labels) }` → classes + predictions.
 */
export function stats_lda_wasm(val: any): any;

/**
 * Simple (one-predictor) OLS linear regression of `y` on `x`. Input
 * `{ x:[..], y:[..] }` (equal length, n ≥ 3, x not constant) →
 * `{ slope, intercept, r_squared, residual_std_error, slope_std_error, slope_t,
 * slope_p_value, intercept_std_error, intercept_p_value, n }`. Errors on length
 * mismatch, n < 3, or zero-variance `x`.
 */
export function stats_linear_regression_wasm(val: any): any;

/**
 * Binary logit. `{ x:number[][], y:number[] (0/1), fit_intercept?:bool }`.
 */
export function stats_logit_wasm(val: any): any;

/**
 * Mahalanobis outliers. `{ x:number[][], alpha?:number }`.
 */
export function stats_mahalanobis_outliers_wasm(val: any): any;

/**
 * McNemar's test for two paired binary classifiers. Input `{ b, c }` — the
 * discordant counts (b = first right / second wrong, c = first wrong / second
 * right) — → `{ statistic, p_value, dof }`. Continuity-corrected χ², dof 1.
 */
export function stats_mcnemar_wasm(val: any): any;

/**
 * Normal (Gaussian) distribution pdf/cdf/quantile at one point. Input
 * `{ x:f64, mu?:f64, sigma?:f64, p?:f64 }` (`mu` defaults 0, `sigma` defaults 1,
 * must be > 0) → `{ pdf, cdf, quantile }`. `pdf`/`cdf` are evaluated at `x`;
 * `quantile` is `Φ⁻¹(p)` when `p` is supplied (0<p<1), else `null`.
 */
export function stats_normal_wasm(val: any): any;

/**
 * One-sample t-test of the sample mean against `mu`. Input `{ data:[..], mu:f64 }`
 * → `{ t_statistic, p_value, degrees_of_freedom, ci_lower, ci_upper }`
 * (95% CI around the sample mean, t critical value). Errors if n < 2.
 */
export function stats_one_sample_t_wasm(val: any): any;

/**
 * Univariate outlier screen. `{ data:[..] }` → mean/median + 2σ/3σ indices.
 */
export function stats_outlier_screen_univariate_wasm(val: any): any;

/**
 * Paired t-test (one-sample t-test of the paired differences against 0). Input
 * `{ a:[..], b:[..] }` (equal length) → `{ t_statistic, p_value,
 * degrees_of_freedom, ci_lower, ci_upper }`. Errors if lengths differ or n < 2.
 */
export function stats_paired_t_wasm(val: any): any;

/**
 * Linear-interpolated quantile (numpy "linear" / R type-7). Input
 * `{ data:[..], q:0.0..1.0 }` → `{ quantile }`. `q` is clamped to `[0,1]`.
 */
export function stats_quantile_wasm(val: any): any;

/**
 * Ramsey RESET. `{ x, y, power_max?:number }`.
 */
export function stats_ramsey_reset_wasm(val: any): any;

/**
 * Residual runs test. `{ residuals:[..] }`.
 */
export function stats_residual_runs_wasm(val: any): any;

/**
 * Residual symmetry. `{ residuals:[..] }`.
 */
export function stats_residual_symmetry_wasm(val: any): any;

/**
 * Spurious-regression guard. `{ y, x?:number[] }`.
 */
export function stats_spurious_guard_wasm(val: any): any;

/**
 * Backward stepwise (exploratory). `{ x, y, exit_alpha?, max_steps? }`.
 */
export function stats_stepwise_backward_wasm(val: any): any;

/**
 * Student's t-distribution pdf/cdf at `t` with `nu` degrees of freedom, plus the
 * two-sided p-value. Input `{ t:f64, nu:f64, p?:f64 }` (`nu` > 0) →
 * `{ pdf, cdf, two_sided_p, quantile }`. `quantile` is the inverse-cdf at `p`
 * when supplied (0<p<1), else `null`.
 */
export function stats_students_t_wasm(val: any): any;

/**
 * Two-sample t-test of `mean(a) − mean(b) = 0`. Input
 * `{ a:[..], b:[..], equal_var?:bool }` (`equal_var` defaults to `false` → the
 * Welch test; `true` → pooled Student) → `{ t_statistic, p_value,
 * degrees_of_freedom, mean_difference, ci_lower, ci_upper }`. Errors if either
 * sample has n < 2.
 */
export function stats_two_sample_t_wasm(val: any): any;

/**
 * VIF per predictor column. `{ x:number[][] }` → `{ vif:[..] }`.
 */
export function stats_vif_wasm(val: any): any;

/**
 * STIT: did agent bring about content?
 */
export function stit_brought_about_wasm(val: any): any;

/**
 * Series transform. `{ values, kind: "log"|"log1p"|"sqrt"|"square"|"reciprocal"|"exp" }`.
 */
export function transform_series_wasm(val: any): any;

/**
 * Look up a CODATA / SI-2019 physical constant by name, returning its value (in coherent
 * SI base units) and its physical dimension as the 7-vector.
 *
 * Input `{ name }` → `{ name, symbol, description, value, dimension:{..} }`.
 * Accepted names are those from `units_list_constants` (canonical name or symbol alias).
 */
export function units_constant(val: any): any;

/**
 * Convert a magnitude between two named units of the **same** physical dimension.
 * Affine (Celsius/Fahrenheit) and linear scales are both handled. Fails closed if the
 * units have different dimensions (e.g. `m` → `s`).
 *
 * Input `{ value, from, to }` → `{ value, from, to, dimension:{..} }`.
 */
export function units_convert(val: any): any;

/**
 * List every CODATA constant available to `units_constant`, with value, symbol,
 * description and dimension. Takes an empty object `{}`.
 * Input `{}` → `{ constants:[{name,symbol,description,value,dimension}] }`.
 */
export function units_list_constants(_val: any): any;

/**
 * List every unit the engine can convert between, with a human label and its dimension
 * 7-vector. Takes an empty object `{}`. Input `{}` → `{ units:[{symbol,label,dimension}] }`.
 */
export function units_list_units(_val: any): any;

/**
 * Multiply or divide two dimensioned quantities, composing their dimensions. Each
 * quantity is `{ value, unit }`; the unit string is resolved to its SI factor so the
 * result value is in coherent SI base units, and the result dimension is returned as the
 * 7-vector. `divide` fails closed on a zero divisor.
 *
 * Input `{ a:{value,unit}, b:{value,unit}, op:"multiply"|"divide" }`
 * → `{ value, dimension:{..} }`.
 */
export function units_quantity_op(val: any): any;

/**
 * WASM bridge: validate-fasta.
 */
export function validate_fasta_wasm(val: any): any;

/**
 * WASM bridge: validate-fhir-observation.
 */
export function validate_fhir_observation_wasm(val: any): any;

/**
 * WASM bridge: validate-shacl-constraint.
 */
export function validate_shacl_constraint_wasm(val: any): any;

/**
 * Validates raw packed 48-byte Quins against a list of JSON ShapeSpecs.
 */
export function validate_shacl_graph_wasm(db_bytes: Uint8Array, shapes_json: string): any;

/**
 * Full graph SHACL validation from N3/N-Triples data and JSON ShapeSpecs.
 * Returns the complete `ValidationReport` preserving conforms, focus node, path,
 * severity, and constraint component.
 */
export function validate_shacl_json_wasm(data_n3: string, shapes_json: string): any;

/**
 * Values abuse-check (agency.n3 G1/G1' personhood guard) — WASM surface for Civics.
 */
export function values_check_wasm(val: any): any;

/**
 * Consent non-coerced guard (`capacity::detect_duress` inverted).
 */
export function values_consent_non_coerced_wasm(val: any): any;

/**
 * Harm-below-ceiling guard (wasm-safe numeric; CAS marginal-harm stays native).
 */
export function values_harm_below_ceiling_wasm(val: any): any;

/**
 * WASM bridge: verify-backup-manifest.
 */
export function verify_backup_manifest_wasm(manifest: any, payload_sha256_hex: string): any;

/**
 * Verify a signed law package (JSON) against an Ed25519 public key.
 */
export function verify_law_package_wasm(json: string, public_key: Uint8Array): boolean;

/**
 * Multiple OLS + verification report with Civics calculation receipt.
 */
export function verify_regression_model_receipt_wasm(val: any): any;

/**
 * Full verification report + soft/hard flags. `{ x, y, alpha?, strict? }`.
 */
export function verify_regression_model_wasm(val: any): any;

/**
 * Validate ECC parity for every NQuin in a raw SuperBlock.
 *
 * Returns JSON: `{"valid":bool,"total":N,"bad":[indices...]}`
 * A non-empty `bad` array indicates sector corruption.
 */
export function verify_superblock_ecc(block_bytes: Uint8Array): string;

/**
 * WASM bridge: convex-hull-2d.
 */
export function wasm_convex_hull_2d(points_flat: Float64Array): Uint32Array;

/**
 * WASM bridge: delaunay-triangulation-2d.
 */
export function wasm_delaunay_triangulation_2d(points_flat: Float64Array): Uint32Array;

/**
 * Polls the local Webizen for pending agreements waiting for the user's signature.
 */
export function webizen_poll_agreements(): string;

/**
 * Proposes a new M:N Guardianship agreement to the local WebRTC mesh.
 */
export function webizen_propose_agreement(_nominated_guardians: Array<any>, principal: string, domain: string, threshold: number): bigint;

/**
 * Signs a pending agreement, advancing its state machine and triggering WebRTC peer sync.
 */
export function webizen_sign_agreement(_agreement_id: bigint, _private_key_mock: string): void;

/**
 * Write a SuperBlock to the OPFS vault at `block_index`.
 *
 * `block_bytes` must be exactly `BLOCK_MULTIPLIER_SIZE` (40 960) bytes — use
 * `pack_quins_into_superblock()` to produce correctly-structured blocks.
 *
 * File name: `block_XXXXXXXX.qblk` (zero-padded 8-digit decimal index).
 * Compatible with the naming convention used by the JS VFS class.
 */
export function write_opfs_block(block_index: number, block_bytes: Uint8Array): Promise<void>;

/**
 * Forward discrete Fourier transform `X[k] = Σ_n x[n] e^{-2πi kn/N}`
 * (un-normalized, forward sign convention). f64-exact CPU reference path.
 *
 * Input `{ data:[..] }` (real signal) OR `{ re:[..], im:[..] }` (complex signal).
 * Output `{ re:[..], im:[..], magnitude:[..], n }`.
 */
export function xform_dft(val: any): any;

/**
 * Inverse discrete Fourier transform `x[n] = (1/N) Σ_k X[k] e^{+2πi kn/N}`.
 * Round-trips `xform_dft` to ~1e-9.
 *
 * Input the spectrum as `{ re:[..], im:[..] }` (complex bins) OR `{ data:[..] }`
 * (real bins → imaginary parts taken as 0).
 * Output `{ re:[..], im:[..], magnitude:[..], n }` — the recovered samples.
 */
export function xform_idft(val: any): any;

/**
 * Numerical Laplace transform `L{f}(s) = ∫₀^∞ e^{-st} f(t) dt` by Simpson
 * quadrature, for a built-in time-function family (so a deterministic kernel
 * crosses the JS boundary instead of an arbitrary closure):
 * * `"one"`   → f(t)=1            (closed form 1/s)
 * * `"t"`     → f(t)=t            (1/s²)
 * * `"exp"`   → f(t)=e^{a·t}      (1/(s-a) for s>a)
 * * `"poly"`  → f(t)=tⁿ           (n!/s^{n+1}); supply `n`
 * * `"sin"`   → f(t)=sin(a·t)     (a/(s²+a²))
 * * `"cos"`   → f(t)=cos(a·t)     (s/(s²+a²))
 * `a` defaults to 1, `n` defaults to 1. Requires `s>0`, `t_max>0`, even `steps≥2`.
 *
 * Input `{ fn, s, t_max, steps, a?, n? }`. Output `{ value, s, t_max, steps }`.
 */
export function xform_laplace_numeric(val: any): any;

/**
 * Symbolic Laplace transform of a polynomial in `t` from the table the CAS can
 * represent: a sum of `coeff · t^power` terms (constants are `power = 0`).
 * Returns the resulting `Expr` in `s` as a pretty string and, when `s` is
 * supplied, its numeric value `L{f}(s)`. Fails closed (`NotTransformable`) on
 * anything outside constants / integer powers / their linear combinations.
 *
 * Input `{ terms:[{coeff, power}, ..], s? }`. Output `{ expr, value? }`.
 */
export function xform_laplace_table(val: any): any;

/**
 * Closed form of the geometric `aⁿ u[n]` Z-transform `X(z) = 1/(1 - a z^{-1})`
 * (valid for `|z| > |a|`). Fails closed where the denominator vanishes / at `z = 0`.
 *
 * Input `{ a, z_re, z_im }`. Output `{ re, im, magnitude }`.
 */
export function xform_z_geometric(val: any): any;

/**
 * Z-transform of a finite causal sequence evaluated at a complex point `z`:
 * `X(z) = Σ_{n=0}^{N-1} x[n] z^{-n}`. Fails closed at `z = 0`.
 *
 * Input `{ x:[..], z_re, z_im }`. Output `{ re, im, magnitude }`.
 */
export function xform_z_transform(val: any): any;

/**
 * Closed form of the unit-step `u[n]` Z-transform `X(z) = z/(z-1)`
 * (valid for `|z| > 1`). Fails closed at `z = 0` or `z = 1`.
 *
 * Input `{ z_re, z_im }`. Output `{ re, im, magnitude }`.
 */
export function xform_z_unit_step(val: any): any;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_federatednodemanager_free: (a: number, b: number) => void;
    readonly __wbg_get_wasmoffloadintent_opcode: (a: number) => number;
    readonly __wbg_get_wasmoffloadintent_payload_size: (a: number) => number;
    readonly __wbg_get_wasmoffloadintent_priority: (a: number) => number;
    readonly __wbg_qualiahud_free: (a: number, b: number) => void;
    readonly __wbg_qualiaportal_free: (a: number, b: number) => void;
    readonly __wbg_set_wasmoffloadintent_opcode: (a: number, b: number) => void;
    readonly __wbg_set_wasmoffloadintent_payload_size: (a: number, b: number) => void;
    readonly __wbg_set_wasmoffloadintent_priority: (a: number, b: number) => void;
    readonly __wbg_wasmoffloadintent_free: (a: number, b: number) => void;
    readonly __wbg_wasmq42session_free: (a: number, b: number) => void;
    readonly __wbg_wasmsimulationworld_free: (a: number, b: number) => void;
    readonly __wbg_webengine_free: (a: number, b: number) => void;
    readonly align_sequences_wasm: (a: any) => [number, number, number];
    readonly black_scholes_wasm: (a: any) => [number, number, number];
    readonly calculate_leontief_multipliers_wasm: (a: any) => [number, number, number];
    readonly calculate_welfare_metrics_wasm: (a: any) => [number, number, number];
    readonly cas_differentiate_wasm: (a: any) => [number, number, number];
    readonly cas_evaluate_wasm: (a: any) => [number, number, number];
    readonly cas_expand_wasm: (a: any) => [number, number, number];
    readonly cas_factor_wasm: (a: any) => [number, number, number];
    readonly cas_simplify_wasm: (a: any) => [number, number, number];
    readonly cas_solve_quadratic_wasm: (a: any) => [number, number, number];
    readonly causal_caused_wasm: (a: any) => [number, number, number];
    readonly check_drug_interactions_wasm: (a: any) => [number, number, number];
    readonly check_subsumption_wasm: (a: any) => [number, number, number];
    readonly compile_query_to_json: (a: number, b: number) => [number, number];
    readonly compile_shacl_turtle_wasm: (a: number, b: number) => [number, number, number];
    readonly compute_framingham_risk_wasm: (a: any) => [number, number, number];
    readonly compute_molecular_descriptors_wasm: (a: any) => [number, number, number];
    readonly compute_ols_diagnostics_wasm: (a: any) => [number, number, number];
    readonly compute_pid_step_wasm: (a: any) => [number, number, number];
    readonly compute_reaction_metrics_wasm: (a: any) => [number, number, number];
    readonly compute_thermochemistry_wasm: (a: any) => [number, number, number];
    readonly create_canvas: (a: number, b: number) => [number, number, number];
    readonly crypto_aead_decrypt: (a: any) => [number, number, number];
    readonly crypto_aead_encrypt: (a: any) => [number, number, number];
    readonly crypto_blake3: (a: any) => [number, number, number];
    readonly crypto_hkdf_sha256: (a: any) => [number, number, number];
    readonly crypto_sha256: (a: any) => [number, number, number];
    readonly crypto_sha3_256: (a: any) => [number, number, number];
    readonly crypto_sha512: (a: any) => [number, number, number];
    readonly design_dummies_wasm: (a: any) => [number, number, number];
    readonly design_encode_wasm: (a: number, b: number) => [number, number, number];
    readonly detect_functional_groups_wasm: (a: any) => [number, number, number];
    readonly device_storage_policy_wasm: () => [number, number, number];
    readonly enforce_rights_ontology: (a: bigint) => number;
    readonly entity_verify_10d_wasm: (a: number, b: number) => any;
    readonly entity_verify_bundle_wasm: (a: number, b: number) => any;
    readonly enumerate_stable_models_wasm: (a: any) => [number, number, number];
    readonly estimate_browser_storage: () => any;
    readonly evaluate_deontic_wasm: (a: any) => [number, number, number];
    readonly evaluate_epistemic_wasm: (a: any) => [number, number, number];
    readonly evaluate_inference_guard_wasm: (a: any) => [number, number, number];
    readonly evaluate_lipinski_wasm: (a: any) => [number, number, number];
    readonly evaluate_ltl_trace_wasm: (a: any) => [number, number, number];
    readonly exact_bigint_add: (a: any) => [number, number, number];
    readonly exact_bigint_divmod: (a: any) => [number, number, number];
    readonly exact_bigint_factorial: (a: any) => [number, number, number];
    readonly exact_bigint_gcd: (a: any) => [number, number, number];
    readonly exact_bigint_mul: (a: any) => [number, number, number];
    readonly exact_bigint_pow: (a: any) => [number, number, number];
    readonly exact_rational_add: (a: any) => [number, number, number];
    readonly exact_rational_mul: (a: any) => [number, number, number];
    readonly execute_ntriples_query: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly export_tensor_buffer_wasm: (a: number, b: number) => [number, number, number];
    readonly export_tensor_slice_wasm: (a: number) => [number, number, number];
    readonly federatednodemanager_discover_capabilities: (a: number) => number;
    readonly federatednodemanager_new: () => number;
    readonly federatednodemanager_offload_intent: (a: number, b: number) => [number, number, number, number];
    readonly forward_chain_wasm: (a: any) => [number, number, number];
    readonly fuzzy_t_norm_wasm: (a: any) => [number, number, number];
    readonly geometry_convex_hull_2: (a: any) => [number, number, number];
    readonly geometry_delaunay_2: (a: any) => [number, number, number];
    readonly geometry_execute_json: (a: number, b: number) => [number, number, number, number];
    readonly geometry_nearest_site: (a: number, b: number, c: number, d: number) => number;
    readonly geometry_orientation_2: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number];
    readonly geometry_orientation_2_sign: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly geometry_voronoi_2: (a: any) => [number, number, number];
    readonly geosparql_operation_wasm: (a: number, b: number) => [number, number, number];
    readonly get_engine_info: () => [number, number, number];
    readonly get_engine_version: () => [number, number];
    readonly get_shacl_capability_manifest_wasm: () => any;
    readonly get_webgpu_init_status: () => [number, number];
    readonly graph_fuzzy_similarity: (a: any) => [number, number, number];
    readonly graph_kge_predict: (a: any) => [number, number, number];
    readonly graph_kge_score: (a: any) => [number, number, number];
    readonly graph_shortest_path: (a: any) => [number, number, number];
    readonly graph_spreading_activation: (a: any) => [number, number, number];
    readonly init_offscreen_renderer: (a: number, b: number, c: number) => any;
    readonly init_panic_hook: () => void;
    readonly init_shared_webgpu: () => any;
    readonly intercept_computational_opcode: (a: number, b: number) => number;
    readonly intercept_pharmacogenomics_intent: (a: number, b: number) => number;
    readonly is_opfs_block_cached: (a: number) => any;
    readonly jsonld_context_digest_wasm: () => [number, number, number];
    readonly jural_correlative_wasm: (a: any) => [number, number, number];
    readonly la_determinant_wasm: (a: any) => [number, number, number];
    readonly la_eigen_symmetric_wasm: (a: any) => [number, number, number];
    readonly la_eigenvalues_wasm: (a: any) => [number, number, number];
    readonly la_matmul_wasm: (a: any) => [number, number, number];
    readonly la_polynomial_roots_wasm: (a: any) => [number, number, number];
    readonly la_solve_wasm: (a: any) => [number, number, number];
    readonly la_svd_wasm: (a: any) => [number, number, number];
    readonly la_transpose_wasm: (a: any) => [number, number, number];
    readonly list_capabilities_wasm: () => [number, number, number];
    readonly list_hmc_bundle_entries_wasm: (a: number, b: number) => [number, number, number];
    readonly list_native_only_capabilities_wasm: () => [number, number, number];
    readonly num_airy_wasm: (a: any) => [number, number, number];
    readonly num_arithmetic_functions_wasm: (a: any) => [number, number, number];
    readonly num_bessel_i_wasm: (a: any) => [number, number, number];
    readonly num_bessel_j_wasm: (a: any) => [number, number, number];
    readonly num_bessel_k_wasm: (a: any) => [number, number, number];
    readonly num_bessel_y_wasm: (a: any) => [number, number, number];
    readonly num_binomial_wasm: (a: any) => [number, number, number];
    readonly num_combinatorics_wasm: (a: any) => [number, number, number];
    readonly num_cubic_spline_wasm: (a: any) => [number, number, number];
    readonly num_divisors_wasm: (a: any) => [number, number, number];
    readonly num_factorial_wasm: (a: any) => [number, number, number];
    readonly num_gcd_lcm_wasm: (a: any) => [number, number, number];
    readonly num_is_prime_wasm: (a: any) => [number, number, number];
    readonly num_lagrange_eval_wasm: (a: any) => [number, number, number];
    readonly num_linear_interp_wasm: (a: any) => [number, number, number];
    readonly num_minimize_wasm: (a: any) => [number, number, number];
    readonly num_mod_inverse_wasm: (a: any) => [number, number, number];
    readonly num_mod_pow_wasm: (a: any) => [number, number, number];
    readonly num_newton_eval_wasm: (a: any) => [number, number, number];
    readonly num_next_prime_wasm: (a: any) => [number, number, number];
    readonly num_orthopoly_wasm: (a: any) => [number, number, number];
    readonly num_partitions_wasm: (a: any) => [number, number, number];
    readonly num_poly_fit_wasm: (a: any) => [number, number, number];
    readonly num_prime_factorize_wasm: (a: any) => [number, number, number];
    readonly num_zeta_wasm: (a: any) => [number, number, number];
    readonly ols_multiple_wasm: (a: any) => [number, number, number];
    readonly pack_quins_into_superblock: (a: bigint, b: bigint, c: number, d: number) => [number, number, number];
    readonly package_exposure_manifest_wasm: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly parse_cbor_ld_wasm: (a: number, b: number) => any;
    readonly parse_csv_wasm: (a: any) => [number, number, number];
    readonly parse_json_mapping_wasm: (a: any) => [number, number, number];
    readonly parse_json_wasm: (a: number, b: number) => any;
    readonly parse_jsonld_wasm: (a: number, b: number) => [number, number, number];
    readonly parse_n3logic_wasm: (a: number, b: number) => any;
    readonly parse_rdf_document_wasm: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly parse_turtle_wasm: (a: number, b: number) => any;
    readonly parse_yaml_ld_q42_wasm: (a: number, b: number, c: number, d: bigint, e: number, f: bigint) => [number, number, number];
    readonly plan_device_storage_wasm: (a: any) => [number, number, number];
    readonly portal_abort_webgpu: () => void;
    readonly portal_gpu_backend: () => [number, number];
    readonly portal_init_webgl2: (a: any) => [number, number, number];
    readonly portal_init_webgpu: (a: any) => any;
    readonly portal_init_with_backend: (a: any, b: number) => any;
    readonly portal_webgpu_canvas_claimed: () => number;
    readonly predict_receptor_binding_wasm: () => number;
    readonly probe_portal_graphics: () => any;
    readonly prune_and_validate_mesh: (a: bigint) => number;
    readonly qualiahud_focus_next: (a: number, b: number) => [number, number];
    readonly qualiahud_focused_action: (a: number) => [number, number];
    readonly qualiahud_hit_test: (a: number, b: number, c: number) => [number, number];
    readonly qualiahud_layout_items_flex: (a: number, b: number, c: number) => void;
    readonly qualiahud_new: (a: any) => [number, number, number];
    readonly qualiahud_paint: (a: number) => void;
    readonly qualiahud_set_camera_near_plane: (a: number, b: number) => [number, number];
    readonly qualiahud_set_camera_target: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly qualiahud_set_document_cbor_ld: (a: number, b: number, c: number) => [number, number];
    readonly qualiahud_set_document_json: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_acoustic_enabled: (a: number) => number;
    readonly qualiaportal_acoustic_sab_byte_length: (a: number) => number;
    readonly qualiaportal_acoustic_uniform_bytes: (a: number) => [number, number, number];
    readonly qualiaportal_acoustic_uniform_float_count: (a: number) => number;
    readonly qualiaportal_acoustic_uniform_floats: (a: number) => [number, number, number];
    readonly qualiaportal_ambient_intensity: (a: number) => number;
    readonly qualiaportal_animate_artefact: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly qualiaportal_animation_snapshot_json: (a: number) => [number, number, number, number];
    readonly qualiaportal_artefact_refused: (a: number) => number;
    readonly qualiaportal_bind_hmc_aeroelastic_wind: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_dca_chain: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number) => [number, number, number];
    readonly qualiaportal_bind_hmc_femc_macro: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number) => [number, number];
    readonly qualiaportal_bind_hmc_femc_motion: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_hydraulic_motion: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number, n: number, o: number, p: number, q: number) => [number, number, number];
    readonly qualiaportal_bind_hmc_marine_vehicle: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_semantic_feedback: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number];
    readonly qualiaportal_bind_hmc_semantic_macro: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number) => [number, number, number];
    readonly qualiaportal_bind_hmc_semantic_rule_macro: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number, m: number) => [number, number, number];
    readonly qualiaportal_body_render_receipt: (a: number) => [number, number, number];
    readonly qualiaportal_budget_collapses_3d: (a: number, b: number) => number;
    readonly qualiaportal_camera_pitch: (a: number) => number;
    readonly qualiaportal_camera_target_x: (a: number) => number;
    readonly qualiaportal_camera_target_y: (a: number) => number;
    readonly qualiaportal_camera_target_z: (a: number) => number;
    readonly qualiaportal_camera_yaw: (a: number) => number;
    readonly qualiaportal_camera_zoom: (a: number) => number;
    readonly qualiaportal_clear_emf: (a: number) => [number, number];
    readonly qualiaportal_clear_hmc_semantic_motion: (a: number) => [number, number];
    readonly qualiaportal_clear_qac: (a: number) => void;
    readonly qualiaportal_clear_scene_activities: (a: number, b: bigint) => [number, number];
    readonly qualiaportal_collapse_node_q: (a: number, b: number) => [number, number];
    readonly qualiaportal_compact_mesh_instance_records: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any) => [number, number, number];
    readonly qualiaportal_complete_graphics_recovery: (a: number, b: number, c: number) => void;
    readonly qualiaportal_control_pending: (a: number) => number;
    readonly qualiaportal_create_acoustic_sab: (a: number) => [number, number, number];
    readonly qualiaportal_cull_mesh_instance_indices: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: any) => [number, number, number];
    readonly qualiaportal_debug_scene_snapshot: (a: number) => [number, number, number];
    readonly qualiaportal_demo_artefact_refusal: (a: number) => void;
    readonly qualiaportal_drain_control_commands: (a: number, b: number) => number;
    readonly qualiaportal_drain_sonic_tokens: (a: number, b: number) => [number, number, number];
    readonly qualiaportal_emf_display_state: (a: number) => number;
    readonly qualiaportal_encode_geometry: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_epistemic_q: (a: number) => number;
    readonly qualiaportal_etalon_session_generation: (a: number) => number;
    readonly qualiaportal_etalon_transport_mode: (a: number) => [number, number];
    readonly qualiaportal_etalon_worker_state: (a: number) => number;
    readonly qualiaportal_exposure_compensation: (a: number) => number;
    readonly qualiaportal_exposure_transform_available: (a: number) => number;
    readonly qualiaportal_gpu_pass_timings: (a: number) => [number, number, number];
    readonly qualiaportal_graphics_recovery_canvas_only: (a: number) => number;
    readonly qualiaportal_graphics_recovery_requested: (a: number) => number;
    readonly qualiaportal_hdr_exposure_available: (a: number) => number;
    readonly qualiaportal_hdr_exposure_compensation: (a: number) => number;
    readonly qualiaportal_hdr_scene_available: (a: number) => number;
    readonly qualiaportal_hmc_dca_pair_residuals: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_dca_state: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_femc_frame: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_hydraulic_edges: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_hydraulic_pressures: (a: number) => [number, number, number, number];
    readonly qualiaportal_hmc_marine_state: (a: number) => [number, number, number, number];
    readonly qualiaportal_holograph_label_overlays: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_inspect_emf: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_inspect_qac: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_invalidate_temporal_history: (a: number) => void;
    readonly qualiaportal_last_parsed: (a: number) => any;
    readonly qualiaportal_load_10d: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly qualiaportal_load_10d_colored: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly qualiaportal_load_assets_colored: (a: number, b: any) => [number, number, number];
    readonly qualiaportal_load_body_from_qualia_bundle: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_body_from_qualia_bundle_mixed: (a: number, b: number, c: number, d: any, e: any) => [number, number, number];
    readonly qualiaportal_load_body_organs_colored: (a: number, b: any) => [number, number, number];
    readonly qualiaportal_load_emf: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_emf_selected: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly qualiaportal_load_hmc_mesh: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_load_hmc_section_cutaway: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number) => [number, number, number];
    readonly qualiaportal_load_json_scene: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_q42: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_load_qac: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly qualiaportal_load_rdf_graph: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_load_rdf_graph_text: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_load_rdf_graph_vibe: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly qualiaportal_load_scene_assets: (a: number, b: any) => [number, number, number];
    readonly qualiaportal_load_texture_encoded: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number, number];
    readonly qualiaportal_mesh_instance_record_stride: (a: number) => number;
    readonly qualiaportal_mesh_instance_record_version: (a: number) => number;
    readonly qualiaportal_mount_qapp: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_navigate_to_node: (a: number, b: number) => [number, number];
    readonly qualiaportal_new: (a: any) => [number, number, number];
    readonly qualiaportal_new_qac_reader: () => number;
    readonly qualiaportal_observe_node_at: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_operational_mode: (a: number) => number;
    readonly qualiaportal_pack_manifest: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_pack_mesh_instance_records: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: any) => [number, number, number];
    readonly qualiaportal_pick_holograph_at: (a: number, b: number, c: number, d: number, e: number) => number;
    readonly qualiaportal_poll_selected_node: (a: number) => number;
    readonly qualiaportal_present_scene_activity: (a: number, b: bigint, c: bigint, d: bigint, e: bigint, f: number, g: number) => [number, number, number];
    readonly qualiaportal_project_resident_plane2d: (a: number, b: number) => [number, number];
    readonly qualiaportal_publish_acoustic_sab: (a: number, b: any) => [number, number];
    readonly qualiaportal_push_control_command: (a: number, b: bigint) => number;
    readonly qualiaportal_push_sonic_token_raw: (a: number, b: bigint) => number;
    readonly qualiaportal_qac_window: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_render_emf_preview: (a: number, b: number) => [number, number, number];
    readonly qualiaportal_render_emf_preview_with_mode: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_resize: (a: number, b: any, c: number, d: number) => [number, number];
    readonly qualiaportal_restore_animation_snapshot_json: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_sample_telemetry: (a: number) => [number, number, number];
    readonly qualiaportal_scene_animation_receipt: (a: number) => [number, number, number];
    readonly qualiaportal_scene_render_receipt: (a: number) => [number, number, number];
    readonly qualiaportal_screen_space_ao_available: (a: number) => number;
    readonly qualiaportal_screen_space_ao_enabled: (a: number) => number;
    readonly qualiaportal_screen_space_ao_height: (a: number) => number;
    readonly qualiaportal_screen_space_ao_width: (a: number) => number;
    readonly qualiaportal_section_iri_for_pick: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly qualiaportal_section_picks_for_iri: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_seek_scene_animation: (a: number, b: number) => [number, number];
    readonly qualiaportal_select_holograph_index: (a: number, b: number) => void;
    readonly qualiaportal_select_node_at: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly qualiaportal_select_scene_animation_clip: (a: number, b: bigint, c: bigint, d: number) => [number, number, number];
    readonly qualiaportal_select_section_at: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly qualiaportal_selected_node_index: (a: number) => number;
    readonly qualiaportal_selected_section_pick_iri: (a: number) => [number, number];
    readonly qualiaportal_selected_semantic_id: (a: number) => [number, number];
    readonly qualiaportal_selected_semantic_pick: (a: number) => [number, number, number];
    readonly qualiaportal_set_acoustic_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_ambient_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_animation_reduced_motion: (a: number, b: number) => void;
    readonly qualiaportal_set_auto_temporal_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_body_fit_json: (a: number, b: number, c: number) => void;
    readonly qualiaportal_set_camera: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_camera_near_plane: (a: number, b: number) => [number, number];
    readonly qualiaportal_set_camera_pan: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_camera_target: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly qualiaportal_set_clear_color: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly qualiaportal_set_display_mode: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_environment_probe_data: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_set_exposure_compensation: (a: number, b: number) => number;
    readonly qualiaportal_set_gpu_pass_timing_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_hdr_exposure_compensation: (a: number, b: number) => number;
    readonly qualiaportal_set_hmc_dca_target: (a: number, b: number, c: number, d: number) => [number, number];
    readonly qualiaportal_set_hmc_dca_target_pair: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_hmc_femc_activation: (a: number, b: number) => [number, number];
    readonly qualiaportal_set_hmc_hydraulic_sources: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_hmc_marine_control: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_hmc_semantic_feedback_goal: (a: number, b: number) => [number, number];
    readonly qualiaportal_set_lighting: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly qualiaportal_set_mesh_instance_groups: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
    readonly qualiaportal_set_mesh_instances: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly qualiaportal_set_preserve_authored_frame: (a: number, b: number) => void;
    readonly qualiaportal_set_screen_space_ao: (a: number, b: number, c: number, d: number) => void;
    readonly qualiaportal_set_screen_space_ao_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_screen_space_ao_sample_count: (a: number, b: number) => void;
    readonly qualiaportal_set_section_plane: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number];
    readonly qualiaportal_set_shadows_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_sky_preset: (a: number, b: number) => void;
    readonly qualiaportal_set_standpoint: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly qualiaportal_set_telemetry: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_set_temporal_slice: (a: number, b: number, c: number) => void;
    readonly qualiaportal_set_tensor_projection_enabled: (a: number, b: number) => void;
    readonly qualiaportal_set_water_geometry: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_set_water_surface: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly qualiaportal_set_white_balance: (a: number, b: number, c: number) => number;
    readonly qualiaportal_shadows_available: (a: number) => number;
    readonly qualiaportal_sonic_token_pending: (a: number) => number;
    readonly qualiaportal_spatial_encode: (a: number, b: number, c: number) => [number, number, number];
    readonly qualiaportal_standpoint_class: (a: number) => number;
    readonly qualiaportal_stop_artefact_animation: (a: number) => void;
    readonly qualiaportal_sun_intensity: (a: number) => number;
    readonly qualiaportal_t_slice: (a: number) => number;
    readonly qualiaportal_t_window: (a: number) => number;
    readonly qualiaportal_temporal_graphics_receipt: (a: number) => any;
    readonly qualiaportal_tick: (a: number, b: any, c: number) => [number, number];
    readonly qualiaportal_tier: (a: number) => number;
    readonly qualiaportal_upload_mesh_asset: (a: number, b: number, c: number, d: number, e: number) => [number, number, number];
    readonly qualiaportal_upload_tensor_buffer: (a: number, b: number, c: number) => [number, number];
    readonly qualiaportal_white_balance: (a: number) => [number, number];
    readonly qualiaportal_write_part_vertices: (a: number, b: number, c: number, d: number) => void;
    readonly rdfc10_graph_hash_wasm: (a: any) => [number, number, number];
    readonly read_hmc_bundle_entry_wasm: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly read_opfs_block: (a: number) => any;
    readonly recommend_graphics_recovery: (a: number, b: number) => [number, number];
    readonly resolve_lww_wasm: (a: any, b: any) => [number, number, number];
    readonly route_paraconsistent_wasm: (a: any) => [number, number, number];
    readonly run_semantic_simulation: (a: any) => [number, number, number];
    readonly sample_browser_telemetry_wasm: () => [number, number, number];
    readonly sample_packed_quins_wasm: (a: number, b: number, c: number) => [number, number, number, number];
    readonly serialize_csv_wasm: (a: any) => [number, number, number];
    readonly serialize_float64_array: (a: number, b: number) => any;
    readonly serialize_float_array: (a: number, b: number) => any;
    readonly serialize_json_wasm: (a: any) => [number, number, number];
    readonly serialize_rdf_wasm: (a: any) => [number, number, number];
    readonly simulate_gbm_path_wasm: (a: any) => [number, number, number];
    readonly solid_negotiate_accept_wasm: (a: number, b: number) => [number, number, number];
    readonly solve_ode_exponential_decay_wasm: (a: any) => [number, number, number];
    readonly solve_sat_wasm: (a: any) => [number, number, number];
    readonly spatial_encode_wasm: (a: number, b: number) => [number, number, number];
    readonly stats_anova_wasm: (a: any) => [number, number, number];
    readonly stats_breusch_pagan_wasm: (a: any) => [number, number, number];
    readonly stats_chi_square_gof_wasm: (a: any) => [number, number, number];
    readonly stats_chi_square_independence_wasm: (a: any) => [number, number, number];
    readonly stats_chi_squared_dist_wasm: (a: any) => [number, number, number];
    readonly stats_chow_test_wasm: (a: any) => [number, number, number];
    readonly stats_correlation_wasm: (a: any) => [number, number, number];
    readonly stats_describe_wasm: (a: any) => [number, number, number];
    readonly stats_durbin_watson_wasm: (a: any) => [number, number, number];
    readonly stats_fisher_f_wasm: (a: any) => [number, number, number];
    readonly stats_friedman_wasm: (a: any) => [number, number, number];
    readonly stats_influence_wasm: (a: any) => [number, number, number];
    readonly stats_jarque_bera_wasm: (a: any) => [number, number, number];
    readonly stats_lda_wasm: (a: any) => [number, number, number];
    readonly stats_linear_regression_wasm: (a: any) => [number, number, number];
    readonly stats_logit_wasm: (a: any) => [number, number, number];
    readonly stats_mahalanobis_outliers_wasm: (a: any) => [number, number, number];
    readonly stats_mcnemar_wasm: (a: any) => [number, number, number];
    readonly stats_normal_wasm: (a: any) => [number, number, number];
    readonly stats_one_sample_t_wasm: (a: any) => [number, number, number];
    readonly stats_outlier_screen_univariate_wasm: (a: any) => [number, number, number];
    readonly stats_paired_t_wasm: (a: any) => [number, number, number];
    readonly stats_quantile_wasm: (a: any) => [number, number, number];
    readonly stats_ramsey_reset_wasm: (a: any) => [number, number, number];
    readonly stats_residual_runs_wasm: (a: any) => [number, number, number];
    readonly stats_residual_symmetry_wasm: (a: any) => [number, number, number];
    readonly stats_spurious_guard_wasm: (a: any) => [number, number, number];
    readonly stats_stepwise_backward_wasm: (a: any) => [number, number, number];
    readonly stats_students_t_wasm: (a: any) => [number, number, number];
    readonly stats_two_sample_t_wasm: (a: any) => [number, number, number];
    readonly stats_vif_wasm: (a: any) => [number, number, number];
    readonly stit_brought_about_wasm: (a: any) => [number, number, number];
    readonly transform_series_wasm: (a: any) => [number, number, number];
    readonly units_constant: (a: any) => [number, number, number];
    readonly units_convert: (a: any) => [number, number, number];
    readonly units_list_constants: (a: any) => [number, number, number];
    readonly units_list_units: (a: any) => [number, number, number];
    readonly units_quantity_op: (a: any) => [number, number, number];
    readonly validate_fasta_wasm: (a: any) => [number, number, number];
    readonly validate_fhir_observation_wasm: (a: any) => [number, number, number];
    readonly validate_shacl_constraint_wasm: (a: any) => [number, number, number];
    readonly validate_shacl_graph_wasm: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly validate_shacl_json_wasm: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly values_check_wasm: (a: any) => [number, number, number];
    readonly values_consent_non_coerced_wasm: (a: any) => [number, number, number];
    readonly values_harm_below_ceiling_wasm: (a: any) => [number, number, number];
    readonly verify_backup_manifest_wasm: (a: any, b: number, c: number) => [number, number, number];
    readonly verify_law_package_wasm: (a: number, b: number, c: number, d: number) => number;
    readonly verify_regression_model_receipt_wasm: (a: any) => [number, number, number];
    readonly verify_regression_model_wasm: (a: any) => [number, number, number];
    readonly verify_superblock_ecc: (a: number, b: number) => [number, number];
    readonly wasm_convex_hull_2d: (a: number, b: number) => [number, number, number];
    readonly wasm_delaunay_triangulation_2d: (a: number, b: number) => [number, number, number];
    readonly wasmoffloadintent_new: (a: number, b: number, c: number) => number;
    readonly wasmoffloadintent_with_string_payload: (a: number, b: number, c: number, d: number) => number;
    readonly wasmq42session_active_quin_count: (a: number) => number;
    readonly wasmq42session_advance_tick: (a: number, b: bigint) => void;
    readonly wasmq42session_commit_transaction: (a: number, b: bigint, c: bigint) => [number, number, number];
    readonly wasmq42session_current_tick: (a: number) => bigint;
    readonly wasmq42session_export_active_quins_bytes: (a: number) => [number, number];
    readonly wasmq42session_export_journal_bytes: (a: number) => [number, number];
    readonly wasmq42session_load_from_bytes: (a: number, b: number, c: number, d: number) => [number, number, number];
    readonly wasmq42session_new: (a: bigint, b: number, c: number) => [number, number, number];
    readonly wasmq42session_query_has_quin: (a: number, b: bigint, c: bigint, d: bigint) => number;
    readonly wasmq42session_query_object_for_predicate: (a: number, b: bigint, c: bigint) => [number, bigint];
    readonly wasmq42session_rewind_to_tick: (a: number, b: number, c: number, d: bigint) => [number, number];
    readonly wasmq42session_rollback_staged: (a: number) => void;
    readonly wasmq42session_stage_add_quin: (a: number, b: bigint, c: bigint, d: bigint, e: bigint, f: bigint) => void;
    readonly wasmq42session_stage_remove_quin: (a: number, b: bigint, c: bigint, d: bigint, e: bigint, f: bigint) => void;
    readonly wasmsimulationworld_compute_group_formation: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number];
    readonly wasmsimulationworld_compute_state_hash: (a: number) => bigint;
    readonly wasmsimulationworld_current_tick: (a: number) => bigint;
    readonly wasmsimulationworld_find_path_grid: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => [number, number];
    readonly wasmsimulationworld_get_agent_pos_x_mm: (a: number, b: bigint) => [number, bigint];
    readonly wasmsimulationworld_get_agent_pos_y_mm: (a: number, b: bigint) => [number, bigint];
    readonly wasmsimulationworld_new: (a: bigint) => number;
    readonly wasmsimulationworld_query_agents_in_bounds: (a: number, b: bigint, c: bigint, d: bigint, e: bigint) => [number, number];
    readonly wasmsimulationworld_register_agent: (a: number, b: bigint, c: bigint, d: bigint) => number;
    readonly wasmsimulationworld_step_tick: (a: number) => number;
    readonly wasmsimulationworld_submit_command: (a: number, b: bigint, c: number, d: bigint, e: number, f: bigint, g: bigint, h: bigint) => [number, number];
    readonly webengine_last_parsed: (a: number) => any;
    readonly webengine_load_json_scene: (a: number, b: number, c: number) => [number, number, number];
    readonly webengine_load_q42: (a: number, b: number, c: number) => [number, number, number];
    readonly webengine_mount_qapp: (a: number, b: number, c: number) => [number, number];
    readonly webengine_new: () => [number, number, number];
    readonly webengine_render_to_canvas: (a: number) => [number, number];
    readonly webizen_poll_agreements: () => [number, number];
    readonly webizen_propose_agreement: (a: any, b: number, c: number, d: number, e: number, f: number) => bigint;
    readonly webizen_sign_agreement: (a: bigint, b: number, c: number) => void;
    readonly write_opfs_block: (a: number, b: number, c: number) => any;
    readonly xform_dft: (a: any) => [number, number, number];
    readonly xform_idft: (a: any) => [number, number, number];
    readonly xform_laplace_numeric: (a: any) => [number, number, number];
    readonly xform_laplace_table: (a: any) => [number, number, number];
    readonly xform_z_geometric: (a: any) => [number, number, number];
    readonly xform_z_transform: (a: any) => [number, number, number];
    readonly xform_z_unit_step: (a: any) => [number, number, number];
    readonly wasm_bindgen_169716e839161e07___convert__closures_____invoke___js_sys_39ec4474943eca9c___Function_fn_wasm_bindgen_169716e839161e07___JsValue_____wasm_bindgen_169716e839161e07___sys__Undefined___js_sys_39ec4474943eca9c___Function_fn_wasm_bindgen_169716e839161e07___JsValue_____wasm_bindgen_169716e839161e07___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_169716e839161e07___convert__closures_____invoke___wasm_bindgen_169716e839161e07___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_169716e839161e07___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_169716e839161e07___convert__closures_____invoke___wasm_bindgen_169716e839161e07___sys__JsNullable_etalon_b47c1b6aa74a37d3___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_169716e839161e07___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_169716e839161e07___convert__closures_____invoke___wasm_bindgen_169716e839161e07___sys__JsNullable_etalon_b47c1b6aa74a37d3___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_169716e839161e07___JsError___true__454: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_169716e839161e07___convert__closures_____invoke___wasm_bindgen_169716e839161e07___sys__JsNullable_etalon_b47c1b6aa74a37d3___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_169716e839161e07___JsError___true__455: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_169716e839161e07___convert__closures_____invoke___etalon_b47c1b6aa74a37d3___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_169716e839161e07___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __externref_drop_slice: (a: number, b: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
