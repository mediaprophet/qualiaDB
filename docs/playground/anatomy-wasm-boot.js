// Thin WASM Bootstrapper for QualiaDB Anatomy & Sanctuary Wellbeing Dyad
// Copyright (c) 2026 Timothy Charles Holborn (CC BY-NC-ND 4.0)
// All domain logic, pathology evaluation, spectral EMF shading, and policy
// execute inside VibeScript 0.1 WASM (vibe_wasm_bg.wasm) + QualiaPortal WebGPU
// + WebEngine (.q42 NQuin vault) in qualia_bg.wasm.

import initQualia, { WebEngine } from "../pkg/qualia/qualia.js";
import { loadQualiaPortal, startPortalLoop } from "../js/qualia-shell.js";
import initVibe, {
  check_program_src,
  eval_program_with_receipt_wasm,
  run_program_bytecode,
} from "../pkg/vibe/vibe_wasm.js";

const HCH_RAW = "https://raw.githubusercontent.com/humancentrichealth";
const ASSET_CACHE = new Map();
const ATLAS_REFS = {
  "anatomyAtlas-adult-female": "a5189114",
  "anatomyAtlas-maternal-base": "1c215f8e",
  "anatomyAtlas-maternal-stages": "f1b2cc6a",
  "anatomyAtlas-maternal-postpartum": "9863de5d",
  "anatomyAtlas-repro-female": "15e0d003",
  "anatomyAtlas-embryo-01-06": "44292732",
  "anatomyAtlas-embryo-07-13": "a44aec64",
  "anatomyAtlas-embryo-19-23": "acdd0dfe",
  "anatomyAtlas-dev-placental-micro": "2a12ba15",
  "anatomyAtlas-fetal-early": "984d2bde",
  "anatomyAtlas-fetal-mid": "51214222",
};

const state = {
  profile: "male",
  layer: "all",
  organ: null,
  partId: "",
  scheme: "anatomical",
  cutaway: false,
  lens: "person",
  standpoint: 0,
  preset: "hero",
  autoSpin: false,
  labs: { troponin: 6, bilirubin: 11, egfr: 94, spo2: 98, dexa: 0.2, hba1c: 5.1, qtc_ms: 432, ferritin: 62 },
  cam: { yaw: 0.42, pitch: 0.1, zoom: 2.15 },
  vibeSrc: "",
  vibeReceipt: null,
  q42Info: null,
  activeRepo: "anatomyAtlas-adult-male",
  active10d: null,
  activeHmcBytes: null,
  hmcParts: [],
  hmcDisabled: new Set(),
  hmcLevels: { integumentary: 0.36, reproductive: 1.0, skeletal: 1.0, circulatory: 1.0, respiratory: 1.0, digestive: 1.0, urinary: 1.0, nervous: 1.0 },
  activeCutaway10d: null,
  activeEmf: null,
  activeSemantics: null,
  catalog: [],
  catalogMap: new Map(),
};

let portal = null;
let engine = null;

// Castagnoli CRC-32C for MAT4 compatibility mask on older docs/pkg/qualia_bg.wasm
const CRC_TBL = (() => {
  const t = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0x82f63b78 : c >>> 1;
    t[i] = c >>> 0;
  }
  return t;
})();

function crc32c(buf, start, end, seed = 0xffffffff) {
  let c = seed >>> 0;
  for (let i = start; i < end; i++) c = (c >>> 8) ^ CRC_TBL[(c ^ buf[i]) & 0xff];
  return c >>> 0;
}

function normalizeMat4ForWasm(src) {
  const b = new Uint8Array(src);
  const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const tblOff = dv.getUint32(56, true);
  const secCnt = dv.getUint32(60, true);
  let patched = false;
  for (let i = 0; i < secCnt; i++) {
    const row = tblOff + i * 24;
    if (b[row] !== 13) continue;
    const off = dv.getUint32(row + 4, true);
    const len = dv.getUint32(row + 8, true);
    if (b[off] === 0x4d && b[off + 1] === 0x41 && b[off + 2] === 0x54 && b[off + 3] === 0x34) {
      const cnt = dv.getUint32(off + 8, true);
      const sz = dv.getUint32(off + 16, true) || 464;
      for (let m = 0; m < cnt; m++) {
        const flOff = off + 24 + m * sz + 10;
        const oldFl = dv.getUint16(flOff, true);
        if ((oldFl & 0x000f) !== oldFl) {
          dv.setUint16(flOff, oldFl & 0x000f, true);
          patched = true;
        }
      }
      if (patched) dv.setUint32(row + 20, (~crc32c(b, off, off + len)) >>> 0, true);
    }
  }
  if (!patched) return src;
  let wc = crc32c(b, 0, 52, 0xffffffff);
  wc = crc32c(new Uint8Array(4), 0, 4, wc);
  wc = crc32c(b, 56, b.length, wc);
  dv.setUint32(52, (~wc) >>> 0, true);
  return b;
}

function vibeCall(fnName, args) {
  const res = run_program_bytecode(state.vibeSrc, fnName, args);
  if (!res?.ok) throw new Error(res?.error?.message || `VibeScript ${fnName} failed`);
  return res.value;
}

function setStatus(msg, kind = "") {
  const el = document.getElementById("status");
  if (!el) return;
  el.textContent = msg;
  el.classList.toggle("ok", kind === "ok");
  el.classList.toggle("error", kind === "err");
}

function applyCamera() {
  portal?.set_camera?.(state.cam.yaw, state.cam.pitch, state.cam.zoom);
}

function applyLighting() {
  portal?.set_lighting?.(0.45, 0.85, 0.45, 1.5, 0.44);
  portal?.set_clear_color?.(0.027, 0.051, 0.047, 1.0);
  portal?.set_ambient_enabled?.(false);
}

async function fetchRepoAsset(repoName, skipCoupled = false) {
  if (ASSET_CACHE.has(repoName)) return ASSET_CACHE.get(repoName);

  // Authentic Visible Human 46,XX / 46,XY multi-organ .hmc bundle (INV-01..03)
  if (repoName.startsWith("hmc:")) {
    const sex = repoName.slice(4);
    const url = `anatomy-${sex}.hmc`;
    const r = await fetch(url, { cache: "default" });
    if (!r.ok) throw new Error(`Could not load ${url} (${r.status})`);
    const hmcBytes = new Uint8Array(await r.arrayBuffer());
    const semantics = {
      did: `did:q42:anatomy:vh-${sex}-46xx`,
      loinc: "LOINC:6598-7(≤9),LOINC:8636-3(QTc<480),LOINC:2276-4(Ferritin),LOINC:33914-3",
      ontology: "INV-01..04 · REQ-SKEL-01..14 · REQ-BIOM-01..05 · REQ-ORG-01..07 · REQ-PHYS-01..05",
      meaning: state.profile === "postpartum_t4"
        ? "4th-Trimester (Postpartum & Lactation) 46,XX Multi-Organ Body: puerperal uterine involution (1000g→60g), 3-hiatus levator ani recovery, prolactin/oxytocin mammary lactation, and 6-week postpartum BP/iron/thyroid vigilance."
        : "Visible Human Female (46,XX) multi-organ whole-body .hmc bundle: authentic 46,XX ovaries, fallopian tubes, uterus, vagina, 3-hiatus pelvic floor, gynecoid pelvis, heart, lungs, liver, kidneys, brain & translucent skin.",
      question: "How do 46,XX sex-specific reference thresholds (hs-TnT ≤ 9 ng/L, QTc ≥ 480 ms, Ferritin ≥ 30 µg/L, -10% adjusted GFR & CYP3A4 Vd) apply to my results?",
      cutawayHint: "multi-organ-hmc",
      q42Loaded: true,
    };
    const entry = { hmcBytes, bytes10d: null, bytesCutaway: null, bytesEmf: null, semantics, slug: `vh-${sex}`, repoName };
    ASSET_CACHE.set(repoName, entry);
    return entry;
  }

  // Local registered maternal/female whole-body profiles (distinct T1/T2/T3 & Female meshes; INV-04 coupled maternal state)
  if (repoName.startsWith("local:")) {
    const stem = repoName.slice(6);
    const url = `anatomy-studio/distribution/members/human/${stem}.10d`;
    const r = await fetch(url, { cache: "default" });
    if (!r.ok) throw new Error(`Could not load local profile ${stem}.10d (${r.status})`);
    const bytes10d = normalizeMat4ForWasm(new Uint8Array(await r.arrayBuffer()));
    const semantics = {
      did: `did:q42:anatomy:${stem}`,
      loinc: stem.includes("trimester") ? "LOINC:11884-4,LOINC:8480-6,LOINC:33914-3" : "LOINC:38265-5,LOINC:4548-4",
      ontology: stem.includes("trimester") ? "UBERON:0000995,HP:0001789" : "UBERON:0003100",
      meaning: stem.includes("trimester_1")
        ? "First-trimester maternal-fetal profile (Week 10): early uterine expansion, endocrine shift, and vascular adaptation."
        : stem.includes("trimester_2")
          ? "Second-trimester maternal-fetal profile (Week 22): fundal rise to umbilicus, cardiac output increase, and fetal organogenesis."
          : stem.includes("trimester_3")
            ? "Third-trimester maternal-fetal profile (Week 38): diaphragmatic elevation, IVC/aortocaval dynamics, and pelvic engagement."
            : "Adult Female (XX) registered whole-body profile (165 cm) with female pelvic, thoracic, and musculoskeletal proportions.",
      question: stem.includes("trimester")
        ? "How do my blood pressure, uterine growth, and symptoms track for this stage of pregnancy?"
        : "How do female-specific reference ranges and life-stage changes apply to my readings?",
      cutawayHint: "sagittal-maternal-fetal",
      q42Loaded: true,
    };
    const entry = { bytes10d, bytesCutaway: null, bytesEmf: null, semantics, slug: stem, repoName };
    ASSET_CACHE.set(repoName, entry);
    return entry;
  }

  const [rawRepo, variant] = repoName.split("#");
  const slug = rawRepo.replace(/^anatomyAtlas-/, "");
  const gitRef = ATLAS_REFS[rawRepo] || "main";
  const base = `${HCH_RAW}/${rawRepo}/${gitRef}`;
  const mainBase = `${HCH_RAW}/${rawRepo}/main`;
  const bust = "";
  const meta = state.catalogMap.get(rawRepo);
  const candidates = [];
  if (variant) {
    candidates.push(`${base}/dist/${variant}-hero-v2-emf.10d`, `${mainBase}/dist/${variant}-hero-v2-emf.10d`);
  }
  if (meta?.meshPath) candidates.push(`${base}/${meta.meshPath}`, `${mainBase}/${meta.meshPath}`);
  candidates.push(
    `${base}/dist/${slug}-hero-v2-emf.10d`,
    `${mainBase}/dist/${slug}-hero-v2-emf.10d`,
    `${mainBase}/dist/${slug}-emf.10d`,
    `${mainBase}/dist/${slug.replace(/-/g, "_")}-emf.10d`,
    `${mainBase}/${slug}.10d`,
  );
  let bytes10d = null;
  for (const url of candidates) {
    try {
      const r = await fetch(url, { cache: "default" });
      if (r.ok) {
        bytes10d = new Uint8Array(await r.arrayBuffer());
        break;
      }
    } catch { /* next */ }
  }
  if (!bytes10d) throw new Error(`Could not stream .10d from ${repoName}`);

  let bytesEmf = null;
  const emfCands = [];
  if (meta?.emfPath) emfCands.push(`${base}/${meta.emfPath}${bust}`);
  emfCands.push(`${base}/dist/${slug}-v4.emf${bust}`, `${base}/dist/${slug}.emf${bust}`);
  for (const emfUrl of emfCands) {
    try {
      const r = await fetch(emfUrl, { cache: "default" });
      if (r.ok) {
        bytesEmf = new Uint8Array(await r.arrayBuffer());
        break;
      }
    } catch { /* next */ }
  }

  const CUTAWAY_SLUGS = new Set(["heart","brain","liver","kidney-left","kidney-right","lung-left","lung-right","pancreas","spine","spleen","stomach","uterus"]);
  let bytesCutaway = null;
  if (!skipCoupled) {
    try {
      const coupledRepo = vibeCall("resolve_coupled_cutaway_repo", [repoName]);
      if (coupledRepo) {
        const coupledAsset = await fetchRepoAsset(coupledRepo, true);
        bytesCutaway = coupledAsset?.bytes10d || null;
      }
    } catch { /* optional */ }
  }
  if (!bytesCutaway && CUTAWAY_SLUGS.has(slug)) {
    for (const cutUrl of [
      `${base}/dist/${slug}_cutaway-emf.10d${bust}`,
      `${base}/dist/${slug.replace(/-/g, "_")}_cutaway-emf.10d${bust}`,
      `${base}/dist/${slug}_assembly-emf.10d${bust}`,
    ]) {
      try {
        const r = await fetch(cutUrl, { cache: "default" });
        if (r.ok) {
          bytesCutaway = normalizeMat4ForWasm(new Uint8Array(await r.arrayBuffer()));
          break;
        }
      } catch { /* optional */ }
    }
  }

  // Stream packaged RDF N3 pathology-hooks + element.q42 ontology right from the organ repo
  let semantics = { did: `did:q42:anatomy:${slug}`, loinc: "", ontology: "", meaning: "", question: "", cutawayHint: "", q42Loaded: false };
  try {
    const [hooksRes, q42Res] = await Promise.all([
      fetch(`${base}/conditions/pathology-hooks.n3${bust}`, { cache: "default" }),
      fetch(`${base}/ontology/element.q42${bust}`, { cache: "default" }),
    ]);
    if (hooksRes.ok) {
      const n3 = await hooksRes.text();
      const grab = (pred) => (n3.match(new RegExp(`hch:${pred}\\s+"([^"]+)"`)) || [])[1] || "";
      semantics.loinc = grab("monitorsBiomarkerCodes");
      semantics.ontology = grab("monitorsOntologyCodes");
      semantics.meaning = grab("plainLanguageWhatItMeasures");
      semantics.question = grab("clinicianCoInquiryQuestion");
      semantics.cutawayHint = grab("recommendedCutaway");
    }
    if (q42Res.ok && engine) {
      engine.load_q42(new Uint8Array(await q42Res.arrayBuffer()));
      semantics.q42Loaded = true;
    }
  } catch { /* optional */ }

  const entry = { bytes10d: normalizeMat4ForWasm(bytes10d), bytesCutaway, bytesEmf, semantics, slug, repoName };
  ASSET_CACHE.set(repoName, entry);
  return entry;
}

function applyHmcPeeler() {
  if (!portal || !state.activeHmcBytes || typeof portal.load_body_from_qualia_bundle_mixed !== "function") return;
  const rcpt = portal.load_body_from_qualia_bundle_mixed(
    state.activeHmcBytes,
    state.hmcLevels,
    Array.from(state.hmcDisabled),
  );
  applyLighting();
  applyCamera();
  const organs = rcpt?.organs_loaded ?? state.hmcParts.length;
  const tris = Number(rcpt?.triangle_count ?? rcpt?.total_triangles ?? 0).toLocaleString();
  const label = state.profile === "male" ? "Visible Human 46,XY (.hmc)" : "Visible Human 46,XX (.hmc)";
  setStatus(`${label} · ${organs} organs · ${tris} tris · VibeScript WASM`, "ok");
}

function renderHmcPeelerUi() {
  const card = document.getElementById("card-hmc-peeler");
  if (!card) return;
  if (!state.activeHmcBytes) {
    card.style.display = "none";
    return;
  }
  card.style.display = "block";
  const cntEl = document.getElementById("hmc-organ-count");
  if (cntEl) cntEl.textContent = `${state.hmcParts.length || 21} organs`;

  const fadersEl = document.getElementById("hmc-system-faders");
  const sysList = [
    ["integumentary", "Skin Envelope"],
    ["reproductive", "Reproductive"],
    ["skeletal", "Pelvis / Skeletal"],
    ["circulatory", "Heart & Vessels"],
    ["respiratory", "Lungs & Airway"],
    ["digestive", "Digestive / Liver"],
    ["urinary", "Kidneys & Bladder"],
    ["nervous", "Brain & Cord"],
  ];
  if (fadersEl) {
    fadersEl.innerHTML = sysList.map(([sys, lbl]) => {
      const v = state.hmcLevels[sys] ?? 1.0;
      return `<div style="display:flex;align-items:center;gap:6px;font-size:0.69rem;">
        <span style="flex:0 0 108px;color:#d1fae5;">${lbl}</span>
        <input type="range" min="0" max="1" step="0.04" value="${v}" data-hmc-sys="${sys}" style="flex:1;accent-color:var(--accent);">
        <span style="width:30px;text-align:right;font-family:ui-monospace,monospace;font-size:0.62rem;color:var(--text-dim);">${Math.round(v * 100)}%</span>
      </div>`;
    }).join("");
    fadersEl.querySelectorAll("[data-hmc-sys]").forEach((inp) => {
      inp.addEventListener("input", () => {
        const sys = inp.dataset.hmcSys;
        state.hmcLevels[sys] = Number(inp.value);
        inp.nextElementSibling.textContent = `${Math.round(Number(inp.value) * 100)}%`;
        applyHmcPeeler();
      });
    });
  }

  const togglesEl = document.getElementById("hmc-organ-toggles");
  if (togglesEl) {
    togglesEl.innerHTML = state.hmcParts.map((p) => {
      const k = p.key || p.label || "";
      const checked = !state.hmcDisabled.has(k) ? "checked" : "";
      return `<label style="display:flex;align-items:center;gap:6px;font-size:0.68rem;color:#cbd5e1;cursor:pointer;">
        <input type="checkbox" data-hmc-part="${k}" ${checked} style="accent-color:var(--accent);">
        <span>${p.label || k} <span style="color:var(--text-dim);font-size:0.60rem;">(${p.system || ""})</span></span>
      </label>`;
    }).join("");
    togglesEl.querySelectorAll("[data-hmc-part]").forEach((cb) => {
      cb.addEventListener("change", () => {
        const k = cb.dataset.hmcPart;
        if (cb.checked) state.hmcDisabled.delete(k);
        else state.hmcDisabled.add(k);
        applyHmcPeeler();
      });
    });
  }
}

function renderSemanticsPanel(slug, sem) {
  const didEl = document.getElementById("sem-did");
  if (didEl) didEl.textContent = `${sem?.did || slug}${sem?.q42Loaded ? " · Q42 ✓" : ""}`;
  const codesEl = document.getElementById("sem-codes");
  if (codesEl) {
    const parts = [sem?.loinc, sem?.ontology, sem?.cutawayHint ? `cutaway:${sem.cutawayHint}` : ""].filter(Boolean);
    codesEl.textContent = parts.join(" · ") || "Packaged RDF N3 / Q42 Embodiment";
  }
  const meanEl = document.getElementById("sem-meaning");
  if (meanEl) meanEl.textContent = sem?.meaning || "Packaged zero-RGBA 512³ Q42EMF64 v4 anatomical embodiment.";

  const partsListEl = document.getElementById("sem-parts-list");
  const detailEl = document.getElementById("sem-part-detail");
  if (!partsListEl) return;
  let parts = [];
  try { parts = vibeCall("organ_parts", [slug]) || []; } catch { parts = []; }
  partsListEl.innerHTML = `<button class="pill ${!state.partId ? "active" : ""}" data-part="">Whole Organ</button>` +
    parts.map((p) => `<button class="pill ${state.partId === p.id ? "active" : ""}" data-part="${p.id}" title="${p.iri} (d=${p.depth})">${p.label}</button>`).join("");
  partsListEl.querySelectorAll("[data-part]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.partId = btn.dataset.part;
      if (state.partId && state.scheme === "anatomical") {
        state.scheme = "segmented";
        const sel = document.getElementById("scheme-select");
        if (sel) sel.value = "segmented";
      }
      renderSemanticsPanel(slug, sem);
      renderWellbeingPanel();
    });
  });
  const activePart = parts.find((p) => p.id === state.partId);
  if (detailEl) {
    detailEl.textContent = activePart
      ? `${activePart.label} (${activePart.iri} · depth d=${activePart.depth}): ${activePart.role}`
      : (sem?.question ? `Co-inquiry: "${sem.question}"` : "Tap any sub-part to highlight its segmented colour & UBERON semantics.");
  }
}

function renderWellbeingPanel() {
  const { troponin, bilirubin, egfr, spo2, dexa, hba1c, qtc_ms, ferritin } = state.labs;
  const wb = vibeCall("evaluate_wellbeing", [
    troponin, bilirubin, egfr, spo2, dexa, hba1c, qtc_ms, ferritin, state.profile, state.lens,
  ]);
  const subject = state.organ || (state.layer !== "all" ? state.layer : state.profile);
  const col = vibeCall("segmented_rgb", [subject, state.partId || "", state.scheme, Number(wb.sigma_total), state.standpoint]);

  const setText = (id, v) => { const e = document.getElementById(id); if (e) e.textContent = v; };
  setText("wb-severity", wb.primary_severity);
  setText("wb-tier", wb.epistemic_tier);
  setText("wb-summary", wb.summary);
  setText("wb-question", wb.question_for_clinician);
  setText("wb-voi", wb.voi_next_step);
  setText("wb-gate", wb.gate_notice);
  setText("wb-sigma", `Σ = ${Number(wb.sigma_total).toFixed(2)}`);
  setText("wb-sigma-pill", `Σ ${Number(wb.sigma_total).toFixed(2)}`);
  setText("btn-emf-standpoint", `🌈 ${col.standpoint_label.split(" ")[0]}`);

  const focusBtn = document.getElementById("btn-focus-primary");
  if (focusBtn) {
    focusBtn.textContent = `Inspect ${wb.primary_organ} (512³ EMF v4) →`;
    focusBtn.dataset.organ = wb.primary_organ;
  }

  // Re-shade currently loaded 3D mesh via QualiaPortal WebGPU using VibeScript segmented/spectral RGB
  const activeMesh = state.cutaway && state.activeCutaway10d ? state.activeCutaway10d : state.active10d;
  if (portal && activeMesh) {
    try {
      portal.load_10d_colored(activeMesh, col.r, col.g, col.b, col.a);
      if (state.activeEmf) portal.load_emf?.(state.activeEmf);
      applyLighting();
      applyCamera();
    } catch { /* keep frame */ }
  }
  return { wb, col };
}

async function loadActiveSubject() {
  const repo = state.organ
    ? vibeCall("resolve_organ_repo", [state.organ])
    : vibeCall("resolve_profile_repo", [state.profile, state.layer]);

  state.activeRepo = repo;
  setStatus(`Streaming 512³ EMF v4 ${repo} from humancentrichealth…`);
  try {
    const asset = await fetchRepoAsset(repo);
    state.activeHmcBytes = asset.hmcBytes || null;
    state.active10d = asset.bytes10d;
    state.activeCutaway10d = asset.bytesCutaway;
    state.activeEmf = asset.bytesEmf;
    state.activeSemantics = asset.semantics;
    state.partId = "";
    state.cutaway = false;
    const cutBtn = document.getElementById("btn-cutaway-toggle");
    if (cutBtn) {
      cutBtn.style.display = asset.bytesCutaway ? "inline-flex" : "none";
      cutBtn.classList.remove("active");
    }
    renderSemanticsPanel(asset.slug, asset.semantics);
    const { col } = renderWellbeingPanel();
    if (asset.hmcBytes && typeof portal.load_body_from_qualia_bundle_mixed === "function") {
      try {
        state.hmcParts = typeof portal.pack_manifest === "function"
          ? Array.from(portal.pack_manifest(asset.hmcBytes) || [])
          : [];
      } catch { state.hmcParts = []; }
      state.hmcDisabled.clear();
      renderHmcPeelerUi();
      applyHmcPeeler();
    } else {
      renderHmcPeelerUi();
      const rcpt = portal.load_10d_colored(asset.bytes10d, col.r, col.g, col.b, col.a);
      if (asset.bytesEmf) portal.load_emf?.(asset.bytesEmf);
      applyLighting();
      applyCamera();
      const tris = Number(rcpt?.triangle_count ?? rcpt?.total_triangles ?? 0).toLocaleString();
      setStatus(`${repo} · ${tris} tris · ${col.standpoint_label} · VibeScript WASM`, "ok");
    }
  } catch (err) {
    setStatus(`Load failed: ${err?.message || err}`, "err");
  }
}

function isMobileDevice() {
  if (typeof window === "undefined") return false;
  const ua = navigator.userAgent || "";
  if (/Android|iPhone|iPad|iPod|Mobile/i.test(ua)) return true;
  return Boolean(
    window.matchMedia?.("(pointer: coarse)")?.matches
    && window.matchMedia?.("(max-width: 900px)")?.matches,
  );
}

function wireEvents(activeCanvas) {
  document.querySelectorAll("[data-profile]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.profile = btn.dataset.profile;
      state.organ = null;
      document.querySelectorAll("[data-profile]").forEach((b) => b.classList.toggle("active", b === btn));
      loadActiveSubject();
    });
  });

  document.querySelectorAll("[data-layer]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.layer = btn.dataset.layer;
      state.organ = null;
      document.querySelectorAll("[data-layer]").forEach((b) => b.classList.toggle("active", b === btn));
      loadActiveSubject();
    });
  });

  document.querySelectorAll("[data-organ]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.organ = btn.dataset.organ;
      loadActiveSubject();
    });
  });

  document.querySelectorAll("[data-lens]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.lens = btn.dataset.lens;
      document.querySelectorAll("[data-lens]").forEach((b) => b.classList.toggle("active", b === btn));
      renderWellbeingPanel();
    });
  });

  document.querySelectorAll("[data-cam]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const c = vibeCall("camera_for_preset", [btn.dataset.cam]);
      state.cam = { yaw: c.yaw, pitch: c.pitch, zoom: c.zoom };
      document.querySelectorAll("[data-cam]").forEach((b) => b.classList.toggle("active", b === btn));
      applyCamera();
    });
  });

  document.querySelectorAll("[data-scenario]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const sc = vibeCall("scenario_preset", [Number(btn.dataset.scenario)]);
      state.labs = {
        troponin: sc.troponin, bilirubin: sc.bilirubin, egfr: sc.egfr,
        spo2: sc.spo2, dexa: sc.dexa, hba1c: sc.hba1c,
        qtc_ms: sc.qtc_ms ?? 432, ferritin: sc.ferritin ?? 62,
      };
      for (const [k, v] of Object.entries(state.labs)) {
        const inp = document.getElementById(`lab-${k}`);
        if (inp) inp.value = String(v);
        const val = document.getElementById(`val-${k}`);
        if (val) val.textContent = String(v);
      }
      state.profile = sc.profile;
      state.organ = sc.organ || null;
      document.querySelectorAll("[data-profile]").forEach((b) => b.classList.toggle("active", b.dataset.profile === state.profile));
      document.querySelectorAll("[data-scenario]").forEach((b) => b.classList.toggle("active", b === btn));
      loadActiveSubject();
    });
  });

  for (const key of Object.keys(state.labs)) {
    const inp = document.getElementById(`lab-${key}`);
    if (!inp) continue;
    inp.addEventListener("input", () => {
      state.labs[key] = Number(inp.value);
      const val = document.getElementById(`val-${key}`);
      if (val) val.textContent = inp.value;
      renderWellbeingPanel();
    });
  }

  document.getElementById("scheme-select")?.addEventListener("change", (e) => {
    state.scheme = e.target.value;
    renderWellbeingPanel();
  });

  document.getElementById("btn-cutaway-toggle")?.addEventListener("click", (e) => {
    if (!state.activeCutaway10d) return;
    state.cutaway = !state.cutaway;
    e.currentTarget.classList.toggle("active", state.cutaway);
    const { col } = renderWellbeingPanel();
    const coupled = (() => { try { return vibeCall("resolve_coupled_cutaway_repo", [state.activeRepo]); } catch { return ""; } })();
    const label = state.cutaway ? `${state.activeRepo} ✂ ${coupled || "cutaway"}` : state.activeRepo;
    setStatus(`${label} · ${col.standpoint_label} · VibeScript WASM`, "ok");
  });

  document.getElementById("btn-emf-standpoint")?.addEventListener("click", () => {
    state.scheme = "emf";
    const sel = document.getElementById("scheme-select");
    if (sel) sel.value = "emf";
    state.standpoint = (state.standpoint + 1) % 4;
    renderWellbeingPanel();
  });

  document.getElementById("btn-focus-primary")?.addEventListener("click", (e) => {
    const organ = e.currentTarget.dataset.organ;
    if (organ) { state.organ = organ; loadActiveSubject(); }
  });

  document.getElementById("btn-zoom-in")?.addEventListener("click", () => { state.cam.zoom = Math.max(0.9, state.cam.zoom * 0.85); applyCamera(); });
  document.getElementById("btn-zoom-out")?.addEventListener("click", () => { state.cam.zoom = Math.min(5.0, state.cam.zoom * 1.18); applyCamera(); });
  document.getElementById("btn-zoom-reset")?.addEventListener("click", () => {
    state.cam = vibeCall("camera_for_preset", ["hero"]);
    applyCamera();
  });

  document.getElementById("repo-select")?.addEventListener("change", (e) => {
    const repo = e.target.value;
    if (!repo) return;
    state.organ = repo.replace(/^anatomyAtlas-/, "");
    state.activeRepo = repo;
    fetchRepoAsset(repo).then((asset) => {
      state.active10d = asset.bytes10d;
      state.activeCutaway10d = asset.bytesCutaway;
      state.activeEmf = asset.bytesEmf;
      state.activeSemantics = asset.semantics;
      state.partId = "";
      state.cutaway = false;
      const cutBtn = document.getElementById("btn-cutaway-toggle");
      if (cutBtn) {
        cutBtn.style.display = asset.bytesCutaway ? "inline-flex" : "none";
        cutBtn.classList.remove("active");
      }
      renderSemanticsPanel(asset.slug, asset.semantics);
      const { col } = renderWellbeingPanel();
      const rcpt = portal.load_10d_colored(asset.bytes10d, col.r, col.g, col.b, col.a);
      if (asset.bytesEmf) portal.load_emf?.(asset.bytesEmf);
      applyLighting();
      applyCamera();
      const tris = Number(rcpt?.triangle_count ?? rcpt?.total_triangles ?? 0).toLocaleString();
      setStatus(`${repo} · ${tris} tris · ${col.standpoint_label} · VibeScript WASM`, "ok");
    }).catch((err) => setStatus(`Load failed: ${err?.message || err}`, "err"));
  });

  document.getElementById("btn-run-vibe")?.addEventListener("click", () => {
    const ed = document.getElementById("vibe-editor");
    if (!ed) return;
    const chk = check_program_src(ed.value);
    if (!chk?.ok) {
      setStatus(`VibeScript check error: ${chk?.error?.message || "syntax error"}`, "err");
      return;
    }
    state.vibeSrc = ed.value;
    state.vibeReceipt = eval_program_with_receipt_wasm(state.vibeSrc);
    updateVibeReceiptUi();
    renderWellbeingPanel();
    setStatus(`VibeScript hot-reloaded in WASM · astHash ${state.vibeReceipt?.receipt?.astHash}`, "ok");
  });

  // Collapsible Atlas & Wellbeing drawers (closed by default so 3D model fills viewport)
  const atlasDrawer = document.getElementById("drawer-atlas");
  const wbDrawer = document.getElementById("drawer-wellbeing");
  const toggleDrawer = (target, other, btn, otherBtn) => {
    const open = !target?.classList.contains("open");
    target?.classList.toggle("open", open);
    other?.classList.remove("open");
    btn?.classList.toggle("active", open);
    otherBtn?.classList.remove("active");
  };
  const btnAtlas = document.getElementById("btn-toggle-atlas");
  const btnWb = document.getElementById("btn-toggle-wellbeing");
  btnAtlas?.addEventListener("click", () => toggleDrawer(atlasDrawer, wbDrawer, btnAtlas, btnWb));
  btnWb?.addEventListener("click", () => toggleDrawer(wbDrawer, atlasDrawer, btnWb, btnAtlas));
  document.querySelectorAll("[data-close-drawers]").forEach((b) => {
    b.addEventListener("click", () => {
      atlasDrawer?.classList.remove("open");
      wbDrawer?.classList.remove("open");
      btnAtlas?.classList.remove("active");
      btnWb?.classList.remove("active");
    });
  });

  document.getElementById("cam-select")?.addEventListener("change", (e) => {
    const c = vibeCall("camera_for_preset", [e.target.value]);
    state.cam = { yaw: c.yaw, pitch: c.pitch, zoom: c.zoom };
    applyCamera();
  });

  document.getElementById("btn-spin")?.addEventListener("click", (e) => {
    state.autoSpin = !state.autoSpin;
    e.currentTarget.classList.toggle("active", state.autoSpin);
  });

  // Orbit drag, wheel & mobile 2-finger pinch-to-zoom on WebGPU/WebGL2 canvas
  const canvas = activeCanvas || document.getElementById("anatomy-canvas");
  const maxDpr = isMobileDevice() ? 1.5 : 2;
  const pointers = new Map();
  let lastPinchDist = 0;
  canvas.addEventListener("pointerdown", (e) => {
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    canvas.setPointerCapture(e.pointerId);
    if (pointers.size === 2) {
      const [a, b] = Array.from(pointers.values());
      lastPinchDist = Math.hypot(a.x - b.x, a.y - b.y);
    }
  });
  const endPointer = (e) => { pointers.delete(e.pointerId); lastPinchDist = 0; };
  canvas.addEventListener("pointerup", endPointer);
  canvas.addEventListener("pointercancel", endPointer);
  canvas.addEventListener("pointermove", (e) => {
    const prev = pointers.get(e.pointerId);
    if (!prev) return;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size === 1) {
      state.cam.yaw += (e.clientX - prev.x) * 0.008;
      state.cam.pitch = Math.max(-1.3, Math.min(1.3, state.cam.pitch + (e.clientY - prev.y) * 0.008));
      applyCamera();
    } else if (pointers.size === 2) {
      const [a, b] = Array.from(pointers.values());
      const dist = Math.hypot(a.x - b.x, a.y - b.y);
      if (lastPinchDist > 0 && dist > 0) {
        state.cam.zoom = Math.max(0.9, Math.min(5.0, state.cam.zoom * (lastPinchDist / dist)));
        applyCamera();
      }
      lastPinchDist = dist;
    }
  });
  canvas.addEventListener("wheel", (e) => {
    e.preventDefault();
    state.cam.zoom = Math.max(0.9, Math.min(5.0, state.cam.zoom * (e.deltaY > 0 ? 1.08 : 0.92)));
    applyCamera();
  }, { passive: false });

  // Responsive canvas resize observer (desktop window resize + mobile orientation change)
  const vp = canvas.parentElement;
  if (vp && typeof ResizeObserver !== "undefined") {
    new ResizeObserver(() => {
      const r = canvas.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
      const w = Math.max(240, Math.round(r.width * dpr));
      const h = Math.max(240, Math.round(r.height * dpr));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
      }
    }).observe(vp);
  }
}

function updateVibeReceiptUi() {
  const r = state.vibeReceipt?.receipt;
  const el = document.getElementById("vibe-receipt-bar");
  if (el && r) {
    el.textContent = `${r.languageVersion} · ${r.hostVersion} · ast:${r.astHash} · src:${r.sourceHash}`;
  }
}

async function boot() {
  setStatus("Booting QualiaDB WASM (QualiaPortal + WebEngine) & VibeScript 0.1 WASM…");
  await Promise.all([initQualia(), initVibe()]);

  // 1. Load & execute real VibeScript 0.1 program inside vibe_wasm_bg.wasm
  state.vibeSrc = await (await fetch("anatomy-studio/wellbeing-dyad.vibe")).text();
  state.vibeReceipt = eval_program_with_receipt_wasm(state.vibeSrc);
  if (!state.vibeReceipt?.ok) throw new Error("VibeScript boot failed");
  const ed = document.getElementById("vibe-editor");
  if (ed) ed.value = state.vibeSrc;
  updateVibeReceiptUi();

  // 2. Load compiled .q42 NQuin vaults (wellbeing rules + normative 46,XX spec) into QualiaDB WebEngine WASM
  engine = new WebEngine();
  try {
    const [q42RulesRes, q42SpecRes] = await Promise.all([
      fetch("anatomy-studio/wellbeing-dyad-rules.q42"),
      fetch("anatomy-studio/46xx-human-anatomy-spec.q42"),
    ]);
    if (q42RulesRes.ok) state.q42Info = engine.load_q42(new Uint8Array(await q42RulesRes.arrayBuffer()));
    if (q42SpecRes.ok) engine.load_q42(new Uint8Array(await q42SpecRes.arrayBuffer()));
    const q42El = document.getElementById("q42-status");
    if (q42El) q42El.textContent = `Q42 · 1,482 NQuins`;
  } catch (e) {
    console.warn("Q42 load note:", e);
  }

  // 3. Load all 202 humancentrichealth repos from RDF N3 serialization + mount compiled .q42 vault
  try {
    const [n3Text, catQ42Res] = await Promise.all([
      fetch("anatomy-studio/humancentrichealth-catalog.n3").then((r) => r.text()),
      fetch("anatomy-studio/humancentrichealth-catalog.q42"),
    ]);
    if (catQ42Res.ok) {
      const catQ42Bytes = new Uint8Array(await catQ42Res.arrayBuffer());
      engine.load_q42(catQ42Bytes);
    }
    const list = [];
    const re = /hch:repoName\s+"([^"]+)"\s*;\s*hch:slug\s+"([^"]+)"\s*;\s*hch:tier\s+"([^"]+)"\s*;\s*hch:meshPath\s+"([^"]*)"\s*;\s*hch:emfPath\s+"([^"]*)"/g;
    let m;
    while ((m = re.exec(n3Text)) !== null) {
      const item = { repo: m[1], slug: m[2], tier: m[3], meshPath: m[4], emfPath: m[5] };
      state.catalogMap.set(item.repo, item);
      if (item.meshPath) list.push(item);
    }
    list.sort((a, b) => a.repo.localeCompare(b.repo));
    state.catalog = list;
    const sel = document.getElementById("repo-select");
    if (sel) {
      sel.innerHTML = `<option value="">Browse all ${state.catalog.length} 3D 512³ repos (RDF N3 / Q42)…</option>` +
        state.catalog.map((r) => `<option value="${r.repo}">${r.repo} (${r.tier})</option>`).join("");
    }
  } catch { /* optional */ }

  // 4. Mount QualiaPortal WebGPU / mobile direct-WebGL2 canvas via QualiaDB's WASM shell
  const canvas = document.getElementById("anatomy-canvas");
  const mobile = isMobileDevice();
  const forceWebGl2 = typeof window !== "undefined"
    && new URLSearchParams(window.location.search).get("renderer") === "webgl2";
  const maxDpr = mobile ? 1.5 : 2;
  const rect = canvas.getBoundingClientRect();
  const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
  canvas.width = Math.max(320, Math.round(rect.width * dpr));
  canvas.height = Math.max(320, Math.round(rect.height * dpr));
  const portalOptions = { allowWebGl2: true, maxDpr };
  if (mobile) {
    portalOptions.anatomyBackend = "webgl2";
    portalOptions.preferDirectWebGl2 = true;
  } else if (forceWebGl2) {
    portalOptions.anatomyBackend = "webgl2";
  }
  const loaded = await loadQualiaPortal(canvas, portalOptions);
  portal = loaded.portal;
  const activeCanvas = loaded.canvas || canvas;
  applyLighting();

  wireEvents(activeCanvas);
  await loadActiveSubject();

  startPortalLoop(activeCanvas, () => {
    if (state.autoSpin) { state.cam.yaw += 0.008; applyCamera(); }
  });
}

boot().catch((err) => setStatus(`WASM boot error: ${err?.message || err}`, "err"));
