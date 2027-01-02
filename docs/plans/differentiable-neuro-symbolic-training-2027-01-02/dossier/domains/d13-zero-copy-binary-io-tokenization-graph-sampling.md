# Domain 13 (`D13`): Zero-Copy Binary I/O, Tokenization & Graph Sampling (`D13-01` .. `D13-50`)

**Navigation:** [← D12](d12-data-curricula-token-selection-distillation.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D14 →](d14-mechanistic-interpretability-concept-binding-steering.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D13` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D13-01` .. `D13-50`) |
| **`ADOPT_DIRECT`** | **`28`** (`56%`) |
| **`ADAPT_TO_ARENA_IR`** | **`8`** (`16%`) |
| **`ALREADY_SUPERSEDED`** | `4` (`8%`) |
| **`REJECT_HINDERANCE`** | `10` (`20%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`36` / `50`** (`72%`) |
| **Mean Architectural Impact Score** | **`6.82 / 10`** (`9` rated `10/10`, `25` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (20), `etalon-model-io` (10), `etalon-model` (9), `qualia-core-db` (6), `vibe` (1), `etalon-nquin` (1), `qap-compiler` (1), `hmc-kit` (1), `synth-colab` (1) |

---

## Top 3 Domain 13 Breakthroughs

1. **3-Tier Cross-Platform AnvilIoPipeline (40,960 B LZ4 .q42 + 4,096 B QBDL v1):** mmap + parallel AVX2/NEON lz4_flex (> 10 GB/s across 4 cores) into AnvilPinnedRing strips 160B headers into coalesced 850 × 48 B NQuinWire slabs, with opt-in io_uring/IoRing and Apple MTLStorageModeShared. Works identically on Windows, Linux, macOS, and Colab with zero cuFile assumption.
2. **Path C2 Q42LEX Vocabulary Pruning (60%–75%) + CBOR-LD 0xD9 0x0501 AST Streaming:** Cuts LM-head/embedding VRAM and compute by 60%–75% while bypassing UTF-8 lexing entirely, keeping prism untouched and preserving exact BCP-47/Indigenous tags.
3. **Zero-RAM Feistel Shuffling + MariusGNN Partition Buffering:** Provides exact bijective multi-epoch permutations in 4 integer rounds (0 B index RAM) and cuts NVMe SuperBlock reads 3×–6× inside static EtalonDeviceArena memory.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Assuming Uncompressed 4 KB .q42 Raw cuFile Disk DMA:** .q42 v3/v4 stores variable-length lz4_flex-compressed 40,960 B SuperBlocks (and cuFile is absent on Windows/macOS/Colab). Raw DMA feeds compressed garbage straight into GpuNQuinSieve, corrupting training data silently or faulting parity checks.
2. **Python DataLoader Multiprocessing Pickling:** Spawns duplicate interpreter processes, burns host RAM via pickle IPC copies, introduces GIL jitter bubbles that stall G1 launches, and breaches CWE-502 safety invariants.

## Global Top-50 Priority Backlog Anchors Originating in D13

- **Rank #10** (`W2`, `D05-08`, `D05-04`, `D13-17`): SparseCoalescedGradRing + SCONE/Q42LEX Contextual N-Gram Offloading Over ExpertResidency & PleNvmeReader → *etalon-train, etalon-inference*
- **Rank #24** (`W1–W3`, `D13-06`, `D13-01`, `D13-05`): 3-Tier AnvilIoPipeline (40,960 B SIMD-LZ4 .q42 + BETA Cyclic Partition Order) + Q42LEX Path C2 Vocab Pruning → *etalon-train, etalon-model-io*
- **Rank #48** (`W3–W4`, `D13-02`, `D13-03`): Entropy-Patched Byte Latent Slabs (BLT-D) for Oral Mother Tongues + Clean-Room GPU Warp-Cooperative LZ4 Fallback → *etalon-model, etalon-train*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D13-01` .. `D13-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d13-01"></a>`D13-01` | MariusGNN BETA cyclic partition-buffer scheduling ([Waleffe et al. 2023](https://arxiv.org/abs/2202.02365)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **10/10** | Adapts disk-based partition buffer reuse to 40,960 B .q42 QualiaSuperBlocks, cutting NVMe reads 3x–6x during graph epochs. |
| <a id="d13-02"></a>`D13-02` | Fast Byte Latent Transformer (BLT / BLT-D) entropy-patched byte slabs ([Pagnoni et al. 2024](https://arxiv.org/abs/2412.09871), [BLT-D 2026](https://arxiv.org/pdf/2605.08044)) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **9/10** | Dynamic byte patches serve orthography-free oral Indigenous languages cleanly while BLT-D cuts decode bandwidth > 50%. |
| <a id="d13-03"></a>`D13-03` | Clean-room GPU warp-cooperative LZ4 SuperBlock decompression ([nvCOMPDx pattern](https://docs.nvidia.com/cuda/nvcompdx/0.1.1/examples/lz4_examples.html)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Decompresses lz4_flex 40,960 B .q42 blocks directly in VRAM/SLM with fused CRC-32C + 5-field NQuin XOR parity verification. |
| <a id="d13-04"></a>`D13-04` | CBOR-LD 0xD9 0x0501 zero-parse .vibe AST binary episode streaming (spec v2.0 §2.2) | `ADOPT_DIRECT` | `vibe` | **10/10** | Streams pre-tokenized binary AST nodes directly into AnvilPinnedRing with zero UTF-8 lexing or JSON parsing overhead. |
| <a id="d13-05"></a>`D13-05` | Q42LEX 64-bit q_hash dual-indexed vocabulary & Path C2 60%–75% pruning (token_id_remap.cborld) | `ADOPT_DIRECT` | `etalon-model` | **10/10** | Prunes chat-slop embeddings (-60%..75% LM-head FLOPs) while preserving @prefix, aura, pulse, and BCP-47 mother-tongue tags. |
| <a id="d13-06"></a>`D13-06` | Tier IO-1 ModelLease read-only mmap + parallel AVX2/NEON lz4_flex → 40,960 B AnvilPinnedRing | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Default cross-platform loader (> 10 GB/s across 4 cores) streaming stripped 850 × 48 B NQuinWire slabs on Windows/Linux/Colab. |
| <a id="d13-07"></a>`D13-07` | Tier IO-2 4,096 B QBDL v1 .hmc Chronicle page cache via Windows IoRing / Linux io_uring | `ADOPT_DIRECT` | `etalon-model-io` | **9/10** | Keeps uncompressed hot cohorts separate from 64 KiB HMC1 hmc-kit micro-crests, enabling async zero-copy direct storage reads. |
| <a id="d13-08"></a>`D13-08` | Tier IO-3 Apple Metal MTLStorageModeShared zero-copy unified-memory ring (spec v2.0 §7.1) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Decompresses .q42 SuperBlocks directly into GPU-visible unified RAM on Apple Silicon/APUs with zero H2D DMA copy. |
| <a id="d13-09"></a>`D13-09` | NQuinSchemaTag disambiguating 5-field parity quins vs qualia-vault epoch quins (spec v2.0 §7.1) | `ADOPT_DIRECT` | `qualia-core-db` | **9/10** | Prevents silent binary misinterpretation inside GPU sieves by tagging every AnvilPinnedRing slab header explicitly. |
| <a id="d13-10"></a>`D13-10` | Zarr v3 sharded 3D/4D scientific/DICOM datacube streaming ([ZEP0009 / Zarr v3](https://zarr.dev/zeps/draft/ZEP0009.html)) | `ADAPT_TO_ARENA_IR` | `etalon-model-io` | **9/10** | Pure-Rust chunk/shard decoding streams zero-PHI 3D CT/MRI/climate slabs directly into fixed EtalonDeviceArena pages. |
| <a id="d13-11"></a>`D13-11` | On-GPU CSR GpuNQuinSieve k-hop neighborhood sampling (spec v2.0 §2.3) | `ADOPT_DIRECT` | `etalon-nquin` | **9/10** | Samples typed qrel:\* subgraphs directly in VRAM without CPU-side DGL/PyG graph serialization. |
| <a id="d13-12"></a>`D13-12` | BPE-Dropout morphological robustness ([Provilkov et al. 2020](https://arxiv.org/abs/1910.13267)) | `ADOPT_DIRECT` | `etalon-model` | **8/10** | Random merge dropping (p=0.1) during training improves low-resource/Indigenous mother-tongue generalization (+2–3 BLEU). |
| <a id="d13-13"></a>`D13-13` | Deterministic multi-epoch Feistel permutation shuffling (zero index-array RAM) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Computes bijective perm(i) in 4 integer rounds (0 B host RAM even for 100M+ NQuin rows) with perfect replay determinism. |
| <a id="d13-14"></a>`D13-14` | P64_FLAG_PAGE_INDEXED_OFFSETS scaling .p64 single-file capacity 4 GiB -> 64 TiB (spec v2.0 §8.2) | `ADOPT_DIRECT` | `etalon-model` | **10/10** | Shifts blob_offset by 16 KiB page_size without altering the 64-byte P64TensorEntry ABI, mutually exclusive with LAYER_PACK. |
| <a id="d13-15"></a>`D13-15` | P64BasisSlab (.p64b) binary orthonormal basis container retiring `*_trunk_basis.pt` | `ADOPT_DIRECT` | `etalon-model` | **9/10** | 64B-aligned ML-DSA-65-signed dual FP32+Q16.16 basis slab eliminating CWE-502 Python pickle risks entirely. |
| <a id="d13-16"></a>`D13-16` | Pure-Rust multi-shard SafeTensors zero-copy ModelLease reader/writer (<= 64 MiB header) | `ADOPT_DIRECT` | `etalon-model-io` | **9/10** | Bypasses torch.load / pickle completely and validates tensor bounds against file length before mapping. |
| <a id="d13-17"></a>`D13-17` | PleNvmeReader + SparseCoalescedGradRing for 30B+ PLE n-gram rows (spec v2.0 §6.5) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Deduplicates active n-gram row IDs on GPU via GpuRadixSorter and streams sparse (row_id, grad) updates asynchronously to NVMe. |
| <a id="d13-18"></a>`D13-18` | Double-buffered AnvilPinnedRing overlap (prefetch_stream ‖ compute stream) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Completely hides PCIe H2D DMA latency behind forward/backward Tensor Core execution on G1 buckets. |
| <a id="d13-19"></a>`D13-19` | FLAG_SANCTUARY = 0x0040 preflight header gate inside AnvilIoPipeline | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Hard-blocks Sanctuary .q42 blocks from ever entering Posture P2 commons or PoUW streaming pipelines. |
| <a id="d13-20"></a>`D13-20` | SHA3-256 volume Merkle root + per-block CRC-32C + 5-field XOR parity checks | `ADOPT_DIRECT` | `qualia-core-db` | **9/10** | Detects silent bit-rot or adversarial chunk tampering on NVMe/Q-CDN reads before gradients touch model weights. |
| <a id="d13-21"></a>`D13-21` | Zero-copy GGUF v2/v3 quantized & LoRA reader/writer in pure Rust | `ADOPT_DIRECT` | `etalon-model-io` | **8/10** | Retires save_pretrained_gguf in synth_forge_train.py, enabling direct desktop/mobile inference deployment. |
| <a id="d13-22"></a>`D13-22` | Fixed-size 160 B header stripping into aligned 850 × 48 B NQuinWire GPU slabs | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Guarantees coalesced 128-byte warp memory transactions during GpuNQuinSieve scans. |
| <a id="d13-23"></a>`D13-23` | Pure-Rust tokenizer.json SentencePiece-BPE / Tiktoken-BPE / Unigram engine | `ADOPT_DIRECT` | `etalon-model` | **9/10** | Removes Python tokenizers/transformers dependency and runs lock-free across Rayon host worker pools. |
| <a id="d13-24"></a>`D13-24` | Bounded deterministic ONNX subset importer → AnvilNpuGraph | `ADAPT_TO_ARENA_IR` | `etalon-model-io` | **7/10** | Accepts static-shape operator subsets only, rejecting dynamic control-flow nodes that would break arena coloring. |
| <a id="d13-25"></a>`D13-25` | Asynchronous io_uring registered fixed-buffer file descriptors on Linux/Colab | `ADOPT_DIRECT` | `etalon-model-io` | **8/10** | Eliminates per-read syscall and kernel buffer-mapping overhead when streaming multi-GB QBDL Chronicles. |
| <a id="d13-26"></a>`D13-26` | Q-CDN byte-range resumable QBDL v1 .hmc streaming (collect != activate) | `ADOPT_DIRECT` | `qualia-core-db` | **8/10** | Downloads DMoS .p64 Matryoshka LoD 3 prefixes first without touching active runtime slots until verified. |
| <a id="d13-27"></a>`D13-27` | Static cu_seqlens 1D ragged packing (T_bucket ∈ {1024..16384}, < 3% slack) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Achieves zero padding FLOPs on variable-length .q42 subgraphs and .vibe episodes using only 5 cached G1 graphs. |
| <a id="d13-28"></a>`D13-28` | Space/Unicode-normalized prefix caching for multilingual BCP-47 tags | `ADOPT_DIRECT` | `etalon-model` | **7/10** | Preserves exact diacritics and combining marks for oral/Indigenous documentation corpora without NFKC data loss. |
| <a id="d13-29"></a>`D13-29` | GPU-side bitshuffle + LZ4 pre-filtering for dense .m64/DICOM scientific arrays | `ADAPT_TO_ARENA_IR` | `etalon-model-io` | **8/10** | Improves compression ratios 2x–4x on smooth floating-point scientific grids (aligned with ESRF BSLZ4 findings in [Wright 2021](https://www.hdfgroup.org/wp-content/uploads/2021/07/Jon_Wright_bslz4decoders.pdf)). |
| <a id="d13-30"></a>`D13-30` | MariusGNN COMET edge-bucket ordering for link-prediction epochs ([arXiv:2202.02365](https://arxiv.org/html/2202.02365v2)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Maximizes temporal locality when pairing .q42 source/target partition blocks inside limited host RAM. |
| <a id="d13-31"></a>`D13-31` | Page-aligned 64 B .qap/.qar container header verification via QECP-87 | `ADOPT_DIRECT` | `qap-compiler` | **9/10** | Fails closed unless hybrid SHA-256 + Ed25519 + ML-DSA-87 signatures match before loading any training dataset package. |
| <a id="d13-32"></a>`D13-32` | Zero-heap ZeroizeOnDrop scrubbing of AnvilPinnedRing host DMA slots | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Clears sensitive Posture P1 Sanctuary data from pinned host pages before transitioning contexts to Posture P2. |
| <a id="d13-33"></a>`D13-33` | Explicit doc_id[T_bucket] masking array packed alongside cu_seqlens | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Prevents cross-document attention leakage in FlashAttention-Varlen and resets GatedDeltaNet recurrent states on-GPU. |
| <a id="d13-34"></a>`D13-34` | 16 KiB-aligned specialist frame paging table for DMoS hot-swap (slot_page_table) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Enables < 1.5 ms LoD 3 specialist DMA swaps inside pre-carved EtalonDeviceArena slots with zero recapture. |
| <a id="d13-35"></a>`D13-35` | Inline BIDX bloom-filter skipping for predicate-filtered .q42 curricula | `ADOPT_DIRECT` | `qualia-core-db` | **8/10** | Skips irrelevant compressed 40,960 B SuperBlocks before spending CPU/GPU LZ4 decompression cycles. |
| <a id="d13-36"></a>`D13-36` | Opt-in Linux datacenter cuFile GPUDirect Storage for uncompressed QBDL v1 | `ADAPT_TO_ARENA_IR` | `etalon-model-io` | **7/10** | Optional accelerator on H5 Linux servers only; never assumed on Windows, macOS, or standard Colab VMs. |
| <a id="d13-37"></a>`D13-37` | Python DataLoader multiprocessing pickle workers (num_workers=8) | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | GIL contention, IPC serialization, copy-on-write RAM bloat, and Python crashes; superseded by AnvilIoPipeline. |
| <a id="d13-38"></a>`D13-38` | Assuming uncompressed 4 KB .q42 raw cuFile disk DMA into GPU sieves | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | .q42 v3/v4 stores variable-length lz4_flex-compressed 40,960 B blocks; raw DMA feeds compressed LZ4 garbage straight to CUDA kernels. |
| <a id="d13-39"></a>`D13-39` | Loading .pt / torch.load Python pickle checkpoints (CWE-502) | `REJECT_HINDERANCE` | `etalon-model-io` | **1/10** | Arbitrary code-execution vulnerability banned across the entire QualiaDB ecosystem; use SafeTensors/.p64/.p64b. |
| <a id="d13-40"></a>`D13-40` | Using hmc-kit (HMC1 64 KiB micro-crest) as a .p64 cartridge streamer | `REJECT_HINDERANCE` | `hmc-kit` | **1/10** | hmc-kit enforces TIER_B_HMC_CREST_MAX_BYTES = 65,536 and fails closed on .p64 cartridges; use QBDL v1 .hmc. |
| <a id="d13-41"></a>`D13-41` | Right-padding variable-length sequences to max_seq_len in every batch | `ALREADY_SUPERSEDED` | `etalon-train` | **2/10** | Burns 40%–70% of Tensor Core FLOPs on pad tokens; superseded by 1D ragged cu_seqlens packing (G1). |
| <a id="d13-42"></a>`D13-42` | Storing a full 64-bit random shuffle index array in RAM for 100M+ rows | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Wastes 800 MB+ RAM per epoch; superseded by zero-memory deterministic Feistel permutation ciphers. |
| <a id="d13-43"></a>`D13-43` | Runtime JSON/RDF-Turtle text parsing inside the training step loop | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Burns CPU cores and starves GPU streams; precompile into .q42 NQuin48 or CBOR-LD 0xD9 0x0501 offline. |
| <a id="d13-44"></a>`D13-44` | Single-algo SHA-256 manifest verification for Colab .qap downloads | `REJECT_HINDERANCE` | `synth-colab` | **1/10** | Violates single_algorithm_is_enough == false policy; must verify hybrid QECP-87 (SHA-256 + Ed25519 + ML-DSA-87). |
| <a id="d13-45"></a>`D13-45` | Unvalidated SafeTensors JSON header allocation (DoS / OOM risk) | `REJECT_HINDERANCE` | `etalon-model-io` | **2/10** | Untrusted headers must be hard-capped at <= 64 MiB with offset-bounds verification prior to mmap. |
| <a id="d13-46"></a>`D13-46` | Treating qualia-vault epoch quins as 5-field parity quins without tag checks | `REJECT_HINDERANCE` | `qualia-core-db` | **1/10** | Silently corrupts XOR parity verification and timestamp fields; always enforce NQuinSchemaTag. |
| <a id="d13-47"></a>`D13-47` | Synchronous blocking cuMemcpyHtoD on default stream per micro-batch | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Stalls GPU SM pipelines completely between batches; always overlap via prefetch_stream and AnvilPinnedRing. |
| <a id="d13-48"></a>`D13-48` | Mixing P64_FLAG_PAGE_INDEXED_OFFSETS with P64_FLAG_LAYER_PACK | `REJECT_HINDERANCE` | `etalon-model` | **1/10** | Mutually exclusive offset semantics cause out-of-bounds tensor reads; must fail closed at header validation. |
| <a id="d13-49"></a>`D13-49` | Uncompressed CSV/Parquet storage of .q42 NQuin graphs for training | `ALREADY_SUPERSEDED` | `qualia-core-db` | **3/10** | Loses 3x–5x compression, Merkle roots, and zero-copy 48B alignment; superseded by .q42 v3/v4. |
| <a id="d13-50"></a>`D13-50` | Naive whitespace-only splitting for orthography-free oral Indigenous languages | `ALREADY_SUPERSEDED` | `etalon-model` | **2/10** | Fails when word boundaries do not exist; superseded by BLT dynamic entropy-patched byte slabs. |

---

**Navigation:** [← D12](d12-data-curricula-token-selection-distillation.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D14 →](d14-mechanistic-interpretability-concept-binding-steering.md)
