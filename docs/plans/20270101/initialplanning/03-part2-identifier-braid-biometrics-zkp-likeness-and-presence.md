# `03` — Part II Alignment Spec: Identifier Braid, Biometrics, `Q-SPARQL-MM`, Likeness & Presence (§§6–11)

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

**Source Coverage:** `sourcedoc` lines `289–683` (`§§6–11`).  
**Governing Decisions:** [`DEC-02` (existing `0.0.41.7`/`0.0.41.8` reuse)](./01-codebase-alignment-and-divergence-ledger.md#dec-02--crate--repository-topology-reconciliation-main-vs-00418-vs-adr-0001), [`DEC-03` (`AuthBraidAssessment` `u64` mask fix)](./01-codebase-alignment-and-divergence-ledger.md#dec-03--audit--corrections-of-all-eight-reprc-align8-binary-structs), [`DEC-04` (Pure-PQC / Plonky3 `M31`)](./01-codebase-alignment-and-divergence-ledger.md#dec-04--post-quantum--zero-ecc-migration-alignment), [`DEC-05` (`E0..E4`)](./01-codebase-alignment-and-divergence-ledger.md#dec-05--hardware-profile-nomenclature-de-collision-anvilhwprofileh0h5).

> **Major Reuse Discovery:** Gemini assumed `BioSeal`, `KAnonShardView`, `Anchor92`, `Plonky3 M31`, and `.emf` rPPG shaders were unbuilt greenfield work. In reality, **`0.0.41.7` / `0.0.41.8` already shipped substantial foundations across `qualiaDB`, `etalon`, `hypermedia-production`, `poet`, `wellfair`, and `webizen-host`** (`WP-ANCHOR-00..11`, `WIP/docs/PQC-1186-MORPHISMS-AND-VISUAL-PHYSICAL-ANCHOR-ROLLOUT.md`). Always extend these implementations rather than rebuilding them!

---

## 1. §6 — Master Identifier Strand Catalogue (`ID-01`–`ID-33`)

Nine functional families (`F1..F8` + `F2/F6` hybrid `ID-32`), each carrying separate ceilings for **endpoint custody (`Max_Custody_bps`)** and **standalone natural-person presence (`Max_Natural_bps`)**. Note `DEC-03` expands `active_identifier_mask` from `u32` to `u64` so bit `32` (`ID-33`) no longer overflows!

| Family | IDs | Strands & Dual Ceilings (`Custody / Natural` bps) | Actual Codebase Status & Mapping |
| :--- | :--- | :--- | :--- |
| **F1: Crypto Keys** | `ID-01..05` | `01` Cold Vault Root (`9500/1000`, `ML-DSA-65/87` + `SLH-DSA`) · `02` Pairwise `did:qi` (`7500/500`, no `BBS+`) · `03` Ratcheted `ML-KEM-768` + `BLAKE3` 30–300s (`6000/300`) · `04` Plonky3 `M31` RLN (`4000/2200`) · `05` `AgentExecutionVC` (`8000/0`) | `did_qi/*`, `qualia-vault` (`rln_zk.rs` 24-rd Poseidon-M31, `voucher.rs`), `crypto/pq_handshake.rs`. Add `Shake256` HKDF (`DEC-04`) + pure-PQC `ID-01` root. |
| **F2: Semantic Graph** | `ID-06..08` | `06` `did:q42` QRC (`5000/0`) · `07` `.q42`/`.hmc` Merkle lineage (`7200/1500`) · `08` Local epistemic authoring delta (`4500/2800`) | `identity/identifier.rs`, `q42/`, `hmc-kit/src/merkle.rs`, `work-graph`. `ID-08` net-new local analyzer. |
| **F3: Silicon & OS** | `ID-09..12` | `09` Anvil TPM 2.0 / SE (`8500/1200`) · `10` AVF pKVM / Wayland / `mlock` (`7800/800`) · `11` `NodeProfile64` timing (`5500/1800`) · `12` FIDO2/CTAP2 (`8800/5200`; legacy `P-256` downgraded to local entropy gate post-Dec 2027) | `anvil-core` (`NodeProfile64`, `id_fabric.rs`, `crypto_probe.rs`, `host_probe.rs`), `etalon-sense-pcsc`. AVF pKVM binding & CTAP2.2 ML-DSA net-new. |
| **F4: Physical Anchors** | `ID-13..15` | `13` Visual/printed `Anchor128`/`Anchor92` (`7600/4200`) · `14` Optical micro-facet PUF / AirCode (`9000/4800`) · `15` ISO 17049 tactile / cold Shamir card (`9200/5000`) | `hypermedia-production` (`CA-Polar(256,112)` SCL-8, `0xF9AD` $D_4$, `S1–S6`), `poet-aether-ui` (PDF/VT, jacquard, vintage weave PUF). Tactile `ID-15` spec/template work needed. |
| **F5: Ambient Sensors** | `ID-16..21` | `16` Dual-band GNSS + `CB-USRI` (`4800/2000`) · `17` Barometric `dP/dt` (`3500/1600`) · `18` UWB/BLE ToF `< 1.5m` (`7500/3800`) · `19` `.qac` room impulse / 18–22 kHz echo (`6800/3600`) · `20` `.emf` mains-flicker (`6200/3200`) · `21` 100–400 Hz IMU tremor/gait (`4200/4600`) | `etalon-sense-{ble,wifi,cellular,nfc,camera,wasapi,windows-sensors,sdr}`, `qualia-geospatial`. UWB ranging, GNSS OSNMA, and sheaf `dP/dt` / flicker fusion net-new. |
| **F6: Sanctuary Liveness** | `ID-22..25` | `22` Cancelable fuzzy extractor (`8600/5800`) · `23` Active `.emf` / `.qac` liveness (`8400/7800`) · `24` `< 1.5s` accessible HCO (`3000/6800`) · `25` Fitts's-law / keystroke cadence (`4000/4400`) | `bioseal_lwe.rs` (`qualia-vision`), `challenge_pad.rs`, `etalon-render` Live Photon Loop `< 30 ms`. `ID-24`/`ID-25` net-new UI widgets. |
| **F7: Network & Server** | `ID-26..28` | `26` Mutual QUIC `ML-KEM-768` (`7000/0`, `quinn-proto >= 0.11.19`) · `27` `QECP v2` pinned binary (`8200/0`) · `28` Neutrality-safe transport posture (`2000/500`, zero CGNAT/Tor penalty) | `qualia-qdnf` (`quic_pulse.rs`, `session.rs`), `qap-compiler` (add `QECP v2` per `DEC-04`). |
| **F8: Relational VCs** | `ID-29..31, 33` | `29` Co-guardian PQC threshold `m-of-n` (`9000/6500`) · `30` `OrganizationalMandateCredential` (`9200/0` → Class C) · `31` `HumanitarianCommonsVC` / Clinical / Judicial (`9200/0`) · `33` ODRL `LikenessConsentLeaseVC` (`9000/0`) | `qualia-authority` (`bods.rs`, `ubo.rs`, `attestation.rs`), `crypto/pq_sd`, `crypto/verifiable_credential.rs`. Replace legacy `BBS+` references with `pq_sd` + `ML-DSA-65/87`. |
| **F2/F6: Likeness** | `ID-32` | `32` Signed 64B Phonetic-Sensor Likeness Ribbon (`.hmc 0x28`, `8400/7600`) | Net-new container integration on top of `hmc-kit` + `qualia-audio` + `bioseal_lwe.rs` (see §4 below). |

---

## 2. §7 — Sanctuary Biometrics (`BIO-01`–`BIO-18`), `BioSeal` & Sensor Polymorphism

### 2.1 Cancelable LWE `BioSeal` Invariants
- Raw biological templates **never** leave `Sphere::Selfhood` or get persisted in plaintext (SHACL enforced on `0.0.41.7` by `natural-order-biometrics.shacl.n3`: forbids `owl:Thing` on `NaturalPerson` and forbids `vendorIssuer` / `rawTemplateExportPermitted: true` on `BiometricEndowment`).
- Already implemented on `0.0.41.7`: `qualia-vision/src/biosense/biometrics/bioseal_lwe.rs` + `wellfair` `sanctuary_bioseal.rs` + `qualia-core-db::anchor_pqc_bindings::QecpBioSealBinder` (ISO/IEC 24745 cancelable LWE Fuzzy Extractor with RAII volatile zeroization).

### 2.2 Eighteen-Modality Spread (`BIO-01`–`BIO-18`)
| IDs | Modalities | Range (bps) | Implementation Status |
| :--- | :--- | :---: | :--- |
| `BIO-01..02` | Friction-ridge/micro-pore · Contact camera-torch / wearable PPG | `5200–8400` | `qualia-vision/biosense/rppg` (CHROM/POS) handles optical PPG; fingerprint ultrasonic/macro-pore sensor adapter net-new. |
| `BIO-03..04` | Remote facial rPPG pulse-transit (15–45 ms) · Watch ECG + BCG PTT | `5800–8200` | `qualia-vision/src/biosense/` + `etalon-render` (`WP-ANCHOR-05`) exist; watch ECG↔phone BCG cross-correlation net-new. |
| `BIO-05..07` | Craniofacial 3D subsurface albedo · Corneal Stokes `(Q,U,V)` glint · Oculomotor saccades & pupil reflex (a11y channel) | `5000–7800` | `challenge_pad.rs` + `EmfCellRecord64` 5 WGSL shaders exist; corneal Stokes & saccadic accessibility tracker net-new. |
| `BIO-08..09` | Vocal-tract formants + 18.5–20 kHz oral Doppler · Earbud skull-resonance `H_skull(f)` | `4800–7400` | `qualia-audio` (pitch/formant/VAD) exists; 18.5–20 kHz ultrasonic Doppler & earbud chirp net-new. |
| `BIO-10` | Subcutaneous finger/palm/wrist vein (850–940 nm NIR) | `6600–8400` | Net-new transducer adapter. |
| `BIO-11..13` | Gait & heel-strike multi-IMU · 8–12 Hz neuromuscular tremor · Capacitive grip & touch pressure | `3800–6400` | Needs mobile/wearable `etalon-sense-*` IMU + touch envelope integration. |
| `BIO-14..15` | Keystroke dwell/flight & Fitts trajectory (`E0` compatible) · EDA/GSR & skin thermal gradient (31–35 °C; stress flags duress-check without lockout) | `3500–5000` | `BIO-14` high-priority for desktop/CLI `E0`/`E2`; `BIO-15` wearable adapter. |
| `BIO-16..18` | Auricular/pinna acoustic-optical · Stylus/touch visuomotor glyph dynamics · Accessible `< 1.5s` HCO (180–900 ms) | `4600–7000` | `BIO-18` is mandatory universal accessibility fallback for `Mode M3` / `E0`. |

### 2.3 Sensor-Availability Polymorphism (`DEC-05` Updated)
| Endpoint Class (`DEC-05`) | Active Subset | Combined Ceiling | Outcome |
| :--- | :--- | :---: | :--- |
| **`E0_WebOrBareCli`** (Keyboard/mouse/switch) | `BIO-14` + `BIO-18` + `M31` RLN | `5,200–6,800 bps` | Class A zero-fee access within physiological rate limits (`ImpairedFacultyCompensation`) |
| **`E2_StandardWorkstation`** (Webcam+mic+kbd) | `BIO-03` + `BIO-05/06` + `BIO-08` + `BIO-14` | `7,800–8,900 bps` | `T3` fiduciary assurance, `Sphere::Selfhood` & verified live calls |
| **`E1_PocketMobile`** (Cam+torch+IMU+touch+mic) | `BIO-01/02` + `BIO-03/06` + `BIO-12/13` | `8,400–9,300 bps` | `T3–T4` Sanctuary signing & `Anchor128` emergency/custody ops |
| **`E4_MultiDeviceConstellation`** (Phone+watch/buds+PC) | `BIO-02/04` + `BIO-09` + `BIO-11/12` + UWB ToF | `9,200–9,950 bps` | `T4` maximum asymptotic assurance (hard cap `9,950`, never infallible `10,000`!) |

---

## 3. §8 — Walletless Single-Purpose Verification (`Mode M4-W` & `Q-SPARQL-MM`)

Eliminates the hardware-wallet dependency trap (dead battery, confiscated/destroyed phone, unhoused/child/elder without smartphone) while strictly preventing centralized biometric panopticon databases:

1. **Four-Step Kiosk Pipeline (`civic-kiosk.qap`):**
   - *Step 1 — Ephemeral `Anvil` Enclave Capture:* Terminal displays plain-language purpose prompt + optional 4-symbol locality cue; captures ephemeral `.emf`/`.qac`/PPG in `mlock` RAM and wipes raw frames in `< 5 ms`. (Gated by `GAP-03` verifier-first attestation!)
   - *Step 2 — K-Anonymous `.q42` Shard Pull ($k \ge 1,024$):* Fetch `/public/shards/{000..fff}.q42` (**already built** on `0.0.41.7`: `q42/volume/kanon_shard.rs` zero-copy `mmap` + `webizen-host` `AnchorDataboxBridge`).
   - *Step 3 — Local Witness + `Q-SPARQL-MM` Plonky3 `M31` FRI zk-STARK:* Reconstruct `w_bio` via `BioSeal::Rep` inside ephemeral 42 MiB `SlgArena`, evaluate `ASK` query joining `mf:during(?respInterval, ?nonceInterval)` (`< 30 ms` photon loop), hidden blank-node `_:principal`, and explicit `odrl:purpose`. Emit `~18–42 KiB` STARK proof (**reuse `qualia-pouw` Plonky3 `0.8.0` `Mersenne31` `CirclePcs`!**) + unlinkable nullifier `Poseidon2_M31(w_bio_secret, purpose_uri, epoch_window)`. *(Note: align `Poseidon2_M31` constants with `qualia-vault`'s existing 24-round width-4 Hades/Poseidon-M31 permutation from v2.5!)*
   - *Step 4 — Instant Enclave Wipe:* `zeroize` ephemeral `SlgArena` and witness pages immediately.
2. **SHACL Anti-Dragnet Firewall (`qmm:PurposeSoleQueryShape`):** Reject any query lacking registered `odrl:purpose` (blocks 1:N "who is this?" identification) or attempting to project `?personDid`, `?biometricVector`, `?fullName`, or `*`.
3. **Walletless Duress Parity:** Subtle duress gesture (e.g., alternate finger on torch PPG or preset blink cadence `BIO-07`) routes the ZKP circuit deterministically onto `SanctuaryDuressVault` decoy entitlements.

---

## 4. §9 — Personal Likeness Custody (`M-MED-1..7`) & `PhoneticLikenessFrame64`

Treats facial/bodily appearance, vocal timbre, kinematic gait, and articulatory speech patterns as **inalienable extensions of `qdb:NaturalPerson`** (not corporate chattel or device-only C2PA metadata):

- **7 Media Classes (`M-MED-1..7`):**
  - `M-MED-1` Still photography (`.hmc` + `.emf`, `Anchor92` `CA-Polar(256,112)` wavelet watermark + dermal/PRNU)
  - `M-MED-2` Linear/streaming video (rolling 1–3s `Anchor92` + rPPG + corneal Stokes glint)
  - `M-MED-3` Spoken voice/oral chronicles (`.qac` psychoacoustic phase-slot + glottal/formant + IPA graph)
  - `M-MED-4` Live videoconference/telehealth (`pulse` + `< 30 ms` `.emf` photon loop + `Aether` Safe-Call Trust HUD)
  - `M-MED-5` 3D/10D avatars (`.10d` v2 `HOLO`/`SDFB`/`SKL2` + `Anchor128` + `odrl:Consent` lease)
  - `M-MED-6` Written/diplomatic/legal quotes (`.hmc` v1.1 + `Poet` CML + `.qar` `SLH-DSA` + micro-kerning `Anchor92`)
  - `M-MED-7` Synthetic/AI translation & dubbing (`Synth.hmc` + `ID-33` `LikenessConsentLeaseVC` + `qmed:AuthorizedSyntheticTranslation` crest)
- **Existing Codebase Reuse:** `Anchor92` `CA-Polar(256,112)` SCL-8 + 5 WGSL `EmfCellRecord64` shaders + `< 30 ms` Live Photon Loop + micro-kerning (`poet-aether-ui`) + `Aether` Safe-Call Trust HUD **already exist** on `0.0.41.7`.
- **Net-New Struct (`PhoneticLikenessFrame64`, 64B, `align(8)`, `.hmc` stream `0x28`):**
  - `0x00`: `prev_chain_digest_trunc128: LeU128` (chained `BLAKE3_128`, stops word splice/deletion)
  - `0x10`: `sensor_and_bio_commit128: LeU128`
  - `0x20`: `t_start_offset_us: u64`, `0x28`: `duration_us: u32`, `0x2C`: `ipa_phoneme_qhash32: u32`
  - `0x30`: `viseme_aperture_and_class: u16`, `0x32`: `pitch_f0_hz_x10: u16`, `0x34`: `energy_and_prosody_flags: u16`, `0x36`: `av_sync_consistency_bps: u16`
  - `0x38`: `transcript_orthographic_ref: u64`
  - **Stream ID check:** Confirm `.hmc` stream `0x28` does not collide with `VibeCrestMetaBlock` (`0x20`/`0x21`) in `hmc-kit` / `qualia-core-db`.
- **Demographic fairness gate:** Calibrate skin-tone melanin `.m64` rPPG and non-English accent/speech-impairment thresholds so false-positive deepfake flags never disproportionately affect underrepresented populations.

---

## 5. §10 — Continuous Presence Lifecycle (`S0..S5`) & `PersistentPresenceState64`

- **Two orthogonal metrics:** `passive_continuity_bps` (seated/held sheaf continuity) vs. `active_volition_freshness_bps` (decayed belief of deliberate active consent — passive presence can **never** counterfeit active consent!).
- **Six-State FSM:** `S0_ColdSealed` → `S1_PassiveContinuity` → `S2_ActiveVolition` → `S3_ShoulderSurfVeil` (`detected_fov_face_count >= 2`) → `S4_GraceHold` → `S5_ZeroizedLockdown`.
- **Anti-Bossware & Power Duty-Cycling:** Sensor opt-in bitmask (`passive_sensor_opt_in_mask`); zero export of raw keystroke/gaze/webcam telemetry to employers (`Class C`); solar/battery-SOC duty-cycling (`P0_UltraLowMw`, `P1_BurstOptical`, `P2_HighSecurity`).
- **Placement:** `qualia-authority::presence::PersistentPresenceState64` (64B, `align(8)`, `mlock` + `Zeroize` on drop).

---

## 6. §11 — Cross-Strand Correlation Algebra (`C-01`–`C-08`) & Corrected `AuthBraidAssessment`

### 6.1 Deterministic `#![no_std]` Fixed-Point Fusion ($B = 10,000$ bps)
1. Common-mode discount: `w_eff_bps(i) = (w_base_bps(i) * (10_000 - max_j_in_D(rho_common_bps(i, j)))) / 10_000`
2. Cross-domain synergy (disjoint hardware custody `D_a != D_b` passing `Corr(i, j)`): `bel_combined_bps = min(9_950, B - (((B - w_eff_bps(i)) * (B - w_eff_bps(j))) / B) + S_ij_bps)`
3. Contradiction penalty: attenuate `bel_natural` / `bel_intended_principal` by `(10_000 - Penalty_ij_bps) / 10_000`; increment `bel_non_natural` or `bel_anomaly_or_coercion`.

### 6.2 Correlation Rules (`C-01`–`C-08`)
- **`C-01` Same-Process Software Triad** (`ID-02+03+07`, no TPM): $\rho = 7,500$ bps discount (caps naturality $\le 2,500$ bps without HCO/RLN).
- **`C-02` Dual-Device Physical Co-Presence** (`ID-09+10+18` + `17,19,20`): `+2,400` natural, `+2,800` principal synergy.
- **`C-03` Tactile/Optical Anchor + Live Kinematics** (`ID-12/13/14 + 21 + 23`): `+3,000` natural, `+2,500` principal.
- **`C-04` Impaired Client + HCO + M31 RLN** (`ID-02+04+24`): `~5,200–6,800` bps pass threshold; missing sensors → `uncertainty_bps`.
- **`C-05` Impossible Relativistic Velocity** (`dist/dt > v_max_aircraft` w/o `ID-05`): `-4,500` natural, `-6,000` principal, `+6,500` anomaly.
- **`C-06` Ambient Desync Relay Trap** (paired mobile signs, UWB/flicker/barometer diverge): `-3,500` natural, `-5,500` principal, `+6,000` anomaly.
- **`C-07` Super-Human Cadence / RLN Collision**: `-7,000` natural, `bel_non_natural >= 8,800` → auto-switch to Class D/E tariff (`0x42`).
- **`C-08` Personal Key + Corporate Mandate / Commercial Lineage**: naturality stays high; **normative switch → Class C (`0x03`)**.

### 6.3 Struct Deployment (`DEC-03`)
Implement the **corrected 128-byte `AuthBraidAssessment`** from [`01`](./01-codebase-alignment-and-divergence-ledger.md#32-corrected-authbraidassessment-128-b-align8-zero-implicit-padding) (`active_identifier_mask: u64`, `u16`/`i16` bps fields, `env_realm_and_posture`, `crypto_suite_and_tier`, explicit `[u8; 4]` zero pad, `window_ttl_ms` strictly in milliseconds) inside `crates/qualia-authority/src/braid.rs`.
