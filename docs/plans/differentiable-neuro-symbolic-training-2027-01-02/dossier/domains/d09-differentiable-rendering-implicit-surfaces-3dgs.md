# Domain 9 (`D09`): Differentiable Rendering, Implicit Surfaces & 3D/4D Gaussian Splatting (`D09-01` .. `D09-50`)

**Navigation:** [← D08](d08-differentiable-neuro-symbolic-logic-grammar.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D10 →](d10-differentiable-multiphysics-pdes-biomechanics.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D09` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D09-01` .. `D09-50`) |
| **`ADOPT_DIRECT`** | **`26`** (`52%`) |
| **`ADAPT_TO_ARENA_IR`** | **`11`** (`22%`) |
| **`ALREADY_SUPERSEDED`** | `4` (`8%`) |
| **`REJECT_HINDERANCE`** | `9` (`18%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`37` / `50`** (`74%`) |
| **Mean Architectural Impact Score** | **`6.60 / 10`** (`3` rated `10/10`, `16` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (25), `etalon-render` (12), `etalon-forge` (10), `synth-gamification` (2), `prism` (1) |

---

## Top 3 Domain 9 Breakthroughs

1. **O(1) Implicit Function Theorem (IFT) + Cone-AA Silhouette Adjoint:** Computes `∂p*/∂θ = -(d / copysign(max(|g·d|, 1e-3), g·d)) * ∂f(p*; θ)/∂θ` where copysign lowers to WGSL select(-1.0, 1.0, s >= 0.0) \* m, paired with α\_sil = σ(-f(p_min) / r_cone). Uses **O(1) tape memory** (vs 32× loop unroll), requires zero prism edits, and keeps register pressure <= 40 VGPRs.
2. **Speedy-Splat SnugBox/AccuTile + Fixed-Slab MCMC-3DGS:** Tight ellipse-tile culling (6.71× render speedup, 10.6× footprint drop) combined with fixed-count stochastic relocation in EtalonDeviceArena eliminates all cuMemAlloc/clone_and_split churn, preserving 100% static CUgraphExec capture.
3. **2DGS Oriented SURF1 Disks + Inline NTC CoopVec:** Aligns 2D ray-splat disks with 32 B SURF1 records while NTC compresses 4K PBR/spectral textures by 4×–16× using VK_NV_cooperative_vector / CUDA MMA, cutting HBM traffic on 8–24 GB H3/H4 GPUs.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Dynamic clone_and_split() Buffer Reallocation:** Resizing Gaussian tensors mid-training triggers host synchronization, fragments VRAM, invalidates CUgraphExec device pointers, and breaks WDDM desktop frame pacing.
2. **Per-Pixel Naive Global atomicAdd Contention:** Having every pixel thread atomically add gradients into shared large-splat structs creates severe write serialization (10×–50× backward slowdown) and can hit the Windows 2.0s AnvilTdrGuard reset threshold.

## Global Top-50 Priority Backlog Anchors Originating in D09

- **Rank #13** (`W3`, `D09-10`, `D09-11`): O(1)-Memory Implicit Function Theorem (IFT) .10d HOLO Surface Adjoint (copysign Guard) + Cone-AA Silhouettes → *etalon-forge*
- **Rank #14** (`W3–W4`, `D09-01`, `D09-02`, `D09-03`): Fixed-Slab MCMC-3DGS Splat Relocation + Speedy-Splat SnugBox Culling + PennyGS Warp-Per-Splat 4K Backward → *etalon-render, etalon-train*
- **Rank #41** (`W3`, `D09-12`, `D10-15`): Differentiable Polarized Stokes-Mueller (64B Q42EMF64) + Coupled .emf -> .m64 Differential Solar-Thermal Balance → *etalon-forge*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D09-01` .. `D09-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d09-01"></a>`D09-01` | PennyGS warp-per-splat backward + single-pass closed-form tile SSIM + sparse Adam ([Nge et al. 2026](https://arxiv.org/abs/2611.27525)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Eliminates global atomicAdd contention by assigning one warp per splat using `__shfl_xor_sync` and fused tile SSIM inside EtalonDeviceArena. |
| <a id="d09-02"></a>`D09-02` | Speedy-Splat SnugBox & AccuTile exact ellipse-tile intersection culling ([Hanson et al. 2025](https://arxiv.org/abs/2412.00578)) | `ADOPT_DIRECT` | `etalon-render` | **10/10** | Tightens 2D Gaussian bounding extents (6.71x render speedup, 10.6x smaller model), cutting sort/raster memory inside fixed tile buffers. |
| <a id="d09-03"></a>`D09-03` | MCMC-3DGS fixed-slab stochastic dead-splat relocation ([Kheradmand et al. 2024](https://arxiv.org/abs/2404.09591)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **10/10** | Keeps Gaussian count strictly fixed in EtalonDeviceArena by teleporting low-opacity splats via Philox noise—zero cuMemAlloc churn. |
| <a id="d09-04"></a>`D09-04` | 2DGS ray-splat planar oriented disks aligned with 32B SURF1 surfels ([Huang et al. 2024](https://arxiv.org/abs/2403.17888)) | `ADOPT_DIRECT` | `etalon-render` | **9/10** | Maps flat oriented 2D disks directly to .10d SURF1 records with perspective-accurate ray-splat intersection and normal-depth consistency. |
| <a id="d09-05"></a>`D09-05` | 2DGS-R hierarchical normal-consistency regularization ([arXiv:2510.16837](https://arxiv.org/html/2510.16837v1)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Schedules normal-consistency weight dynamically via TrainControlUniforms (< 50 µs hot-patch) to keep both PSNR and surface geometry crisp. |
| <a id="d09-06"></a>`D09-06` | AbsGS homodirectional absolute-gradient densification signal ([Ye et al. 2024](https://arxiv.org/abs/2404.10484)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Prevents gradient cancellation inside oversized blurred splats by accumulating ∣dL/dμ\_x∣ and ∣dL/dμ\_y∣ in fixed per-splat stat slots. |
| <a id="d09-07"></a>`D09-07` | Taming-3DGS constructive tile-parallel splat backward ([Mallick et al. 2024](https://arxiv.org/abs/2406.15643)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Bounds peak splat count via predictable budgets and reconstructs backward states per tile, fitting cleanly inside H3/H4 WDDM VRAM limits. |
| <a id="d09-08"></a>`D09-08` | 3DGUT unscented transform fisheye/rolling-shutter splatting ([Wu et al. 2025](https://arxiv.org/abs/2412.12507)) | `ADOPT_DIRECT` | `etalon-render` | **9/10** | Projects 3D sigma points through distorted field-camera models and aligns rasterization with secondary ray tracing for reflections/refraction. |
| <a id="d09-09"></a>`D09-09` | 4DGS HexPlane + compact deformation MLP motion fields ([Wu et al. 2024](https://arxiv.org/abs/2310.08528)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Stores compact 4D spatial-temporal feature planes in fixed EtalonDeviceArena slabs to model .10d dynamic flora/motion without full frame copies. |
| <a id="d09-10"></a>`D09-10` | O(1) Implicit Function Theorem .10d HOLO (0x0306) surface adjoint + copysign guard (spec v2.0 §7.3) | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Differentiates <= 31-step sphere tracing with one gradient eval (select(-1,1,s>=0)\*m), keeping tape memory O(1) and avoiding WGSL sign(0) NaNs. |
| <a id="d09-11"></a>`D09-11` | Cone-AA silhouette band differentiation (sdf_aa.wesl::aa_sdf_coverage, spec v2.0 §7.3) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Produces smooth non-zero C1 silhouette gradients via σ(-f(p_min)/r_cone) annealing β: 2.0 → 0.5 without edge-mesh extraction. |
| <a id="d09-12"></a>`D09-12` | Differentiable Polarized Stokes-Mueller Q42EMF64 (64B EmfCellRecord64) fitting (spec v2.0 §7.3) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Separates dielectric/conductor roughness and Fresnel polarization directly on .emf 16×f32 voxels under hard α + ρ + τ <= 1 passivity. |
| <a id="d09-13"></a>`D09-13` | .m64 Sellmeier / Cauchy dispersion refractive-index differentiation | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Lowers dispersion curves through EGraphArena with SiExponents unit verification and zero extra HBM buffers. |
| <a id="d09-14"></a>`D09-14` | Random-Access Neural Texture Compression NTC ([Vaidyanathan et al. 2023](https://research.nvidia.com/labs/rtr/neural_texture_compression/assets/ntc_medium_size.pdf)) | `ADAPT_TO_ARENA_IR` | `etalon-render` | **9/10** | Fuses ntc_gs_autodiff.wgsl decoder MLPs via inline VK_NV_cooperative_vector / CUDA MMA, cutting 4K material VRAM by 4x–16x. |
| <a id="d09-15"></a>`D09-15` | Cross-mip random-access neural graphics texture compression ([arXiv:2407.00021](https://arxiv.org/html/2407.00021v1)) | `ADAPT_TO_ARENA_IR` | `etalon-render` | **8/10** | Uses stride-indexed latent grids (40.8% BD-rate savings over NTC) packed into 16 KiB-aligned .m64 / .p64 pages. |
| <a id="d09-16"></a>`D09-16` | Neural Radiance Caching (NRC) in CTA shared memory (SLM) | `ADAPT_TO_ARENA_IR` | `etalon-render` | **8/10** | Keeps tiny online MLP weights resident in SLM for zero-HBM-traffic indirect GI cache updates on H3–H5 GPUs. |
| <a id="d09-17"></a>`D09-17` | Eikonal (‖∇f‖ - 1)^2 + stenciled mean-curvature regularization on .10d SDFB (0x0307) 8^3 bricks | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Enforces metric SDF validity inside narrow-band bricks via ForgeDiff spatial gradients while keeping non-eikonal HOLO exempt. |
| <a id="d09-18"></a>`D09-18` | VIS_ONLY standpoint-firewall spectral loss (spec v2.0 §9.1) | `ADOPT_DIRECT` | `synth-gamification` | **9/10** | Blocks non-physical hidden-emitter cheats by enforcing standpoint isolation across DaylightD65, Tungsten2700K, and 589 nm sodium probes. |
| <a id="d09-19"></a>`D09-19` | Soft pruning via Hessian diagonal sensitivity ([Hanson et al. 2025](https://arxiv.org/abs/2412.00578)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Scores splat importance using fused diag(J^T J) accumulators inside fixed buffers to trigger in-place MCMC relocation instead of freeing memory. |
| <a id="d09-20"></a>`D09-20` | Wyman CIE 1931/2006 analytic spectral-to-XYZ fitting loss for .emf | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Evaluates analytic Gaussian lobe approximations in ForgePointwiseIR without LUT cache misses on H1–H5 shaders. |
| <a id="d09-21"></a>`D09-21` | Median depth z_median = max{z_i ∣ T_i > 0.5} extraction for 2DGS ([arXiv:2510.16837](https://arxiv.org/html/2510.16837v1)) | `ADOPT_DIRECT` | `etalon-render` | **8/10** | Replaces noisy mean expected depth with robust surface-crossing depth for crisp .10d SDFB TSDF fusion. |
| <a id="d09-22"></a>`D09-22` | Tile-local prefix-sum sorting with etalon-nquin::GpuRadixSorter | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Reuses our existing zero-heap radix sorter to bin (tile_id, depth) 64-bit keys inside pre-allocated EtalonDeviceArena scratch slabs. |
| <a id="d09-23"></a>`D09-23` | Spherical Harmonics (SH) degree-3 progressive curriculum (L=0 → 3) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Gating SH degrees via TrainControlUniforms cuts early backward bandwidth by 4x and reduces floaters in geometry-first phases. |
| <a id="d09-24"></a>`D09-24` | Deferred shading visibility-buffer autodiff (visbuffer_autodiff.rs) | `ADOPT_DIRECT` | `etalon-render` | **9/10** | Already live in etalon-render; differentiates BRDF/material parameters only on visible primary-hit pixels without re-running rasterization. |
| <a id="d09-25"></a>`D09-25` | Generalized Gaussian kernels exp(-λ((x-μ)^T Σ^-1 (x-μ))^(n/2)) ([3DGUT](https://arxiv.org/html/2412.12507v2)) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **7/10** | Provides sharper edge falloff with lower splat count; compiles power-exponent math safely under DiffRewriteLegality. |
| <a id="d09-26"></a>`D09-26` | Opacity-regularized L1 sparsity penalty for dead-splat harvesting | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Drives redundant SURF1 opacities below threshold so fixed-slab MCMC relocation recycles them into under-reconstructed detail zones. |
| <a id="d09-27"></a>`D09-27` | Scale anisotropy clamping preventing needle-like degenerate 3D Gaussians | `ADOPT_DIRECT` | `etalon-train` | **7/10** | Bounds max(s)/min(s) inside the fused Adam/Muon epilogue, keeping projected ellipses numerically well-conditioned for AccuTile. |
| <a id="d09-28"></a>`D09-28` | Multi-scale mip-filtered anti-aliasing splat covariance dilation | `ADAPT_TO_ARENA_IR` | `etalon-render` | **8/10** | Adds 0.3 px^2 isotropic low-pass variance + screen-space opacity compensation to eliminate aliasing across zoomed .10d LOD transitions. |
| <a id="d09-29"></a>`D09-29` | Fused dL/dRGB -> dL/dSH backward using warp-subgroup butterfly reductions | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Reduces register pressure to <= 40 VGPRs (>= 6 waves/SIMD) matching etalon-forge's portable subgroupAdd lowering. |
| <a id="d09-30"></a>`D09-30` | Checkpointed ray-marching depth bracket cache ([t_near, t_far]) per tile | `ADOPT_DIRECT` | `etalon-render` | **8/10** | Reuses coarse SDFB brick bounds to shrink sphere-tracing iteration counts below the H1 <= 31-step limit. |
| <a id="d09-31"></a>`D09-31` | Zero-copy VulkanCudaInterop timeline-semaphore sharing between ntc_gs_autodiff & .emf | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Shares rendered spectral radiance tensors directly in VRAM between Vulkan rasterizers and CUDA etalon-train loss kernels. |
| <a id="d09-32"></a>`D09-32` | Quaternion-exponent parameterization for SO(3) splat rotations | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Avoids gimbal lock and renormalizes unit quaternions in-place inside the optimizer epilogue at minimal ALU cost. |
| <a id="d09-33"></a>`D09-33` | Depth-distortion loss preventing multi-layered floaters in 2DGS | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Computes pairwise transmittance-weighted depth spread in O(1) per pixel using running prefix sums in registers during forward rasterization. |
| <a id="d09-34"></a>`D09-34` | Spectral-band Fresnel conductor complex IOR (n, k) differentiable fitting | `ADOPT_DIRECT` | `etalon-forge` | **7/10** | Parameterizes metallic surfaces in .m64 directly across physical wavelengths so 589 nm sodium sweeps remain physically consistent. |
| <a id="d09-35"></a>`D09-35` | Sparse tile-active mask skipping fully opaque/empty pixels in backward | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Early-outs tiles with T_final > 0.999 or zero dL/dI via `__ballot_sync`, cutting backward FLOPs on sky/background regions. |
| <a id="d09-36"></a>`D09-36` | Multi-view Huber photometric loss replacing raw L1/L2 on HDR .emf | `ADOPT_DIRECT` | `etalon-train` | **7/10** | Prevents specular glint outliers from exploding splat gradients during early FP8/BF16 training epochs. |
| <a id="d09-37"></a>`D09-37` | Progressive resolution curriculum (0.25x -> 0.5x -> 1.0x) inside G1 buckets | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Packs 4× more views per micro-batch initially using 3 static resolution graph configs with zero reallocation. |
| <a id="d09-38"></a>`D09-38` | Per-pixel finite-difference holo_evaluate_normal inside training backward | `ALREADY_SUPERSEDED` | `etalon-forge` | **2/10** | 4-tap finite differences add noise and 4× evals; superseded by analytical ForgeDiff spatial gradient g = ∇\_p f(p\*). |
| <a id="d09-39"></a>`D09-39` | Dynamic clone_and_split() GPU buffer reallocation mid-optimization | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Fragments VRAM, forces host sync, and invalidates captured CUgraphExec pointers; use fixed-slab MCMC relocation instead. |
| <a id="d09-40"></a>`D09-40` | Per-pixel naive global atomicAdd horizon contention during 3DGS backward | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Serializes thousands of threads onto hot large-splat memory addresses, killing occupancy and risking WDDM TDR timeouts. |
| <a id="d09-41"></a>`D09-41` | Unrolling < 32-step sphere-tracing loop into full AD tape | `REJECT_HINDERANCE` | `etalon-forge` | **1/10** | Yields 0.0 silhouette gradients on discontinuous discard hits and balloons VGPR pressure > 96; superseded by O(1) IFT + Cone-AA. |
| <a id="d09-42"></a>`D09-42` | Baked sRGB view-dependent MLP hiding non-physical metamerism | `REJECT_HINDERANCE` | `synth-gamification` | **2/10** | Fails 589 nm sodium illuminant sweeps and violates Q42EMF64 spectral passivity (α + ρ + τ <= 1). |
| <a id="d09-43"></a>`D09-43` | Storing full 3D dense radiance volume (512^3 FP32 = 512 MB/band) in VRAM | `ALREADY_SUPERSEDED` | `etalon-render` | **2/10** | Dominated by 8^3 narrow-band .10d SDFB bricks and 32B SURF1 surfels, saving > 10x memory bandwidth. |
| <a id="d09-44"></a>`D09-44` | PyTorch diff-gaussian-rasterization Python/C++ extension binding | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Reintroduces C++/Python/NVCC build lock-in, breaks cross-vendor Vulkan/Metal lowering, and violates pure-Rust zero-Torch policy. |
| <a id="d09-45"></a>`D09-45` | Unbounded cuMemAlloc per-frame scratch for radix sort keys | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Breaks static EtalonDeviceArena memory coloring and stalls execution under WDDM memory pressure. |
| <a id="d09-46"></a>`D09-46` | Adding custom Gaussian/raymarch AST nodes directly inside etalon/prism | `REJECT_HINDERANCE` | `prism` | **1/10** | Violates the untouched #![no_std], #![forbid(unsafe_code)] WebGPU safe-boundary rule; all AD nodes belong in etalon-forge. |
| <a id="d09-47"></a>`D09-47` | Full per-view unclipped Hessian matrix storage for 3DGS pruning | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Quadratic O(N^2) HBM blowup instantly OOMs H3/H4 GPUs; use diagonal diag(J^T J) accumulators instead. |
| <a id="d09-48"></a>`D09-48` | Offline CPU MarchingCubes mesh extraction inside every training step | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | PCIe transfer and CPU meshing add 100+ ms/step, destroying interactive Aether 60 Hz preview and G1 throughput. |
| <a id="d09-49"></a>`D09-49` | Unnormalized RGB L2 loss ignoring HDR tone-curve clipping on bright sunlight | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Already superseded by linear spectral .emf Huber loss + VIS_ONLY standpoint firewall. |
| <a id="d09-50"></a>`D09-50` | Fixed-camera-only pinhole EWA Jacobian approximation | `ALREADY_SUPERSEDED` | `etalon-render` | **3/10** | Causes severe distortion artifacts on wide-angle/rolling-shutter mobile captures; superseded by 3DGUT unscented sigma points. |

---

**Navigation:** [← D08](d08-differentiable-neuro-symbolic-logic-grammar.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D10 →](d10-differentiable-multiphysics-pdes-biomechanics.md)
