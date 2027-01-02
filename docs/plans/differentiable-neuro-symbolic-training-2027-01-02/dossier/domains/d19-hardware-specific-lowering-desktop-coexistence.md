# Domain 19 (`D19`): Hardware-Specific Lowering & Desktop Coexistence (`D19-01` .. `D19-50`)

**Navigation:** [← D18](d18-scientific-biomedical-quantum-chemistry-l6-ml.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D20 →](d20-training-stability-flight-recorder-live-dsl-ux.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D19` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D19-01` .. `D19-50`) |
| **`ADOPT_DIRECT`** | **`32`** (`64%`) |
| **`ADAPT_TO_ARENA_IR`** | **`7`** (`14%`) |
| **`ALREADY_SUPERSEDED`** | `3` (`6%`) |
| **`REJECT_HINDERANCE`** | `8` (`16%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`39` / `50`** (`78%`) |
| **Mean Architectural Impact Score** | **`7.28 / 10`** (`10` rated `10/10`, `28` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (27), `etalon-forge` (13), `anvil-gpu` (3), `anvil-core` (3), `etalon-core` (2), `etalon-cuda` (1), `prism` (1) |

---

## Top 3 Domain 19 Breakthroughs

1. **AOT CUBIN (sm_80..sm_120) + ETALPLCH + Dynamic libcublasLt (D19-12, D19-13, D19-14):** Cuts ephemeral Colab/workstation cold-start from **20 s–3 min** (Python/Triton autotune) to **< 0.5–1.5 s** while hitting Blackwell tcgen05 / Hopper wgmma / Vulkan CoopMat peak FLOP/s with zero hard CUDA link lock-in and zero prism edits.
2. **Windows WDDM < 250 ms AnvilTdrGuard + Compositor Yields (D19-04, D19-05):** Partitions gradient accumulation into bounded micro-launches on medium-priority queues (VK_QUEUE_GLOBAL_PRIORITY_MEDIUM_EXT) with timeline-semaphore yields—preserving **60 FPS** interactive Aether UI and preventing DXGI_ERROR_DEVICE_REMOVED resets on consumer Windows laptops.
3. **CUDA L2 PERSISTING Window Pinning + VulkanCudaInterop (D19-03, D19-16):** Pins 2–48 MiB O-LoRA adapters inside 32–96 MB L2 cache across repeated G1/G2 graph replays and shares .10d/.emf/.qac buffers directly with CUDA autograd via Win32Handle/OpaqueFd timeline semaphores—**0 PCIe bounce bytes**.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Unbounded Multi-Second WDDM Kernel Submissions (D19-43):** PyTorch/Triton scripts tuned on Linux headless TCC GPUs launch multi-second monolithic kernels that instantly trigger Windows WDDM's 2.0 s TDR reset, terminating training and crashing the desktop display driver.
2. **Targeting H0WasmWebGl2 for Compute Shaders (D19-44):** Attempting to lower backward/optimizer kernels onto WebGL2 fails catastrophically because GLSL ES 3.00 has no compute pipeline, no subgroup reductions, and a ≤ 14 texture-unit ceiling.

## Global Top-50 Priority Backlog Anchors Originating in D19

- **Rank #02** (`W2`, `D19-12`, `D19-13`, `D06-15`): Shipped AOT CUBIN Fatbins (sm_80..sm_120) + BLAKE3 ETALPLCH SPIR-V Binary Caches + Dynamic libcublasLt → *etalon-train, etalon-core*
- **Rank #03** (`W2`, `D19-04`): Windows WDDM < 250 ms AnvilTdrGuard Micro-Batch Graph Slicing + Medium Queue Priority & Compositor Yields → *anvil-gpu, etalon-train*
- **Rank #32** (`W2`, `D19-01`, `D19-02`, `D06-02`): Hopper TMA/wgmma & Blackwell tcgen05 + TMEM Producer-Consumer Warp-Group Ping-Pong Templates in etalon-forge → *etalon-forge, etalon-train*
- **Rank #33** (`W2`, `D19-03`): CUDA L2 cudaAccessPolicyWindow (hitProp = PERSISTING) Pinning Active .p64 O-LoRA Slots in 32–96 MB L2 Cache → *etalon-train*
- **Rank #50** (`W5`, `D19-15`, `D20-15`): AERMP 65°C Thermal-Exergy DVFS Pacing -> 160B TransactionMicroLedger + .qar Evidence-Act Negative-Finding Archival → *anvil-core, qualia-thermodynamics, qap-compiler*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D19-01` .. `D19-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d19-01"></a>`D19-01` | Blackwell sm_100a/sm_120 tcgen05.mma + TMEM (128×512×32b) & 2-CTA cooperative MMA ([gau-nernst tcgen05 2025](https://gau-nernst.github.io/tcgen05/)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Lifts execute/cuda.rs past the compute_89 cap; unlocks m128n256k16 TMEM-resident accumulators reducing register-file pressure in H5 / RTX 50-series H3. |
| <a id="d19-02"></a>`D19-02` | Hopper sm_90a TMA cp.async.bulk.tensor + wgmma.mma_async warp-group specialization (NVIDIA PTX ISA) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Dedicates 1 producer warp to asynchronous TMA tile loads and consumer warp-groups to Tensor Core math, maximizing H5 Colab A100/H100 utilization. |
| <a id="d19-03"></a>`D19-03` | CUDA L2 cudaAccessPolicyWindow (hitProp = PERSISTING) pinning .p64 O-LoRA slots (Spec §6.6) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Pins active 2–48 MiB O-LoRA adapter matrices inside 32–96 MB GPU L2 cache across repeated G1/G2 replays, cutting HBM read traffic. |
| <a id="d19-04"></a>`D19-04` | Windows WDDM < 250 ms AnvilTdrGuard micro-batch graph partitioning (Spec §4.3) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Detects CU_DEVICE_ATTRIBUTE_TCC_DRIVER == 0 and slices accumulation into bounded < 250 ms graph launches, eliminating 2.0 s DXGI_ERROR_DEVICE_REMOVED crashes. |
| <a id="d19-05"></a>`D19-05` | VK_QUEUE_GLOBAL_PRIORITY_MEDIUM_EXT + timeline-semaphore compositor yields (Spec §4.3) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Preserves 60 FPS Aether/Poet UI responsiveness on single-GPU Windows/Linux workstations running background Posture P1 adaptation. |
| <a id="d19-06"></a>`D19-06` | RDNA3/4 v_wmma wave32 + ≤ 40 VGPR (≥ 6 waves/SIMD) occupancy scheduling (Spec §5.2) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Already targeted by register_checkpoint::plan_checkpoints_with_budget; hides HBM latency on consumer AMD GPUs without spilling to scratch RAM. |
| <a id="d19-07"></a>`D19-07` | Vulkan VK_KHR_cooperative_matrix via lower_compacted_native (Spec §2.3) | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Delivers portable 8×8×8 F32, 16×16×16 F16/BF16→F32, and 16×16×32 INT8→I32 (Tier V1) matrix execution with zero prism edits. |
| <a id="d19-08"></a>`D19-08` | Vulkan VK_NV_cooperative_vector ([Vulkan Spec 2024](https://docs.vulkan.org/refpages/latest/refpages/source/VK_NV_cooperative_vector.html)) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Accelerates inline neural texture compression (NTC) and tiny (InstanceState64 -> ActiveCue64) MLPs directly inside shader stages. |
| <a id="d19-09"></a>`D19-09` | Apple Silicon Metal simdgroup_matrix + MTLStorageModeShared zero-copy (H2DesktopIgpu, Spec §5.3) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Streams 40,960 B LZ4-decompressed .q42 SuperBlocks directly into unified memory with zero H2D DMA copy overhead on M-series Macs. |
| <a id="d19-10"></a>`D19-10` | AnvilNpu static INT8/FP16 graph lowering for low-wattage background Sanctuary maintenance (Spec §2.3) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Offloads continuous HDC1 bundling and micro-adapter updates to 2–5 W laptop NPUs without spinning up discrete GPU fans. |
| <a id="d19-11"></a>`D19-11` | H0WasmWebGl2 fail-closed compute-training exclusion (≤ 14 TU display-only, Spec §5.3) | `ADOPT_DIRECT` | `anvil-gpu` | **10/10** | Prevents futile compute-shader crashes in WebGL2 browsers lacking subgroups or SSBO write support while preserving OUT-06 atlas rendering. |
| <a id="d19-12"></a>`D19-12` | Shipped AOT CUBIN fatbins (sm_80..sm_120) (Spec §4.3) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Delivers < 0.5–1.5 s cold-start on ephemeral Colab bursts by eliminating 3–15 s runtime nvrtc/ptxas compilation for core kernels. |
| <a id="d19-13"></a>`D19-13` | BLAKE3-keyed ETALPLCH SPIR-V binary pipeline caches (Spec §2.3/§4.3) | `ADOPT_DIRECT` | `etalon-core` | **9/10** | Persists driver-compiled Vulkan/WGPU pipelines keyed by content hash across restarts for instant local startup. |
| <a id="d19-14"></a>`D19-14` | Dynamic libloading of libcublasLt without hard link lock-in (Spec §2.2 R-03) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Reaches hardware GEMM roofline when CUDA Toolkit is present while letting pure-Rust binaries boot cleanly on AMD/Apple/Vulkan-only machines. |
| <a id="d19-15"></a>`D19-15` | AERMP 65°C hydronic/immersion thermal-exergy DVFS power pacing → 160B TransactionMicroLedger (Spec §9.4) | `ADOPT_DIRECT` | `anvil-core` | **9/10** | Logs NVML/RAPL/-48V joules and immersion exergy credits per training epoch, capping TDP gracefully at thermal targets. |
| <a id="d19-16"></a>`D19-16` | VulkanCudaInterop (Win32Handle / OpaqueFd + timeline semaphores, Spec §2.3) | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Shares .10d/.emf/.qac graphics buffers with CUDA etalon-train autograd in zero-copy VRAM without PCIe bounce buffers. |
| <a id="d19-17"></a>`D19-17` | Static cuGraphExecKernelNodeSetParams in-place launch parameter patching (Spec §4.2) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Updates ring offsets, seeds, and loss epilogues in < 50 ms (Tier-2) or < 2 µs (Tier-1) without full graph recapture. |
| <a id="d19-18"></a>`D19-18` | H1MobileWebGpu TBDR tile-memory-aware subgroup reduction (Spec §5.3) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **8/10** | Keeps micro-adapter activations inside mobile on-chip tile memory to avoid expensive external LPDDR round-trips (has_coopmat: false). |
| <a id="d19-19"></a>`D19-19` | sm_90a/sm_100a setmaxnreg dynamic register rebalancing between producer/consumer warps | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Gives TMA producer warp 24–40 regs and allocates 232+ regs to MMA consumer warps, eliminating register spills on Hopper/Blackwell. |
| <a id="d19-20"></a>`D19-20` | Persistent-CTA cluster multicast (cp.async.bulk.tensor...multicast) for shared K/V/weight tiles | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Shares single HBM load across 2–4 CTAs inside one Hopper/Blackwell thread-block cluster, cutting L2 bandwidth demand. |
| <a id="d19-21"></a>`D19-21` | Background NVRTC compilation strictly for user-authored novel .vibe physical laws | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Keeps AOT cold-start fast while supporting custom .vibe law residuals compiled asynchronously onto a side stream. |
| <a id="d19-22"></a>`D19-22` | CUDA cuMemHostAlloc pinned write-combining rings (AnvilPinnedRing, Spec §7.1) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Sustains full PCIe 4.0/5.0 DMA throughput for 40,960 B LZ4-decompressed .q42 SuperBlocks overlapped on prefetch_stream. |
| <a id="d19-23"></a>`D19-23` | Hardware BF16→FP8 fused epilogue casting inside tcgen05 / wgmma pipelines | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Avoids writing full intermediate BF16 activation tensors to HBM before quantizing for the next GEMM layer. |
| <a id="d19-24"></a>`D19-24` | GPU driver-version feature probing inside anvil-gpu::specializer | `ADOPT_DIRECT` | `anvil-gpu` | **9/10** | Selects cuGraphConditionalHandle (CUDA ≥ 12.4) versus predicated optimizer fallback cleanly at init with zero runtime branching. |
| <a id="d19-25"></a>`D19-25` | Asynchronous prefetch_stream double-buffering of PleNvmeReader & ExpertResidency (Spec §6.5) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Hides PCIe Gen4/5 NVMe latency behind current layer Tensor Core execution for 30B+ MoE/PLE training on 8–24 GB GPUs. |
| <a id="d19-26"></a>`D19-26` | Swizzled 128-byte shared-memory (SLM) bank-conflict-free layouts ([gau-nernst tcgen05 2025](https://gau-nernst.github.io/tcgen05/)) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Matches mma.sync/wgmma/tcgen05 8×16B core-matrix layouts in SLM to eliminate shared-memory bank stalls. |
| <a id="d19-27"></a>`D19-27` | L1 instruction-cache InstructionWeightBudget (32–64 KB guard, Spec §2.3) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Already inside AnvilCapabilityProfile; prevents over-unrolled e-graph expressions from thrashing GPU I-caches. |
| <a id="d19-28"></a>`D19-28` | DirectX 12 (HLSL DXIL) wave-intrinsics lowering via lower_compacted_native (Spec §2.3) | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Gives native Windows training/inference parity on Intel Arc / Qualcomm Adreno GPUs lacking Vulkan CoopMat extensions. |
| <a id="d19-29"></a>`D19-29` | cuDevicePrimaryCtxRetain safe context sharing with external renderers | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Prevents duplicate CUDA context VRAM overhead (~300–500 MiB) when co-running inside Aether/Synth processes. |
| <a id="d19-30"></a>`D19-30` | NUMA-aware CPU thread pinning for parallel lz4_flex .q42 decompression | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Keeps 4+ AVX2/NEON decompression workers on the same NUMA socket as the GPU PCIe root complex, sustaining >10 GB/s feed rates. |
| <a id="d19-31"></a>`D19-31` | GPU clock-lock hysteresis during thermal-throttled laptop Posture P1 runs | `ADAPT_TO_ARENA_IR` | `anvil-core` | **7/10** | Avoids acoustic fan oscillation and frame-time jitter on thin-and-light laptops sharing GPU between desktop UI and local learning. |
| <a id="d19-32"></a>`D19-32` | Sub-warp cooperative-group reduction (`__redux_sync` / subgroupAdd) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Phase-D etalon-forge emits warp-local reductions first, cutting SLM atomic contention 32× versus naive global atomics. |
| <a id="d19-33"></a>`D19-33` | Explicit tcgen05.alloc / tcgen05.dealloc static TMEM lifetime verification | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Blackwell hardware does not auto-free TMEM at kernel exit; static IR emission guarantees paired deallocation on all control-flow paths. |
| <a id="d19-34"></a>`D19-34` | Async copy_stream overlapped with compute_stream via CUDA events | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Decouples .q42 DMA, .p64 LoD 3→0 streaming, and Sanctuary zeroization from critical Tensor Core paths. |
| <a id="d19-35"></a>`D19-35` | Split-device execution (AnvilNpu encoder + H3 GPU backward) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Useful for continuous audio/biosense preprocessing on laptops while discrete GPU handles heavier O-LoRA training steps. |
| <a id="d19-36"></a>`D19-36` | Vendor-neutral SPIR-V specialization constants for bucket sizes {1024..16384} | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Generates all G1 varlen buckets from one validated prism::Module without duplicating shader sources. |
| <a id="d19-37"></a>`D19-37` | Power-budget capping for Colab/cloud burst dollar-per-joule optimization | `ADAPT_TO_ARENA_IR` | `anvil-core` | **8/10** | Running H5 GPUs at 80–85% TDP often retains 95% Tensor Core throughput while cutting energy bills logged in TransactionMicroLedger. |
| <a id="d19-38"></a>`D19-38` | Hardware mbarrier warp-group synchronization replacing `__syncthreads()` | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Enables fine-grained producer/consumer pipeline arrival tracking on Hopper/Blackwell without stalling unrelated warps. |
| <a id="d19-39"></a>`D19-39` | Static SLM aliasing pass (arena_passes::slm_aliasing, Spec §2.3) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Reuses dead shared-memory buffers between sequential fused ops, maximizing occupancy on both NVIDIA and RDNA3/4 GPUs. |
| <a id="d19-40"></a>`D19-40` | Dynamic cuMemAllocAsync stream-ordered pool replacing static EtalonDeviceArena | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Better than raw malloc, but still fragments across mixed LoD/adapter lifetimes and complicates < 1 ms Sanctuary zeroization compared to one static arena. |
| <a id="d19-41"></a>`D19-41` | Runtime triton Python JIT kernel autotuning on every ephemeral Colab startup | `ALREADY_SUPERSEDED` | `etalon-train` | **2/10** | Burns 20 s–3 min per cold-start; superseded by shipped AOT CUBIN fatbins (sm_80..sm_120) and ETALPLCH binary caches. |
| <a id="d19-42"></a>`D19-42` | Legacy synchronous crates/etalon-cuda (!Send Rc, external nvcc, blocking copies) | `ALREADY_SUPERSEDED` | `etalon-cuda` | **2/10** | Replaced by unified cudarc 0.19 substrate with async streams, NVRTC fallback, and dynamic libcublasLt (Spec §2.2 R-03). |
| <a id="d19-43"></a>`D19-43` | Unbounded multi-second kernel submission on Windows WDDM | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Triggers Windows 2.0 s TDR watchdog reset (DXGI_ERROR_DEVICE_REMOVED), killing both training and the live Aether desktop compositor. |
| <a id="d19-44"></a>`D19-44` | Targeting H0WasmWebGl2 for compute-shader training kernels | `REJECT_HINDERANCE` | `anvil-gpu` | **1/10** | WebGL2 (GLSL ES 3.00, ≤ 14 TU) physically lacks compute shaders, subgroups, and SSBO writes; must fail-closed to inference/display only. |
| <a id="d19-45"></a>`D19-45` | Adding CUDA PTX or vendor intrinsics directly inside prism::Expression | `REJECT_HINDERANCE` | `prism` | **1/10** | Violates the untrusted-input #![no_std], #![forbid(unsafe_code)] safe boundary shared with Firefox/Servo (etalon/AGENTS.md). |
| <a id="d19-46"></a>`D19-46` | Hard-linking libcublasLt.so/nvrtc at compile time across all Cargo targets | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Breaks compilation and runtime boot on non-NVIDIA laptops, WebGPU, and pure-Rust CI nodes; must use runtime libloading. |
| <a id="d19-47"></a>`D19-47` | Running unthrottled 100% GPU-compute Posture P1 training on high queue priority | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Starves desktop compositor/Aether viewport below 60 FPS and induces severe user input lag on single-GPU workstations. |
| <a id="d19-48"></a>`D19-48` | Omitting tcgen05.dealloc on early-exit error paths in Blackwell kernels | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Leaks dedicated Blackwell Tensor Memory slots permanently for the lifetime of the CTA/launch, hanging or faulting subsequent kernels. |
| <a id="d19-49"></a>`D19-49` | Unaligned host malloc staging buffers forcing hidden driver bounce copies | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Cuts effective PCIe DMA bandwidth 3×–5× and causes CPU stalls versus 4 KB-aligned AnvilPinnedRing (cuMemHostAlloc). |
| <a id="d19-50"></a>`D19-50` | Disabling ETALPLCH binary cache validation (trusting unsigned shader blobs) | `REJECT_HINDERANCE` | `etalon-core` | **1/10** | Opens arbitrary shader-injection vectors across untrusted caches; all cached SPIR-V blobs must stay keyed and verified by BLAKE3. |

---

**Navigation:** [← D18](d18-scientific-biomedical-quantum-chemistry-l6-ml.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D20 →](d20-training-stability-flight-recorder-live-dsl-ux.md)
