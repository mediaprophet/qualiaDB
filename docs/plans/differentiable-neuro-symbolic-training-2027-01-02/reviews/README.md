# Differentiable Neuro-Symbolic Training (`v2.1`) — Independent Wave Audit & Red-Team Reviews

Copyright (c) 2026–2027 Timothy Charles Holborn — CC BY-NC-ND 4.0 (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

This directory stores mandatory separation-of-duties audit and adversarial red-team reports emitted by `TRN-AUD-W0`..`TRN-AUD-W5`, `TRN-AUD-FINAL`, and `TRN-ADV-REDTEAM` during execution of [`../work-packets.json`](../work-packets.json) on branch `0.0.41.9`.

## Required Review Artifacts

| Gate ID | Target Report File | Scope |
| :--- | :--- | :--- |
| `TRN-AUD-W0` | `wave-0-audit.md` | `TRN-WP00` (`#![no_std]` `#[repr(C)]` ABIs, 4 upward hooks, `H0` fail-closed & WDDM/CUDA probes, module stubs) |
| `TRN-AUD-W1` | `wave-1-audit.md` | `TRN-WP01`..`TRN-WP06` (4-phase Forge IR, `3.60 GiB` 8-region `EtalonDeviceArena`, `64 TiB` `.p64`/`.p64b`, codecs) |
| `TRN-AUD-W2` | `wave-2-mvp-zero-torch-audit.md` | `TRN-WP07`..`TRN-WP14` (`sm_80..sm_120` `.efatbin`, `G1/G2/G3`, Kahan/NorMuon, FA/GDN/MoE, `.qar` archive & deletion of `synth_forge_train.py`) |
| `TRN-AUD-W3` | `wave-3-audit.md` | `TRN-WP15`..`TRN-WP22` (`AnvilIoPipeline`, `ForgeLogLogic`, `0.65 µs` `Q42LEX`, `K`-`OLoRA`/`BLT-D`, `.10d` IFT, `MCMC-3DGS`, `Revolve`) |
| `TRN-AUD-W4` | `wave-4-audit.md` | `TRN-WP23`..`TRN-WP28` (`DMoS` `< 1.5 ms` pager, Rung-4 anti-cheat RLVR, JumpReLU SAEs/`LEACE`, live `.vibe` + `60 FPS` HUD, `L6` CPKS/DICOM) |
| `TRN-AUD-W5` | `wave-5-audit.md` | `TRN-WP29`..`TRN-WP35` (`AnvilCollective`, `DiLoCo`/`DeMo`, `< 3.5 ms` `M31` Circle-STARK PoUW, `40`-bit CRT `BfvEngine` Sanctuary DP) |
| `TRN-AUD-FINAL` | `wave-6-final-audit.md` | `TRN-WP36` + full `L0`–`L5` stack (`Gate 1`–`Gate 8` scorecard, `< 500` LOC/file, `0` `prism` diff, `research_triage_1050.q42`) |
| `TRN-ADV-REDTEAM` | `adversarial-redteam-report.md` | Black-box exploit campaign across cache/TMEM, Rung-4 metamers/porcupines/trojans, `M31`/Byzantine PoUW, Sanctuary duress/PHI/BFV, and WDDM TDR |
