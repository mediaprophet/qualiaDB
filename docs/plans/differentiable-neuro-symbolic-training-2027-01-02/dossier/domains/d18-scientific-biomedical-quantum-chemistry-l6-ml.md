# Domain 18 (`D18`): Scientific, Biomedical & Quantum-Chemistry (L6) ML (`D18-01` .. `D18-50`)

**Navigation:** [← D17](d17-privacy-preserving-airlocked-local-personalization.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D19 →](d19-hardware-specific-lowering-desktop-coexistence.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D18` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D18-01` .. `D18-50`) |
| **`ADOPT_DIRECT`** | **`27`** (`54%`) |
| **`ADAPT_TO_ARENA_IR`** | **`13`** (`26%`) |
| **`ALREADY_SUPERSEDED`** | `2` (`4%`) |
| **`REJECT_HINDERANCE`** | `8` (`16%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`40` / `50`** (`80%`) |
| **Mean Architectural Impact Score** | **`7.22 / 10`** (`3` rated `10/10`, `24` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (12), `qualia-sci-libs` (12), `etalon-forge` (8), `qualia-medical` (5), `qualia-audio` (3), `qualia-vision` (2), `qualia-solvers` (2), `etalon-sim` (2), `qualia-core-db` (2), `qualia-q-forge` (1), `etalon-model-io` (1) |

---

## Top 3 Domain 18 Breakthroughs

1. **Strictly Local Allegro + Cl(3,0,1) GATr Equivariant Layers (D18-01, D18-03):** Allegro keeps all tensor products strictly inside cutoff r_c (O(N·k_nbr) memory, zero halo-message graph breaks across H6), while GATr embeds .10d SKL2 points, lines, and planes into 16-component G(3,0,1) multivectors typed by CoordFrame and SiExponents in ForgePointwiseIR.
2. **Constraint-Satisfying Neural DFT + Implicit DIIS SCF Adjoints (D18-06, D18-08, D18-10):** Couples exact-limit XC functionals (F_xc bounded to Lieb-Oxford/UEG) to pure-Rust Obara-Saika/Rys integrals (ZeroHeapMatrix). Solving the implicit KKT/Fock fixed-point adjoint (∂L/∂θ) = −(∂L/∂n)(∂F/∂n)⁻¹(∂F/∂θ) cuts SCF tape memory **50×** (O(1) vs unrolled T=50 iterations) while hitting 10⁻⁸ Ha precision in DF64/FP64.
3. **Fail-Closed Rust DICOM Part-10 + Differentiable Macenko Stain Normalization (D18-11, D18-13):** Zero-PHI stripping happens strictly before DMA staging into AnvilPinnedRing, while Beer-Lambert optical density OD = −log₁₀(I/I_0) stain separation runs fused on GPU inside ForgePointwiseIR, eliminating Python pydicom/CPU preprocessing stalls.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Unconstrained Black-Box DFT MLPs (D18-43):** Dropping exact physical asymptotes (Lieb-Oxford, uniform electron gas) produces smooth validation loss on small molecules but triggers unphysical SCF density collapse and divergence outside the training set.
2. **Lazy Python DICOM PHI Stripping (D18-44):** Loading raw hospital DICOMs into Python RAM / GPU staging buffers before scrubbing exposes PHI to swap, crash dumps, and un-zeroized shared arenas—violating Sanctuary custody fail-closed rules.

## Global Top-50 Priority Backlog Anchors Originating in D18

- **Rank #36** (`W4`, `D18-03`, `D18-06`, `D18-07`, `D18-08`, `D18-10`): Allegro Local Edge-Equivariant Potentials + Pure-Rust Differentiable DFT XC Coupled to Implicit DIIS SCF (10^-8 Ha) → *qualia-sci-libs, etalon-forge*
- **Rank #47** (`W4`, `D18-11`, `D18-13`, `D18-14`): Zero-PHI 3D DICOM Part-10 Volumetric Adapters + Differentiable Macenko Stain Invariance + Consent-Gated rPPG → *qualia-medical, qualia-vision*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D18-01` .. `D18-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d18-01"></a>`D18-01` | Projective/Clifford Geometric Algebra Cl(3,0,1) Transformer / GATr ([Brehmer et al. NeurIPS 2023](https://arxiv.org/abs/2305.18415)) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **9/10** | Lower 16-component G(3,0,1) multivector products directly into ForgePointwiseIR with CoordFrame type safety for .10d SKL2 6-DoF physics. |
| <a id="d18-02"></a>`D18-02` | MACE higher-order body-ordered equivariant potentials ([Batatia et al. NeurIPS 2022](https://arxiv.org/abs/2206.07697)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Compiles 4-body atomic cluster expansions into fused 1-hop G1 kernels, shrinking message-passing depth and VRAM bandwidth on L6QuantumPhysics workloads. |
| <a id="d18-03"></a>`D18-03` | Allegro strictly local edge-equivariant potentials ([Musaelian et al. 2022/2023](https://arxiv.org/abs/2204.05249)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Strictly local neighbor cutoff avoids multi-hop halo-exchange graph breaks across H6 GPUs and maps cleanly to fixed-tile EtalonDeviceArena neighbor lists. |
| <a id="d18-04"></a>`D18-04` | NequIP E(3)-equivariant GNN interatomic potentials ([Batzner et al. 2021/2022](https://arxiv.org/abs/2101.03164)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Excellent data efficiency for small DFT datasets; fuse Clebsch-Gordan tensor products in etalon-forge to avoid scattered Python kernel launches. |
| <a id="d18-05"></a>`D18-05` | EquiformerV2 higher-degree SO(3) spherical-harmonic attention ([Liao et al. ICLR 2024](https://arxiv.org/abs/2306.12059)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Replace full e3nn SO(3) tensor products with SO(2) linear convolutions inside G1 cu_seqlens packed molecular batches for 5× lower FLOPs. |
| <a id="d18-06"></a>`D18-06` | DM21 exact-constraint-guided neural Kohn-Sham DFT functional ([Kirkpatrick et al. Science 2021](https://deepmind.google/blog/simulating-matter-on-the-quantum-scale-with-ai/)) | `ADAPT_TO_ARENA_IR` | `qualia-sci-libs` | **9/10** | Train pure-Rust local/meta-GGA + range-separated XC MLPs obeying fractional-charge/spin physical limits coupled directly to ZeroHeapMatrix SCF grids. |
| <a id="d18-07"></a>`D18-07` | NeuralXC Δ-learning density functionals ([Dick & Fernández-Serra Nat. Commun. 2020](https://pubmed.ncbi.nlm.nih.gov/32665540/)) | `ADOPT_DIRECT` | `qualia-sci-libs` | **9/10** | Adds a compact equivariant correction V_ML = δE_ML/δn(r) atop analytic baseline DFT potentials, keeping SCF convergence fast and physically grounded. |
| <a id="d18-08"></a>`D18-08` | Implicit DIIS/Broyden SCF adjoint differentiation (10⁻⁸ Ha) in qualia-sci-libs (Spec §8.3) | `ADOPT_DIRECT` | `qualia-sci-libs` | **10/10** | Uses Implicit Function Theorem on converged Fock/Kohn-Sham fixed points instead of unrolling 50 SCF iterations, saving 50× tape VRAM. |
| <a id="d18-09"></a>`D18-09` | Differentiable VQE / QGroup parameter-shift & adjoint statevector (qualia-q-forge, Spec §8.3) | `ADOPT_DIRECT` | `qualia-q-forge` | **9/10** | Computes exact analytical energy gradients dE/dθ in reverse-mode statevector passes using static power-of-two EtalonDeviceArena amplitude buffers. |
| <a id="d18-10"></a>`D18-10` | Pure-Rust Obara-Saika / Rys electron-repulsion integrals (ZeroHeapMatrix, Spec §8.3) | `ADOPT_DIRECT` | `qualia-sci-libs` | **9/10** | Eliminates Python/C++ PySCF/libint FFI dependencies and feeds analytical nuclear/basis gradients directly into etalon-train. |
| <a id="d18-11"></a>`D18-11` | Zero-PHI 3D DICOM Part-10 volumetric Swin/MAE adapters (qualia-medical, Spec §8.3) | `ADOPT_DIRECT` | `qualia-medical` | **9/10** | Strips all Part-10 PHI tags inside fail-closed Rust parsers before streaming anonymized 3D patches via AnvilIoPipeline into VaultContainerV2 / Commons adapters. |
| <a id="d18-12"></a>`D18-12` | .10d SDFB volumetric organ-field segmentation adapters (Spec §8.3) | `ADOPT_DIRECT` | `qualia-medical` | **9/10** | Represents anatomical surfaces as narrow-band 8³ SDF bricks differentiated via O(1) IFT + Cone-AA silhouettes for smooth topology-preserving masks. |
| <a id="d18-13"></a>`D18-13` | Differentiable Macenko optical-density stain normalization ([Macenko et al. ISBI 2009](https://www.cs.unc.edu/~mn/sites/default/files/macenko2009.pdf)) | `ADOPT_DIRECT` | `qualia-medical` | **9/10** | Projects RGB histopathology patches into Beer-Lambert optical density OD = −log₁₀(I/I_0) and normalizes stain vectors in ForgePointwiseIR without CPU preprocessing. |
| <a id="d18-14"></a>`D18-14` | BiosenseConsent-gated rPPG & PAD physiological micro-models (CTX_VISION, Spec §8.3) | `ADOPT_DIRECT` | `qualia-vision` | **9/10** | Runs locally on H1/H2 devices under explicit consent leases; outputs are tagged CTX_VISION epistemic claims overridable by human_correct_quin. |
| <a id="d18-15"></a>`D18-15` | Taxonomic & bioacoustic species-call WeightedAedModel (qualia-audio + .qac, Spec §8.3) | `ADOPT_DIRECT` | `qualia-audio` | **9/10** | Differentiable Mel/CQT + .qac v1 pressure-wave embeddings classify living species via directional RDFS/qrel:\* taxonomies with zero owl:Thing. |
| <a id="d18-16"></a>`D18-16` | qualia-solvers 'id-branded rank-2 ReverseTape → Cox survival, GAM, Kalman (Spec §8.3) | `ADOPT_DIRECT` | `qualia-solvers` | **9/10** | Bridges zero-heap econometric/biostatistical tabular solvers into etalon-train without Python lifelines/statsmodels dependencies. |
| <a id="d18-17"></a>`D18-17` | Physical unit-checked PINN conservation via 9-basis SiExponents (Spec §2.3/§5.2) | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Rejects dimensionally inconsistent PDE residuals (e.g., adding force to energy) at compile time inside etalon-forge before a single GPU cycle runs. |
| <a id="d18-18"></a>`D18-18` | Conservative force-field training F = −∇\_R E via nested JVP/VJP | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Guarantees exact energy conservation (zero curl ∇ × F = 0) during MD simulations, preventing runaway thermal heating. |
| <a id="d18-19"></a>`D18-19` | Exact Lieb-Oxford / uniform-electron-gas constraint layers in neural DFT | `ADOPT_DIRECT` | `qualia-sci-libs` | **9/10** | Enforces analytic asymptotic bounds by parameterizing enhancement factors F_xc(s, α) through bounded rational/sigmoid heads. |
| <a id="d18-20"></a>`D18-20` | Exact rotational invariance via distance + angle + dihedral descriptors (SchNet/DimeNet style) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Lightweight fallback on H1/H2 mobile/iGPU devices where full SO(3) spherical harmonics exceed register/SLM budgets. |
| <a id="d18-21"></a>`D18-21` | Differentiable Coulomb / Ewald long-range electrostatics layer | `ADAPT_TO_ARENA_IR` | `qualia-sci-libs` | **8/10** | Complements strictly local Allegro potentials on charged biomolecules and ionic liquids using static FFT grids inside EtalonDeviceArena. |
| <a id="d18-22"></a>`D18-22` | Equivariant CoordFrame augmentation verification harness (NS-WP3) | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Property-tests rotated/reflected test fixtures automatically in synth arena to catch broken equivariance bugs before signing .p64 checkpoints. |
| <a id="d18-23"></a>`D18-23` | Multi-scale .10d L0Continuum..L6QuantumPhysics cross-scale coupling (Spec §3) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Passes coarse-grained energies and .m64 thermal tensors across scales using explicit SI unit conversions without ad-hoc magic scaling factors. |
| <a id="d18-24"></a>`D18-24` | Differentiable radiative-transfer optical-depth loss for .emf tissue/biophotonics | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **8/10** | Enforces Beer-Lambert passivity (α + ρ + τ ≤ 1) on EmfCellRecord64 voxels during inverse optical tomography. |
| <a id="d18-25"></a>`D18-25` | Radiomics shape/texture feature differentiable hooks (qualia-medical) | `ADAPT_TO_ARENA_IR` | `qualia-medical` | **7/10** | Supports explainable biomarker regression bound to Q42LEX clinical terms while avoiding opaque black-box embeddings. |
| <a id="d18-26"></a>`D18-26` | Oral-language orthography-free speech preservation (qualia-audio, Spec §8.3) | `ADOPT_DIRECT` | `qualia-audio` | **9/10** | Pairs differentiable STFT/CQT acoustic units with UNDRIP TK/BC custodianship tags for Indigenous oral languages lacking written corpora. |
| <a id="d18-27"></a>`D18-27` | Differentiable pesq_subset / dnsmos / nisqa perceptual audio losses (Spec §8.3) | `ADAPT_TO_ARENA_IR` | `qualia-audio` | **8/10** | Guides denoising and acoustic restoration inside G1 without external Python perceptual-scoring subprocesses. |
| <a id="d18-28"></a>`D18-28` | Space-weather MHD surrogate FNO over .emf/.m64 Hilbert grids | `ADAPT_TO_ARENA_IR` | `etalon-sim` | **8/10** | Accelerates solar-wind and geomagnetic forecasting via fixed-resolution spectral FFT layers in EtalonDeviceArena. |
| <a id="d18-29"></a>`D18-29` | Differentiable XPBD/Cosserat flora & pyro-botany surrogates (etalon-sim, Spec §8.3) | `ADOPT_DIRECT` | `etalon-sim` | **8/10** | Uses smooth C² IPC contact barriers and 4–6 implicit CG steps to avoid brittle unilateral-contact gradient explosions. |
| <a id="d18-30"></a>`D18-30` | Fixed-size neighbor cell-list hash grid for linear-time atomic graphs | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Replaces dynamic Python ase/scipy.spatial.cKDTree rebuilds with static GPU spatial hashing compatible with G1 CUgraphExec. |
| <a id="d18-31"></a>`D18-31` | Mixed-precision FP64/DF64 atomic coordinate differences + BF16 features | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Reuses etalon-wgsl-forge::df64 for exact displacement vectors r_ij = R_j − R_i so periodic boundary wraps never lose sub-angstrom precision. |
| <a id="d18-32"></a>`D18-32` | Differentiable NMR chemical-shift / IR-spectrum loss heads | `ADAPT_TO_ARENA_IR` | `qualia-sci-libs` | **8/10** | Enables direct experimental-spectroscopy fine-tuning of quantum-chemistry surrogates without regenerating full DFT labels. |
| <a id="d18-33"></a>`D18-33` | Ecological habitat-niche qrel:\* graph neural propagation | `ADOPT_DIRECT` | `qualia-core-db` | **8/10** | Uses directional typed biodiversity relations inside .q42 volumes with zero owl:Thing flattening of living species. |
| <a id="d18-34"></a>`D18-34` | Zarr v3 pure-Rust page-aligned 3D/4D scientific datacube streamer (Spec §8.2) | `ADOPT_DIRECT` | `etalon-model-io` | **9/10** | Streams multi-TB climate, microscopy, and seismic cubes directly into AnvilPinnedRing with zero Python xarray/h5py IPC overhead. |
| <a id="d18-35"></a>`D18-35` | Exact stoichiometric/mass-balance projection layer in chemical kinetics | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Enforces N·dn/dt = 0 element conservation analytically inside ForgePointwiseIR so neural ODEs cannot create or destroy atoms. |
| <a id="d18-36"></a>`D18-36` | Differentiable protein backbone SE(3) frame invariant point attention (AlphaFold2 IPA style) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Maps rigid-body SE(3) frames onto .10d SKL2 6-DoF PGA motors for structural biology adapters without Python dependencies. |
| <a id="d18-37"></a>`D18-37` | Uncertainty-aware heteroscedastic ensemble / energy head for active DFT sampling | `ADOPT_DIRECT` | `qualia-sci-libs` | **8/10** | Flags out-of-distribution molecular conformations to trigger qualia-sci-libs ab-initio re-calculation selectively. |
| <a id="d18-38"></a>`D18-38` | Periodic-boundary minimum-image convention primitive in ForgePointwiseIR | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Handles crystal supercells cleanly across CoordFrame-verified fractional/Cartesian transforms with exact adjoints. |
| <a id="d18-39"></a>`D18-39` | B-spline / Gaussian radial basis function (RBF) LUT precomputation | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Evaluates interatomic radial envelopes via smooth polynomial/LUT kernels in Q16.16 or FP32 with bounded register pressure. |
| <a id="d18-40"></a>`D18-40` | Clinical survival censoring log-likelihood in FP32 log-domain | `ADOPT_DIRECT` | `qualia-solvers` | **8/10** | Prevents underflow on right-censored patient cohorts during Cox proportional-hazards training alongside ForgeLogLogic. |
| <a id="d18-41"></a>`D18-41` | Python RDKit / PySCF / pydicom runtime subprocess bridge in training loop | `ALREADY_SUPERSEDED` | `qualia-sci-libs` | **3/10** | Unnecessary IPC bottleneck and security risk once pure-Rust qualia-sci-libs Obara-Saika/Rys integrals and Part-10 DICOM scrubbers are active. |
| <a id="d18-42"></a>`D18-42` | Generic non-equivariant 3D coordinate MLP for force fields | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Requires 100× more training data and violates rotational/translational conservation; superseded by Allegro, MACE, and GATr. |
| <a id="d18-43"></a>`D18-43` | Unconstrained black-box DFT MLP violating Lieb-Oxford & UEG exact limits | `REJECT_HINDERANCE` | `qualia-sci-libs` | **1/10** | Diverges catastrophically during SCF self-consistency iterations (oscillating/non-convergent electron densities) outside narrow training molecules. |
| <a id="d18-44"></a>`D18-44` | Stripping DICOM PHI lazily in Python *after* loading pixels into GPU VRAM | `REJECT_HINDERANCE` | `qualia-medical` | **1/10** | Leaks patient names/DOBs into host RAM, GPU staging buffers, and debug dumps before scrubbing; must fail-closed inside Rust Part-10 ingestion. |
| <a id="d18-45"></a>`D18-45` | Unrolling 50+ full Kohn-Sham SCF iterations onto an autograd tape | `REJECT_HINDERANCE` | `qualia-sci-libs` | **1/10** | Consumes 50× excess VRAM inside EtalonDeviceArena and suffers exploding/vanishing gradients near metallic band gaps; use implicit DIIS IFT adjoints. |
| <a id="d18-46"></a>`D18-46` | Typing living patients or wildlife species as owl:Thing in biomedical KG training | `REJECT_HINDERANCE` | `qualia-core-db` | **1/10** | Violates QualiaDB's foundational ontological hygiene invariant requiring RDFS/SHACL/directional qrel:\* predicates for living beings. |
| <a id="d18-47"></a>`D18-47` | Non-conservative direct force prediction F\_θ(R) ignoring F = −∇E | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Non-zero curl injects spurious energy during molecular dynamics integration, destabilizing .m64 thermal/materials simulations. |
| <a id="d18-48"></a>`D18-48` | Using raw rPPG biometric outputs as unconsentable identity-verification gate | `REJECT_HINDERANCE` | `qualia-vision` | **1/10** | Violates BiosenseConsent, CTX_VISION epistemic humbleness, and human-agency custody; must allow human_correct_quin override. |
| <a id="d18-49"></a>`D18-49` | Training FP16/BF16 DFT correlation energies directly without FP32/DF64 reduction | `REJECT_HINDERANCE` | `qualia-sci-libs` | **1/10** | Precision floor (10⁻³ Ha) destroys chemical accuracy (1.6×10⁻³ Ha / 1 kcal/mol) and stalls DIIS SCF convergence well above the 10⁻⁸ Ha target. |
| <a id="d18-50"></a>`D18-50` | Materializing O(N²) all-pairs dense attention on 100k-atom .m64 crystals | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Instant OOM inside H3/H4 static arenas; use strictly local cutoff neighbor lists (Allegro) or linear-scaling cell hashing. |

---

**Navigation:** [← D17](d17-privacy-preserving-airlocked-local-personalization.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D19 →](d19-hardware-specific-lowering-desktop-coexistence.md)
