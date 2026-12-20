# Aether Native GUI Toolkit, `refract` Lens Reactivity, Zero-CSS VibeScript UI & Chora IPC Bridge Standard

- **Spec ID:** `WCTS-0052`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:**
  - **Implemented:** `Aether/packages/{native,native-dom}` (native Blitz + AnyRender + Etalon renderer & headless DOM; Windows CPU single/auxiliary-window probes and locked Vello GPU check pass), `Aether/refract` (borrow-checked store/lens reactive runtime with `Clean`/`Check`/`Dirty` memos and separated pinned `Resource` driver slots), `Aether/packages/chora-bridge-protocol/src/{lib.rs,state.rs,types.rs,codec.rs}` (`FrameMailbox`, `PeerGuard`, `PeerRole`, `Sequence`, `VerifiedMessage`, `RouteStamp`, `CallerContext`, `WireMessage`), `qualiaDB/crates/vibescript-abi/src/ui_vec_sdk.rs` (9 `#![no_std]` descriptors across `ui.*`, `vec.*`, `surface.*`/`scene3d.*` with `TargetProfileMask::ALL_TRI_TARGET_3D`), `qualiaDB/crates/vibe/src/stdlib_v2/ui_vec_surface.rs`, `Aether/notes/architecture/12-MANIFEST-SYSTEM.md` (`Aether.toml` unified manifest).
  - **Proposed:** Full production qualification of `Aether` native QualiaDB/VibeScript SDK host wiring (`13-NATIVE-PRODUCTION.md` open gates: pixel/suspend-resume/device-loss hardware tests, removal of remaining `unimplemented!` event converters in `packages/native-dom/src/events.rs`, full Android/iOS runtime verification, closing E0 `packages/chora-worker` licensing leak by building the worker from the MPL-2.0 engine tree), and full `#[manganis::ffi]` post-rustc Swift/Kotlin/C plugin bundler implementation (`11-NATIVE-PLUGIN-FFI.md` checklist).
- **Canonical Namespaces:** `https://ns.civics.au/vibescript/runtime#` (`vibe:`), `https://ns.civics.au/etalon/compute#` (`etalon:`), `https://ns.civics.au/anvil/hardware#` (`anvil:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`) *(plus VibeScript UI SDK IRIs `https://ns.webizen.org/vibe/{ui,vec,surface,scene3d}#`)*
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0` *(inherited Dioxus upstream attribution preserved under `Aether/upstream-licenses/`)*

---

## 1. Scope & Toolkit Identity Boundary

**Aether** (`mediaprophet/Aether`) is the QualiaDB-native Rust GUI toolkit (Dioxus fork) consumed by host applications (`webizen-os-shell`, Synth operator UI, Poet, and `.qap` applications). It is **not** Webizen, QualiaDB, or a shipped end-user product; host applications MUST NOT ship Aether defaults (window title `"Aether App"`, fallback tray, demo icons) as product identity.

### 1.1 Two Webs, Two Products, Two Engines

| Ecosystem Path | Primary Runtime & Stack | Normative Boundary |
| :--- | :--- | :--- |
| **Human-Centric Web** | QualiaDB foundation + VibeScript (`crates/vibe`, `crates/vibescript-abi`) + Aether native (`packages/native`, `packages/native-dom`) + Etalon GPU + `.qap`/`.hmc` | Default production target (`packages/native`). Wry/WebView (`packages/desktop`) is strictly a separate legacy compatibility path and NEVER proves native readiness. |
| **Old Web (HTML/CSS/JS)** | Separate MPL-2.0 **Chora** engine (`mediaprophet/chora`, Servo-derived, SpiderMonkey) running as a **sibling worker process** | Isolated via `aether-chora-bridge-protocol` copied-frame IPC. Blitz and Servo/Stylo/ICU CANNOT share a process; zero Qualia types may be copied into the MPL engine. |

**Mandatory Foundation Invariant:** QualiaDB is the required foundation of the target application architecture, not an optional database plugin. Etalon is the required GPU implementation across Aether-owned crates and optional renderer paths. Existing JavaScript evaluation APIs MUST NOT silently reinterpret strings as VibeScript.

---

## 2. `refract`: Borrow-Checked Zero-`RefCell` Lens Reactivity (**Implemented**)

Reference design: `Aether/refract/DESIGN.md`.

`refract` provides an optional, `unsafe`-free reactive state runtime (exported via `aether::refract`) whose exclusivity is enforced statically by the Rust borrow checker rather than runtime `RefCell` counters:
- **Single Root Store & Pure `Copy` Lenses:** `Ui<S>` owns root state `S` directly, alongside `Vec<MemoSlot>`, `Vec<EffectSlot>`, `Vec<ResourceSlot>`, and an append-only `Cell<Vec<_>>` read/write `Log`. Reactive closures receive `&mut Ctx<'_, S>`. Lenses are `Copy` projection chains (`fn(&U) -> &T` / `fn(&mut U) -> &mut T`) carrying structural path segments (e.g., `[3, 0, 7]`).
- **Path-Granular Prefix Invalidation:** A write at path $P$ invalidates an observer at path $Q$ iff $P$ is a prefix of $Q$ or $Q$ is a prefix of $P$; sibling fields never cross-talk.
- **`Deref` / `DerefMut` Guard Tracking:** `ReadGuard: Deref` records a read on deref; `WriteGuard: Deref + DerefMut` marks dirty ONLY when `deref_mut` is invoked (so read-only calls like `guard.len()` never spuriously notify).
- **Three-State Memo Staleness (`Clean` / `Check` / `Dirty`):** `read_memo<T>(&mut self, memo: Memo<T>) -> &T` brings dependencies up to date before returning `&T`, making dangling memo references unrepresentable at compile time. Recomputed memos bump `version` only when `new != old`, cutting off redundant propagation. Cycles panic deterministically via a computing flag.
- **Scope-Reset Effects & Separated Pinned Resources:** Rerunning an effect tears down previously owned children first. `ResourceState<T>` (`Pending | Ready(T) | Reloading(T)`) stores its `Pin<Box<dyn Future>>` in a separate driver slot so moving the box out to poll never aliases value reads. Retained DOM (`dom.rs`) patches `dyn_text`, `dyn_attr`, and `dyn_children` in place without VDOM diffing.

---

## 3. Unified `Aether.toml` Manifest & Native Plugin FFI

### 3.1 `Aether.toml` Unified-First, Platform-Override Manifest (**Implemented**)

Reference specification: `Aether/notes/architecture/12-MANIFEST-SYSTEM.md`.

`Aether.toml` centralizes cross-platform bundle configuration without platform-specific boilerplate:
- **`[permissions]`:** Unified declarations (`location.fine`, `location.coarse`, `background_location`, `camera`, `microphone`, `notifications`, `photos.read`, `photos.write`, `bluetooth`, `contacts`, `calendar`, `biometrics`, `nfc`, `motion`, `health`, `speech`) mapped automatically to Android manifest permissions and iOS/macOS `Info.plist` usage descriptions.
- **`[deep_links]`:** Unified `schemes`, `hosts`, and `paths`, extended (not replaced) by `[ios]` `url_schemes` and `[[android.intent_filters]]`.
- **`[background]`:** Unified `location`, `audio`, `fetch`, `remote-notifications`, `voip`, `bluetooth`, `processing`, extended by `[ios] background_modes` and `[android] foreground_service_types`.
- **Platform Overrides:** `[ios]`, `[android]`, and `[macos]` sections supply SDK targets, document types, entitlements, and raw XML escapes where needed.

### 3.2 `#[manganis::ffi]` Native Plugin FFI Contract (**Proposed**)

Reference design: `Aether/notes/architecture/11-NATIVE-PLUGIN-FFI.md`.

Allows Rust crates to embed Swift, Kotlin, and C source directories via `#[manganis::ffi("/src/ios")] extern "Swift" { ... }` or `extern "Kotlin" { ... }`, emitting CBOR linker metadata extracted post-`rustc` by the bundler (`dx`) to compile `swiftc` / `kotlinc` + `d8` (DEX) / `clang` artifacts without slowing `build.rs` or `rust-analyzer`. Full macro/bundler pipeline remains on the implementation checklist (**Proposed**).

---

## 4. Zero-CSS VibeScript GPU UI, 32-Script Typography & Offline `.p64` Sanctuary

Reference implementations: `qualiaDB/crates/vibescript-abi/src/ui_vec_sdk.rs` (**Implemented**), `qualiaDB/crates/vibe/src/stdlib_v2/ui_vec_surface.rs` (**Implemented**), `WIP/docs/VIBE-ETALON-ZERO-CSS-UI-P64-OFFLINE-SANCTUARY-ROLLOUT.md`.

### 4.1 `#![no_std]` `vibescript-abi` UI / Vector / 3D Descriptors (`ui_vec_sdk.rs`) (**Implemented**)

Replaces CSS stylesheets and static browser DOM styling with checked VibeScript layout trees (`etalon_render::ui_canvas::ZeroHeapUiLayoutTree`, `MAX_UI_NODES = 256`) compiled across **`TargetProfileMask::ALL_TRI_TARGET_3D`** (`NATIVE_DESKTOP | GPU_COMPUTE | WEBGPU_WASM | WEBGL2_WASM`):

| Sub-Namespace (`sub_id`) | Function | Stable ID | Signature | Effect / Envelope |
| :--- | :--- | :---: | :--- | :--- |
| `ui` (`0`) | `ui.theme` | `(0, 1)` | `ui.theme(Record)->Record` | `PURE_COMPUTE` / `UI_ENVELOPE` (`8,192` ticks, `256 KiB` scratch/out, `0` VRAM) |
| `ui` (`0`) | `ui.solve` | `(0, 2)` | `ui.solve(Record,F64,F64)->Record` | `PURE_COMPUTE` / `UI_ENVELOPE` |
| `ui` (`0`) | `ui.spring` | `(0, 3)` | `ui.spring(F64,F64,F64,F64,F64)->F64` | `PURE_COMPUTE` / `UI_ENVELOPE` |
| `vec` (`1`) | `vec.path` | `(1, 1)` | `vec.path(String)->Record` | `PURE_COMPUTE` / `UI_ENVELOPE` |
| `vec` (`1`) | `vec.boolean` | `(1, 2)` | `vec.boolean(Record,Record,String)->Record` | `PURE_COMPUTE` / `UI_ENVELOPE` |
| `vec` (`1`) | `vec.to_svg` | `(1, 3)` | `vec.to_svg(List,F64,F64)->String` | `PURE_COMPUTE` / `UI_ENVELOPE` |
| `surface` (`2`) | `surface.shader_fill` | `(2, 1)` | `surface.shader_fill(String,Record)->Record` | `HARDWARE_IO` / `GPU_3D_ENVELOPE` (`16,384` ticks, `512 KiB` scratch/out, `16 MiB` VRAM) |
| `surface` (`2`) | `surface.viewport_10d` | `(2, 2)` | `surface.viewport_10d(String,Record,String)->Record` | `HARDWARE_IO` / `GPU_3D_ENVELOPE` |
| `surface` (`2`) | `scene3d.backend_profile` | `(2, 3)` | `scene3d.backend_profile(String)->Record` | `PURE_COMPUTE` / `UI_ENVELOPE` |

- **Tri-Target Backend Negotiation:** Native Desktop (`Vulkan`/`DX12`/`Metal`), WebGPU WASM (`Rgba16Float` HDR linear `CIE 1931 XYZ -> Rec.2020 -> AgX`), and WebGL2 WASM (`etalon-render::prism_webgl2`, `#version 300 es`, `<= 14` texture units).
- **Full-GPU Compute Vector & HUD Substrate:** `vector-compute-renderer` + `vector-compute-shaders` composite 16-bit HDR overlays through `aether_native::EtalonVectorDelegate`; declarative `.vibe` shell chrome evaluates onto `EtalonEmfUiSubstrate` (`Q42EMF64` 64 B `EmfFieldCell` + 96 B `HolographicNodeGpu`) while preserving Parley + AccessKit accessibility and native OS IME.
- **32-Script Font Ontology & Offline `.p64` Sanctuary AI:** Ships 32 SIL OFL-1.1 fonts (`13px` base) covering UAX #9 BiDi (`LTR`/`RTL`), CJK, Indic, Arabic Kashida, and First Nations orthographies, 10 IP-clean studio themes, and 100% offline `.p64` Sanctuary inference (`P64ModelRegistry`, `ARCH_GEMMA4` guard) + 16 kHz local PCM Voice Activity Detection (`0` bytes external network egress).

---

## 5. `aether-chora-bridge-protocol`: Sibling-Worker Copied-Frame IPC (**Implemented**)

Reference implementation: `Aether/packages/chora-bridge-protocol/src/{lib.rs,state.rs,types.rs,codec.rs}`.

`aether-chora-bridge-protocol` stays strictly on the Ring B (`CC-BY-NC-ND-4.0`) side of the wire and defines a bounded, parent-owned private pipe to the isolated MPL-2.0 Chora worker process.

> **Security Premise:** Transport messages are untrusted data — NEVER credentials, a scripting ABI, browser policy, or OS containment. The worker derives `CallerContext` solely from Chora's real request; the parent separately authorizes all QualiaDB/host services.

### 5.1 Wire Bounds & Core Types (`types.rs`)

| Constant | Limit | Note |
| :--- | :---: | :--- |
| `MAX_CONTROL_BYTES` | `128 KiB` | Maximum serialized control envelope size. |
| `MAX_FRAME_BYTES` | `16 MiB` | Maximum copied readback RGBA8 frame size. |
| `MAX_CHANNEL_BYTES` / `MAX_ID_BYTES` | `128 B` | Channel and identifier bounds. |
| `MAX_PAYLOAD_BYTES` *(wire constant for parcel body)* | `16 KiB` | Maximum page-request parcel body (`MAX_REPLY_BYTES = 64 KiB`). |
| `MAX_PENDING` / `MAX_DEADLINE_SECS` | `64` / `30 s` | Concurrent pending requests and deadline ceiling. |
| `MAX_ORIGIN_BYTES` / `MAX_URL_BYTES` | `2,048 B` / `8,192 B` | Origin and URL length caps. |

- **`RouteStamp` (`#[serde(deny_unknown_fields)]`):** `{ session: [u8; 16], view: u64, generation: u64, document: u64, viewport: u64 }`. `next_generation()` uses checked addition (terminal `SequenceExhausted` on overflow).
- **`CallerContext` (`#[serde(deny_unknown_fields)]`):** `{ engine_instance: Nonce, webview, pipeline, navigation_epoch: Nonce, origin, private_browsing }`.
- **`ExecutionProfile`:** `TrustedEmbedding | RequireSandbox`.
- **Route-Stamped Input Events:** `WirePointerEvent`, `WireWheelEvent`, `WireKeyEvent`, and `WireImeEvent` (`Preedit` | `Commit` | `Dismiss`).

### 5.2 Session Integrity, Anti-Replay & Single-Slot Mailbox (`state.rs`)

- **`Sequence(u64)`:** Monotonic strictly positive sequence generator (`0` is never issued; overflow returns terminal `ProtocolError::SequenceExhausted`).
- **`PeerGuard` (`PeerRole::Parent | Worker`):** Enforces fail-closed session verification (`verify()` closes the guard permanently on ANY error):
  1. Structural `message.validate()`.
  2. Exact `message.stamp().session == self.session` (else `WrongSession`).
  3. Strictly increasing `message.sequence() > self.received` (else `Replay`).
  4. Strict direction enforcement (`Parent -> Worker`: `Initialize`, `Navigate`, `Resize`, `Capture`, `PageReply`, `InputPointer/Wheel/Key/Ime`, `SetFocus`, `Shutdown`; `Worker -> Parent`: `Frame` and worker events; `Cancel` permitted bilaterally) — else `WrongDirection`.
  5. Wraps validated traffic in `VerifiedMessage(WireMessage)`.
- **`FrameMailbox`:** Holds at most **one** outstanding `capture: Option<u64>` and **one** `latest: Option<Frame>` for the active `RouteStamp`:
  - `begin_capture(id)` returns `Busy` if a capture is already in flight.
  - `publish(frame)` rejects mismatched `stamp` or `capture_id` (`StaleFrame`), zero sequence (`Replay`), or mismatched RGBA8 byte length (`InvalidDimensions`) via `checked_frame_layout(width, height)`.
  - `invalidate(new_stamp)` atomically drops in-flight captures and stale frames on navigation/resize.

---

## 6. Conformance & Release-Gate Status

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `AETH-CONF-01` | `refract` enforces zero-`RefCell` compile-time exclusivity, path-granular prefix invalidation, `Clean`/`Check`/`Dirty` memos, and non-aliasing `Pin<Box<dyn Future>>` resources. | Implemented |
| `AETH-CONF-02` | `vibescript-abi::ui_vec_sdk` exports all 9 `#![no_std]` `ui.*`/`vec.*`/`surface.*`/`scene3d.*` descriptors across `TargetProfileMask::ALL_TRI_TARGET_3D`. | Implemented |
| `AETH-CONF-03` | `aether-chora-bridge-protocol` enforces fail-closed `PeerGuard` direction/session/replay checks and single-slot `FrameMailbox` invalidation. | Implemented |
| `AETH-CONF-04` | Native GPU pixel/suspend-resume/device-loss qualification, full QualiaDB/VibeScript runtime wiring, E0 worker build relocation to MPL-2.0 engine tree, and `#[manganis::ffi]` bundler. | Proposed / Open Release Gates (`13-NATIVE-PRODUCTION.md`) |
