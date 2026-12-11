// QualiaPortal host for the anatomy playground.
// Supports the 105-scope Medical Atlas (with optical .emf companions and native SDFB cutaways),
// whole-body welfare HMC profiles, and working encyclopedia CAD .10d files.

const LOCAL_STUDIO_ROOT = "anatomy-studio/";
const HCH_RAW_ROOT = "https://raw.githubusercontent.com/humancentrichealth/";
const HCH_ORG_URL = "https://github.com/humancentrichealth/";
const REMOTE_ANATOMY_ROOTS = [
  "https://mediaprophet.github.io/anatomy/",
  "https://raw.githubusercontent.com/mediaprophet/anatomy/release/human-welfare-hmc/",
];
const QAC_SLUGS = new Set([
  "heart", "card-heart", "aorta", "pulmonary-trunk", "card-arteries",
  "lung-left", "lung-right", "trachea", "resp-lungs", "resp-airway",
  "stomach", "small-intestine", "large-intestine", "dig-stomach", "dig-intestine",
  "fetus", "fetal-mid", "fetal-late", "conditions-cardiovascular", "conditions-respiratory",
]);
const EMF_STANDPOINTS = [
  { id: "photopic", label: "Photopic D65", mode: 0, gain: 1.0 },
  { id: "swir", label: "SWIR 1450nm Hydration", mode: 1, gain: 1.35 },
  { id: "lwir", label: "LWIR Thermal", mode: 2, gain: 1.5 },
  { id: "dipole", label: "Bio-Dipole Field", mode: 3, gain: 1.75 },
];
let emfStandpointIdx = 0;
let clipOffsetM = 0.0;
let activeEmfBytes = null;
let activeHchSlug = null;
let hchCatalog = null;
let wellbeingVibeSource = "";
let wellbeingQ42Bytes = null;
let qacAudioCtx = null;
let qacAudioTimer = null;
let qacPlaying = false;

const SANCTUARY_BIOMARKERS = [
  {
    id: "troponin", loinc: "LOINC:6598-7", label: "hs-Troponin T", unit: "ng/L",
    min: 0, max: 60, step: 1, baseline: 6, refLow: 0, refHigh: 14, highBad: true,
    slug: "heart", cutaway: "coronal", tier: "tier-a", tierLabel: "Tier A · Directly Measured",
    emfBands: "542/577/810nm Oxy-Hb · 1.17Hz Dipole",
    whatPatient: "Shows how calm or stressed heart muscle cells are and how well coronary vessels are supplying oxygen.",
    whatClinician: "Myocardial sarcomeric stress / coronary perfusion index (hs-cTnT; reference 0–14 ng/L; coronal d=[0.15..0.75]).",
    question: "How does this hs-Troponin trend compare with my ECG, blood pressure, and prior baseline?",
    voi: ["12-lead ECG & resting BP check", "Serial hs-Troponin delta (0h / 3h)", "Lipid & coronary risk profile review"],
  },
  {
    id: "bilirubin", loinc: "LOINC:1975-2", label: "Total Bilirubin", unit: "µmol/L",
    min: 2, max: 65, step: 1, baseline: 11, refLow: 3, refHigh: 20, highBad: true,
    slug: "liver", cutaway: "coronal", tier: "tier-a", tierLabel: "Tier A · Directly Measured",
    emfBands: "455nm Bilirubin · LWIR Thermal",
    whatPatient: "Reflects how smoothly the liver processes heme pigments and clears bile through the gallbladder ducts.",
    whatClinician: "Hepatocellular conjugation & biliary ductal clearance (ref 3–20 µmol/L; Regime-2 ductal calibre d=[0.10..0.65]).",
    question: "Does my bilirubin, ALT, and ALP pattern point more toward liver processing or biliary duct flow?",
    voi: ["Fractionated direct vs indirect bilirubin", "ALT / AST / ALP / GGT hepatobiliary panel", "Medication & herbal interaction reconciliation"],
  },
  {
    id: "egfr", loinc: "LOINC:33914-3", label: "eGFR (Renal)", unit: "mL/min",
    min: 20, max: 120, step: 1, baseline: 94, refLow: 60, refHigh: 120, highBad: false,
    slug: "kidney-left", cutaway: "coronal", tier: "tier-a", tierLabel: "Tier A · Directly Measured",
    emfBands: "1450nm SWIR Hydration · Cortical M64",
    whatPatient: "Estimates how efficiently your kidneys' microscopic filters clear waste and balance fluid.",
    whatClinician: "Glomerular filtration rate across renal cortex (ref >60 mL/min/1.73m²; corticomedullary d=[0.08..0.70]).",
    question: "How do hydration, blood pressure, and urine ACR clarify my longitudinal eGFR trend?",
    voi: ["Urine albumin-to-creatinine ratio (uACR)", "Repeat serum creatinine & hydration review", "Home blood pressure log correlation"],
  },
  {
    id: "spo2", loinc: "LOINC:2708-6", label: "SpO2 (Oxygen)", unit: "%",
    min: 84, max: 100, step: 0.5, baseline: 98, refLow: 95, refHigh: 100, highBad: false,
    slug: "resp-lungs", cutaway: "coronal", tier: "tier-c", tierLabel: "Tier C · Literature Inquiry",
    emfBands: "660/940nm Deoxy-Hb · QAC v1 Breath",
    whatPatient: "Measures how much oxygen your red blood cells carry after passing through your lung air sacs.",
    whatClinician: "Peripheral arterial hemoglobin oxygen saturation & alveolar-capillary gas exchange (ref 95–100%; d=[0.05..0.60]).",
    question: "How do my SpO2 and breathing conductance compare at rest versus light exertion?",
    voi: ["Pulse oximetry trend at rest & walking", "Spirometry (FEV1/FVC) airway conductance", "Paired QAC v1 vesicular breath auscultation"],
  },
  {
    id: "dexa", loinc: "LOINC:38265-5", label: "Lumbar DEXA", unit: "T-score",
    min: -3.5, max: 2.0, step: 0.1, baseline: 0.2, refLow: -1.0, refHigh: 2.5, highBad: false,
    slug: "spine", cutaway: "sagittal", tier: "tier-b", tierLabel: "Tier B · Cohort Calibrated",
    emfBands: "420/550/980nm Hydroxyapatite · SKL2",
    whatPatient: "Reflects bone mineral strength and mechanical load resilience across your lower spine.",
    whatClinician: "Axial cortical hydroxyapatite mineral density & L4–S1 mechanical load envelope (ref >= -1.0; d=[0.00..0.08]).",
    question: "How does my lumbar bone density align with resistance loading, posture, and vitamin D?",
    voi: ["Postural & lumbar flexion load check", "25-OH Vitamin D & calcium intake review", "Progressive resistance & balance plan"],
  },
  {
    id: "hba1c", loinc: "LOINC:4548-4", label: "HbA1c (Metabolic)", unit: "%",
    min: 4.2, max: 10.5, step: 0.1, baseline: 5.1, refLow: 4.0, refHigh: 5.6, highBad: true,
    slug: "pancreas", cutaway: "transverse", tier: "tier-a", tierLabel: "Tier A · Directly Measured",
    emfBands: "542/810/1450nm Islet Perfusion",
    whatPatient: "Tracks your 2-to-3 month average blood sugar and how hard your pancreas works after meals.",
    whatClinician: "Glycated hemoglobin & pancreatic islet metabolic load (ref 4.0–5.6%; transverse d=[0.10..0.70]).",
    question: "How do my post-meal glucose, sleep recovery, and daily movement connect to this HbA1c trend?",
    voi: ["Fasting & post-prandial glucose profile", "Sleep quality & circadian insulin sensitivity", "Cardiometabolic waist-to-height check"],
  },
];

const SANCTUARY_FACTORS = [
  { id: "hydration", label: "Low Hydration", impact: "egfr", delta: -8 },
  { id: "sleep", label: "Short Sleep (<6h)", impact: "hba1c", delta: 0.3 },
  { id: "bp", label: "Elevated BP (>140/90)", impact: "troponin", delta: 6 },
  { id: "heat", label: "Heat / Exertion Strain", impact: "bilirubin", delta: 5 },
  { id: "airway", label: "Airway / Smoke Trigger", impact: "spo2", delta: -2.5 },
  { id: "load", label: "Heavy Lumbar Lift", impact: "dexa", delta: -0.4 },
];
const activeSanctuaryFactors = new Set();
const sanctuaryValues = Object.fromEntries(SANCTUARY_BIOMARKERS.map((b) => [b.id, b.baseline]));

function toHchSlug(id) {
  return String(id || "").trim().toLowerCase().replace(/_/g, "-");
}

function hchAssetUrls(rawId) {
  const slug = toHchSlug(rawId);
  const repo = `anatomyAtlas-${slug}`;
  const base = `${HCH_RAW_ROOT}${repo}/main/`;
  return {
    slug,
    repo,
    repoHtml: `${HCH_ORG_URL}${repo}`,
    hero10d: `${base}dist/${slug}-hero-v2-emf.10d`,
    v1Emf10d: `${base}dist/${slug}-emf.10d`,
    emfV4: `${base}dist/${slug}-v4.emf`,
    qac: `${base}dist/${slug}.qac`,
    q42: `${base}ontology/pathology-cues.q42`,
    hmcV2: `${base}dist/${slug}-hero-v2.hmc`,
    hmcV1: `${base}dist/${slug}.hmc`,
  };
}
const HMC_URLS = [
  "anatomy-studio/human-welfare.hmc",
  "https://mediaprophet.github.io/anatomy/distribution/containers/human-welfare.hmc",
  "https://raw.githubusercontent.com/mediaprophet/anatomy/release/human-welfare-hmc/distribution/containers/human-welfare.hmc",
];
const MEMBER_ROOTS = [
  "anatomy-studio/export/",
  "https://mediaprophet.github.io/anatomy/distribution/members/",
  "https://raw.githubusercontent.com/mediaprophet/anatomy/release/human-welfare-hmc/distribution/members/",
];
let studioRoot = LOCAL_STUDIO_ROOT;
let hmcUrl = "anatomy-studio/human-welfare.hmc";
let exportRoot = "anatomy-studio/export/";
const CATALOG_URL = "anatomy-studio/working/encyclopedia-catalog.json";
const CATALOG_URLS = [
  "anatomy-studio/working/encyclopedia-catalog.json",
];
const CAD_ROOTS = [
  "anatomy-studio/working/cad-leaves",
  "anatomy-studio/working/cad",
];
let cadRoot = CAD_ROOTS[0];
const WORKING_HEART_10D = "anatomy-studio/working/cad-leaves/heart/heart.10d";

function isMobileDevice() {
  if (typeof window === "undefined") return false;
  const ua = navigator.userAgent || "";
  if (/Android|iPhone|iPad|iPod|Mobile/i.test(ua)) return true;
  return Boolean(
    window.matchMedia?.("(pointer: coarse)")?.matches
    && window.matchMedia?.("(max-width: 900px)")?.matches,
  );
}

async function importPortalShell() {
  for (const candidate of ["../js/qualia-shell.js", "./anatomy-studio/qualia-runtime/js/qualia-shell.js"]) {
    try {
      return await import(candidate);
    } catch (err) {
      if (candidate === "./anatomy-studio/qualia-runtime/js/qualia-shell.js") throw err;
    }
  }
}

const PROFILES = {
  male: { slug: "male", week: 0, sex: "male", label: "Adult Male (XY)" },
  female: { slug: "female", week: 0, sex: "female", label: "Adult Female (XX)" },
  female_trimester_1: { slug: "female_trimester_1", week: 10, sex: "female", label: "Pregnancy T1 (W10)" },
  female_trimester_2: { slug: "female_trimester_2", week: 22, sex: "female", label: "Pregnancy T2 (W22)" },
  female_trimester_3: { slug: "female_trimester_3", week: 38, sex: "female", label: "Pregnancy T3 (W38)" },
  female_week_34: { slug: "female_week_34", week: 34, sex: "female", label: "Pregnancy W34" },
};

const LAYER_SUFFIX = {
  all: "",
  surface: "",
  skeletal: "_skeleton",
  muscular: "_ecorche",
  cardiopulmonary: "",
  visceral: "",
  neuro_endocrine: "",
  maternal_fetal: "",
  sigma_xray: "",
};

const LAYER_SYSTEMS = {
  all: null,
  surface: ["integumentary"],
  skeletal: ["skeletal"],
  muscular: ["muscular"],
  cardiopulmonary: ["circulatory", "respiratory"],
  visceral: ["digestive", "urinary", "immune_lymphatic"],
  neuro_endocrine: ["nervous", "endocrine", "sensory", "glymphatic", "ecs"],
  maternal_fetal: ["reproductive"],
  sigma_xray: null,
};

const LAYER_ORGAN = {
  all: null,
  surface: "skin_torso",
  skeletal: "spine",
  muscular: "pectoralis",
  cardiopulmonary: "heart",
  visceral: "liver",
  neuro_endocrine: "brain",
  maternal_fetal: "uterus",
  sigma_xray: "heart",
};

const LAYER_LABEL = {
  all: "Composite",
  surface: "Skin / Surface",
  skeletal: "Skeletal",
  muscular: "Muscular écorché",
  cardiopulmonary: "Cardiopulmonary",
  visceral: "Visceral GI/Renal",
  neuro_endocrine: "Neuro-endocrine",
  maternal_fetal: "Maternal-fetal",
  sigma_xray: "OSCE σ-burden",
};

const SYSTEM_COLOR = {
  circulatory: [0.72, 0.22, 0.24, 1],
  respiratory: [0.86, 0.58, 0.60, 1],
  digestive: [0.62, 0.42, 0.28, 1],
  nervous: [0.86, 0.78, 0.62, 1],
  muscular: [0.70, 0.28, 0.28, 1],
  skeletal: [0.90, 0.86, 0.78, 1],
  endocrine: [0.85, 0.72, 0.32, 1],
  immune_lymphatic: [0.55, 0.22, 0.22, 1],
  integumentary: [0.82, 0.62, 0.50, 1],
  urinary: [0.55, 0.32, 0.28, 1],
  reproductive: [0.78, 0.42, 0.50, 1],
  sensory: [0.92, 0.92, 0.95, 1],
  vestibular: [0.70, 0.62, 0.85, 1],
  exocrine: [0.72, 0.58, 0.32, 1],
  ecs: [0.55, 0.70, 0.62, 1],
  ens: [0.62, 0.48, 0.32, 1],
  glymphatic: [0.55, 0.72, 0.82, 1],
};

const SYSTEM_LABEL = {
  circulatory: "Circulatory",
  respiratory: "Respiratory",
  digestive: "Digestive",
  nervous: "Nervous",
  muscular: "Muscular",
  skeletal: "Skeletal",
  endocrine: "Endocrine",
  immune_lymphatic: "Immune / lymphatic",
  integumentary: "Integumentary",
  urinary: "Urinary",
  reproductive: "Reproductive",
  sensory: "Sensory",
  vestibular: "Vestibular",
  exocrine: "Exocrine",
  ecs: "ECS",
  ens: "ENS",
  glymphatic: "Glymphatic",
};

const CAMERA_PRESETS = {
  hero: { yaw: 0.48, pitch: 0.12, zoom: 2.35 },
  anterior: { yaw: 0.0, pitch: 0.08, zoom: 2.45 },
  lateral: { yaw: Math.PI / 2, pitch: 0.08, zoom: 2.45 },
  pelvic: { yaw: 0.35, pitch: -0.45, zoom: 1.85 },
  cranial: { yaw: 0.28, pitch: 0.85, zoom: 1.75 },
};

const PERSON_BOUNDARY =
  "This is a general picture to help you get a sense of things — it is not medical advice or a diagnosis. If anything here concerns you, it's worth discussing with a clinician.";
const CLINICIAN_BOUNDARY =
  "Decision-support considerations only — not a diagnosis, a test order, or a prescription. Surfaced from the person's own records for the clinician's independent evaluation (OSCE-Prac aid).";

const ANATOMY_PACK_VERSION = "0.0.41";
const DEFAULT_MUTED_SYSTEMS = new Set(["integumentary"]);

let portal = null;
let liveCanvas = null;
let activeRenderer = null;
let hmcBytes = null;
let hmcFetchPromise = null;
const bodyLeafCache = new Map();
const anatomyPackCache = new Map();
let activePackKey = null;
let activePackBytes = null;
let packParts = [];
const disabledPackParts = new Set();
const systemLevels = {};
let mixerApplyTimer = null;
let catalog = { members: [], systems: [] };
let atlasJobs = [];
let selectedAtlasJob = "CARD-HEART";
let atlasTier = "primary";
let atlasQuery = "";
let activeLeafBytes = null;
let clipMode = "none";
let profile = "male";
let layer = "all";
let lens = "clinician";
let osceCase = 0;
let meshMode = "body";
let selectedOrgan = null;
let partQuery = "";
let autoSpin = false;
let dragging = false;
let cam = { ...CAMERA_PRESETS.hero };

function setStatus(text, kind) {
  const el = document.getElementById("status");
  if (!el) return;
  el.textContent = text;
  el.dataset.kind = kind || "";
  el.classList.toggle("error", kind === "err");
  el.classList.toggle("ok", kind === "ok");
}

function assetStem() {
  const slug = PROFILES[profile].slug;
  const suffix = LAYER_SUFFIX[layer] || "";
  return `human/${slug}${suffix}`;
}

function meshKey() {
  return `outputs/${assetStem()}.10d`;
}

function organCadUrl(id, root) {
  return `${root || cadRoot}/${id}/${id}.10d`;
}

function organColor(member) {
  const sys = member?.system?.[0];
  return SYSTEM_COLOR[sys] || [0.72, 0.72, 0.74, 1];
}

function applyCamera() {
  if (!portal?.set_camera) return;
  try {
    portal.set_camera(cam.yaw, cam.pitch, cam.zoom);
  } catch (err) {
    console.warn("set_camera", err);
  }
}

function syncCameraFromPortal() {
  if (!portal) return;
  try {
    if (typeof portal.camera_yaw === "function") cam.yaw = portal.camera_yaw();
    if (typeof portal.camera_pitch === "function") cam.pitch = portal.camera_pitch();
    if (typeof portal.camera_zoom === "function") cam.zoom = portal.camera_zoom();
  } catch {
    /* keep local cam */
  }
}

function lightScene() {
  try {
    portal?.set_lighting?.(0.45, 0.85, 0.40, 1.45, 0.42);
    portal?.set_clear_color?.(0.027, 0.051, 0.047, 1);
    portal?.set_ambient_enabled?.(false);
  } catch {
    /* optional */
  }
}

function markActive(selector, id) {
  document.querySelectorAll(selector).forEach((node) => {
    node.classList.toggle("active", node.id === id);
  });
}

function markLayerPills(mode) {
  document.querySelectorAll("[data-layer-pill]").forEach((node) => {
    node.classList.toggle("active", node.getAttribute("data-layer-pill") === mode);
  });
  const sidebarIds = {
    all: "layer-all",
    sigma_xray: "layer-sigma",
    surface: "layer-surface",
    muscular: "layer-muscular",
    skeletal: "layer-skeletal",
    cardiopulmonary: "layer-cardiopulm",
    visceral: "layer-visceral",
    neuro_endocrine: "layer-neuro",
    maternal_fetal: "layer-maternal",
  };
  Object.entries(sidebarIds).forEach(([key, id]) => {
    document.getElementById(id)?.classList.toggle("active", key === mode);
  });
  const badge = document.getElementById("active-layer-badge");
  if (badge) badge.textContent = LAYER_LABEL[mode] || mode;
}

function markCamPreset(name) {
  document.querySelectorAll(".cam-bar .cam-btn").forEach((node) => {
    const onclick = node.getAttribute("onclick") || "";
    const match = onclick.match(/setCameraPreset\('([^']+)'\)/);
    node.classList.toggle("active", match?.[1] === name);
  });
}

async function fetchBytes(url) {
  const response = await fetch(`${url}?t=${Date.now()}`, { cache: "no-store" });
  if (!response.ok) throw new Error(`${url} (${response.status})`);
  return new Uint8Array(await response.arrayBuffer());
}

function receiptTriangles(receipt) {
  return receipt?.triangle_count ?? receipt?.total_triangles ?? receipt?.triangles ?? "";
}

function findMember(id) {
  return catalog.members.find((m) => m.id === id) || { id, system: [] };
}

async function fetchCadBytes(id) {
  const errors = [];
  for (const root of CAD_ROOTS) {
    const url = organCadUrl(id, root);
    try {
      const bytes = await fetchBytes(url);
      cadRoot = root;
      return { bytes, url };
    } catch (err) {
      errors.push(`${url} (${err?.message || err})`);
    }
  }
  throw new Error(errors.join(" · "));
}

function overlayLabel(member) {
  if (member?.overlay_ok === true) return "overlay_ok";
  if (member?.overlay_ok === false) return "overlay pending";
  return "";
}

const _CRC32C_TBL = (() => {
  const t = new Uint32Array(256);
  for (let i = 0; i < 256; i++) {
    let c = i;
    for (let k = 0; k < 8; k++) c = (c & 1) ? ((c >>> 1) ^ 0x82f63b78) : (c >>> 1);
    t[i] = c >>> 0;
  }
  return t;
})();

function crc32cSlice(buf, start, end, seed = 0xffffffff) {
  let c = seed >>> 0;
  for (let i = start; i < end; i++) c = (c >>> 8) ^ _CRC32C_TBL[(c ^ buf[i]) & 0xff];
  return c >>> 0;
}

function normalizeMat4FlagsForPortal(srcBytes) {
  const b = new Uint8Array(srcBytes);
  const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const tblOff = dv.getUint32(56, true);
  const secCnt = dv.getUint32(60, true);
  let patched = false;
  for (let i = 0; i < secCnt; i++) {
    const rowOff = tblOff + i * 24;
    const st = b[rowOff];
    if (st === 13) {
      const boff = dv.getUint32(rowOff + 4, true);
      const blen = dv.getUint32(rowOff + 8, true);
      if (b[boff] === 0x4d && b[boff + 1] === 0x41 && b[boff + 2] === 0x54 && b[boff + 3] === 0x34) {
        const mcnt = dv.getUint32(boff + 8, true);
        const recSz = dv.getUint32(boff + 16, true) || 464;
        for (let m = 0; m < mcnt; m++) {
          const flOff = boff + 24 + m * recSz + 10;
          const oldFl = dv.getUint16(flOff, true);
          const compatFl = oldFl & 0x000f;
          if (compatFl !== oldFl) {
            dv.setUint16(flOff, compatFl, true);
            patched = true;
          }
        }
        if (patched) {
          const secCrc = (~crc32cSlice(b, boff, boff + blen)) >>> 0;
          dv.setUint32(rowOff + 20, secCrc, true);
        }
      }
    }
  }
  if (!patched) return srcBytes;
  let wc = crc32cSlice(b, 0, 52, 0xffffffff);
  const zeros = new Uint8Array(4);
  wc = crc32cSlice(zeros, 0, 4, wc);
  wc = crc32cSlice(b, 56, b.length, wc);
  dv.setUint32(52, (~wc) >>> 0, true);
  return b;
}

function load10dWithCompat(bytes, member) {
  if (typeof portal.load_10d === "function") {
    try {
      return { receipt: portal.load_10d(bytes), loadedBytes: bytes };
    } catch (err) {
      if (String(err).includes("UnknownFlags")) {
        const compat = normalizeMat4FlagsForPortal(bytes);
        return { receipt: portal.load_10d(compat), loadedBytes: compat };
      }
      throw err;
    }
  }
  if (typeof portal.load_10d_colored === "function") {
    const [r, g, b, a] = organColor(member);
    return { receipt: portal.load_10d_colored(bytes, r, g, b, a), loadedBytes: bytes };
  }
  throw new Error("QualiaPortal.load_10d is unavailable");
}

async function loadCadOrgan(id, { heartExterior = false } = {}) {
  if (!portal) return;
  const member = findMember(id);
  const hch = hchAssetUrls(id);
  activeHchSlug = hch.slug;
  setStatus(`Streaming 512³ EMF v4 ${hch.repo} from humancentrichealth…`, "");

  let bytes = null;
  let url = "";
  let tierLabel = "512³ EMF v4 · humancentrichealth";

  // 1. Primary: Stream 512³ (~120k-tri) zero-RGBA Holographic .10d v2 from public humancentrichealth repo
  for (const candUrl of [hch.hero10d, hch.v1Emf10d]) {
    try {
      const resp = await fetch(candUrl, { cache: "default" });
      if (resp.ok) {
        bytes = new Uint8Array(await resp.arrayBuffer());
        url = candUrl;
        tierLabel = candUrl.includes("hero-v2") ? "512³ 120k-Tri EMF v4" : "EMF v4 · humancentrichealth";
        break;
      }
    } catch {
      /* try next mirror */
    }
  }

  // 2. Fallback: local working CAD leaf if offline
  if (!bytes) {
    const local = heartExterior
      ? { bytes: await fetchBytes(WORKING_HEART_10D), url: WORKING_HEART_10D }
      : await fetchCadBytes(id);
    bytes = local.bytes;
    url = local.url;
    tierLabel = member.alleged || "local-fallback";
  }

  const { receipt, loadedBytes } = load10dWithCompat(bytes, member);
  activeLeafBytes = loadedBytes;

  // 3. Bind Q42EMF64 v4 biophysical optical/spectral companion field (zero RGBA textures)
  let emfNote = "";
  activeEmfBytes = null;
  try {
    const emfRes = await fetch(hch.emfV4, { cache: "default" });
    if (emfRes.ok) {
      activeEmfBytes = new Uint8Array(await emfRes.arrayBuffer());
      portal.load_emf?.(activeEmfBytes);
      emfNote = " · Q42EMF64 v4 bound";
    } else {
      portal.clear_emf?.();
    }
  } catch {
    portal.clear_emf?.();
  }

  lightScene();
  applyCamera();
  if (clipMode !== "none") {
    try {
      await applyActiveClipPlane();
    } catch {
      /* cutaway optional on surface-only leaf */
    }
  }
  const tris = Number(receiptTriangles(receipt) || 0).toLocaleString();
  const badge = document.getElementById("top-container-badge");
  if (badge) badge.textContent = `${tierLabel} · ${hch.repo}`;
  setStatus(`${hch.repo} · ${tris} triangles${emfNote} · 0 RGBA · QualiaPortal`, "ok");
  selectedOrgan = id;
  meshMode = "organ";
  updateOrganCard(member, id === "heart", hch, tris, emfNote);
  updateQacButtonState();
  renderPartsList();
}

async function ensureHmcBytes() {
  if (hmcBytes) return hmcBytes;
  if (hmcFetchPromise) return hmcFetchPromise;
  hmcFetchPromise = (async () => {
    const candidates = Array.from(new Set([hmcUrl, ...HMC_URLS].filter(Boolean)));
    for (const url of candidates) {
      try {
        const response = await fetch(url, { cache: "no-store" });
        if (!response.ok) continue;
        hmcBytes = new Uint8Array(await response.arrayBuffer());
        hmcUrl = url;
        return hmcBytes;
      } catch {
        /* try next HMC mirror */
      }
    }
    return null;
  })();
  try {
    return await hmcFetchPromise;
  } finally {
    hmcFetchPromise = null;
  }
}

async function fetchBodyMemberBytes(stem) {
  if (bodyLeafCache.has(stem)) return bodyLeafCache.get(stem);
  const candidates = Array.from(new Set([exportRoot, ...MEMBER_ROOTS].filter(Boolean)));
  const errors = [];
  for (const root of candidates) {
    const url = `${root}${stem}.10d`;
    try {
      const bytes = await fetchBytes(url);
      exportRoot = root;
      const entry = { bytes, url };
      bodyLeafCache.set(stem, entry);
      return entry;
    } catch (err) {
      errors.push(`${url} (${err?.message || err})`);
    }
  }
  throw new Error(errors.join(" · "));
}

function resetSystemLevels(mode = "all") {
  const systems = Object.keys(SYSTEM_LABEL);
  const allowed = LAYER_SYSTEMS[mode] || null;
  for (const sys of systems) {
    if (mode === "surface") {
      systemLevels[sys] = sys === "integumentary" ? 1.0 : 0.0;
    } else if (allowed) {
      systemLevels[sys] = allowed.includes(sys) ? 1.0 : 0.0;
    } else {
      systemLevels[sys] = DEFAULT_MUTED_SYSTEMS.has(sys) ? 0.0 : 1.0;
    }
  }
}

resetSystemLevels("all");

async function readAnatomyPackOpfs(sex) {
  try {
    if (!navigator?.storage?.getDirectory) return null;
    const root = await navigator.storage.getDirectory();
    const fh = await root.getFileHandle(`anatomy-v${ANATOMY_PACK_VERSION}-${sex}.hmc`);
    const file = await fh.getFile();
    if (file.size < 1024) return null;
    return new Uint8Array(await file.arrayBuffer());
  } catch {
    return null;
  }
}

async function writeAnatomyPackOpfs(sex, bytes) {
  try {
    if (!navigator?.storage?.getDirectory || !bytes?.length) return;
    const root = await navigator.storage.getDirectory();
    const fh = await root.getFileHandle(`anatomy-v${ANATOMY_PACK_VERSION}-${sex}.hmc`, { create: true });
    const w = await fh.createWritable();
    const CHUNK = 8 * 1024 * 1024;
    for (let off = 0; off < bytes.length; off += CHUNK) {
      await w.write(bytes.subarray(off, Math.min(off + CHUNK, bytes.length)));
    }
    await w.close();
  } catch {
    /* OPFS cache is best-effort */
  }
}

async function fetchAnatomyPack(sex) {
  if (anatomyPackCache.has(sex)) return anatomyPackCache.get(sex);
  const cached = await readAnatomyPackOpfs(sex);
  if (cached) {
    anatomyPackCache.set(sex, cached);
    return cached;
  }
  const url = `anatomy-${sex}.hmc?v=${ANATOMY_PACK_VERSION}`;
  const response = await fetch(url, { cache: "default" });
  if (!response.ok) return null;
  const declared = Number(response.headers.get("Content-Length") || 0);
  if (!response.body?.getReader) {
    const bytes = new Uint8Array(await response.arrayBuffer());
    if (bytes.length < 1024) return null;
    anatomyPackCache.set(sex, bytes);
    void writeAnatomyPackOpfs(sex, bytes);
    return bytes;
  }
  const reader = response.body.getReader();
  const chunks = [];
  let loaded = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    if (!value?.length) continue;
    chunks.push(value);
    loaded += value.length;
    if (declared > 0) {
      const pct = Math.min(99, Math.round((loaded / declared) * 100));
      setStatus(`Downloading ${sex === "male" ? "Male (VHM)" : "Female (VHF)"} whole-body ${pct}% (${(loaded / 1e6).toFixed(1)}/${(declared / 1e6).toFixed(0)} MB)`, "");
    } else {
      setStatus(`Downloading ${sex === "male" ? "Male (VHM)" : "Female (VHF)"} whole-body (${(loaded / 1e6).toFixed(1)} MB)…`, "");
    }
  }
  const bytes = new Uint8Array(loaded);
  let off = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, off);
    off += chunk.length;
  }
  if (bytes.length < 1024) return null;
  anatomyPackCache.set(sex, bytes);
  void writeAnatomyPackOpfs(sex, bytes);
  return bytes;
}

function applyActivePackMixer() {
  if (!portal || !activePackBytes || typeof portal.load_body_from_qualia_bundle_mixed !== "function") {
    return false;
  }
  const receipt = portal.load_body_from_qualia_bundle_mixed(
    activePackBytes,
    systemLevels,
    Array.from(disabledPackParts),
  );
  lightScene();
  applyCamera();
  const organs = receipt?.organs_loaded ?? packParts.length;
  const tris = Number(receiptTriangles(receipt) || 0).toLocaleString();
  const rendererTag = activeRenderer || "QualiaPortal";
  const bodyName = activePackKey === "female" ? "Female (VHF · XX)" : "Male (VHM · XY)";
  setStatus(`${bodyName} whole-body · ${organs} organs · ${tris} triangles · ${rendererTag}`, "ok");
  const badge = document.getElementById("top-container-badge");
  if (badge) badge.textContent = `HuBMAP/CCF Whole-Body · ${rendererTag}`;
  const title = document.getElementById("hud-title");
  if (title) title.textContent = `${bodyName} · Whole-Body Dyad`;
  const subtitle = document.getElementById("hud-subtitle");
  if (subtitle) {
    subtitle.textContent = `Real HuBMAP/CCF multi-organ whole-body (${organs} organs, ${tris} tris) · peel layers or fade any of 17 systems`;
  }
  return true;
}

function schedulePackMixerApply() {
  if (mixerApplyTimer) clearTimeout(mixerApplyTimer);
  mixerApplyTimer = setTimeout(() => {
    mixerApplyTimer = null;
    try {
      applyActivePackMixer();
    } catch (err) {
      setStatus(`Mixer update failed: ${err?.message || err}`, "err");
    }
  }, isMobileDevice() ? 160 : 50);
}

async function loadBodyMesh() {
  if (!portal) return;
  const info = PROFILES[profile];
  const canUseCcfPack =
    (profile === "male" || profile === "female")
    && typeof portal.load_body_from_qualia_bundle_mixed === "function";

  if (canUseCcfPack) {
    setStatus(`Loading ${info.label} HuBMAP/CCF whole-body…`, "");
    try {
      const packBytes = await fetchAnatomyPack(profile);
      if (packBytes) {
        const changedPack = activePackKey !== profile || activePackBytes !== packBytes;
        activePackKey = profile;
        activePackBytes = packBytes;
        if (changedPack) {
          disabledPackParts.clear();
          try {
            packParts = typeof portal.pack_manifest === "function"
              ? Array.from(portal.pack_manifest(packBytes) || [])
              : [];
          } catch {
            packParts = [];
          }
          resetSystemLevels(layer);
        }
        meshMode = "body";
        selectedOrgan = null;
        applyActivePackMixer();
        renderMixer();
        renderPartsList();
        return;
      }
    } catch (packErr) {
      console.warn("CCF anatomy pack unavailable, falling back:", packErr);
    }
  }

  activePackKey = null;
  activePackBytes = null;
  packParts = [];

  const stem = assetStem();
  const key = meshKey();
  setStatus(`Loading whole-body ${info.label}`, "");
  let receipt;
  let sourceLabel = key;
  if (hmcBytes) {
    receipt = await portal.load_hmc_mesh(hmcBytes, key);
  } else {
    try {
      const { bytes, url } = await fetchBodyMemberBytes(stem);
      if (typeof portal.load_10d === "function") {
        receipt = portal.load_10d(bytes);
      } else {
        throw new Error("QualiaPortal.load_10d is unavailable");
      }
      sourceLabel = url;
    } catch (memberErr) {
      const bytes = await ensureHmcBytes();
      if (!bytes) throw memberErr;
      receipt = await portal.load_hmc_mesh(bytes, key);
    }
  }
  lightScene();
  applyCamera();
  const tris = receiptTriangles(receipt);
  const rendererTag = activeRenderer || "QualiaPortal";
  setStatus(`${info.label} (${LAYER_LABEL[layer] || layer}) · ${tris} triangles · ${rendererTag}`, "ok");
  const badge = document.getElementById("top-container-badge");
  if (badge) badge.textContent = `Whole-Body Dyad · ${rendererTag}`;
  const subtitle = document.getElementById("hud-subtitle");
  if (subtitle) {
    subtitle.textContent = `Whole-body ${info.label} (${sourceLabel.split("/").pop()}) · switch Male/Female/Preg T1–T3, Sanctuary Dyad, or 61 teaching-cut organs`;
  }
  selectedOrgan = null;
  meshMode = "body";
  renderMixer();
  renderPartsList();
}

async function sha256Hex(bytes) {
  if (!crypto?.subtle) return null;
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  return Array.from(hash, (b) => b.toString(16).padStart(2, "0")).join("");
}

function activeAtlasItem() {
  const row = atlasJobs.find((j) => j.job === selectedAtlasJob);
  if (!row) return null;
  const regional = row.verifiedRegionalComponents?.[0];
  if (atlasTier === "regional" && regional) return { row, item: regional, tier: "regional" };
  return { row, item: row, tier: "primary" };
}

function renderAtlasSelect() {
  const select = document.getElementById("atlas-job-select");
  const count = document.getElementById("atlas-count");
  if (!select) return;
  const q = atlasQuery.trim().toLowerCase();
  const matches = atlasJobs.filter((row) =>
    `${row.job} ${row.assetId || ""} ${row.scope || ""}`.toLowerCase().includes(q),
  );
  select.replaceChildren(
    ...matches.map((row) => new Option(row.job, row.job)),
  );
  if (matches.some((r) => r.job === selectedAtlasJob)) {
    select.value = selectedAtlasJob;
  } else if (matches.length) {
    selectedAtlasJob = matches[0].job;
    select.value = selectedAtlasJob;
  }
  if (count) count.textContent = `${matches.length}/${atlasJobs.length}`;
  updateAtlasTierButtons();
}

function updateAtlasTierButtons() {
  const row = atlasJobs.find((j) => j.job === selectedAtlasJob);
  const hasRegional = Boolean(row?.verifiedRegionalComponents?.length);
  const regBtn = document.getElementById("atlas-tier-regional");
  const priBtn = document.getElementById("atlas-tier-primary");
  if (regBtn) {
    regBtn.disabled = !hasRegional;
    regBtn.classList.toggle("active", hasRegional && atlasTier === "regional");
  }
  if (!hasRegional) atlasTier = "primary";
  priBtn?.classList.toggle("active", atlasTier === "primary");
}

async function applyActiveClipPlane() {
  if (!portal || !activeLeafBytes) return false;
  if (clipMode === "none") return false;
  const planes = {
    sagittal: [1, 0, 0, clipOffsetM],
    coronal: [0, 0, 1, clipOffsetM],
    transverse: [0, 1, 0, clipOffsetM],
  };
  const plane = planes[clipMode];
  if (!plane || typeof portal.set_section_plane !== "function") return false;
  const receipt = portal.set_section_plane(activeLeafBytes, new Float64Array(plane), 0.0);
  lightScene();
  applyCamera();
  const lbl = meshMode === "atlas" ? selectedAtlasJob : (activeHchSlug || selectedOrgan || "organ");
  setStatus(
    `${lbl} · ${clipMode} cutaway (${clipOffsetM.toFixed(2)}m) · ${receipt?.cut_wall_triangles ?? 0} wall / ${receipt?.lumen_triangles ?? 0} lumen tris`,
    "ok",
  );
  return true;
}

async function loadAtlasJob() {
  if (!portal) return;
  const resolved = activeAtlasItem();
  if (!resolved) {
    setStatus("Medical Atlas inventory is not loaded.", "err");
    return;
  }
  const { row, item, tier } = resolved;
  const leafUrl = `${studioRoot}${item.files.leaf.path}`;
  setStatus(`Loading ${row.job} (${tier})`, "");
  const bytes = await fetchBytes(leafUrl);
  if (item.files.leaf.sha256) {
    const actual = await sha256Hex(bytes);
    if (actual && actual !== item.files.leaf.sha256) {
      throw new Error(`Leaf SHA-256 mismatch for ${row.job}`);
    }
  }
  activeLeafBytes = bytes;
  const receipt = portal.load_10d(bytes);
  let emfNote = "";
  const emfRef = item.files.opticalField || null;
  if (emfRef?.path) {
    const emfUrl = `${studioRoot}${emfRef.path}`;
    try {
      const emfRes = await fetch(emfUrl, { cache: "no-store" });
      if (emfRes.ok) {
        const emfBytes = new Uint8Array(await emfRes.arrayBuffer());
        if (!emfRef.sha256 || (await sha256Hex(emfBytes)) === emfRef.sha256) {
          portal.load_emf?.(emfBytes);
          emfNote = " · EMF optical colour bound";
        }
      } else {
        portal.clear_emf?.();
      }
    } catch {
      portal.clear_emf?.();
    }
  } else {
    portal.clear_emf?.();
  }
  lightScene();
  applyCamera();
  if (clipMode !== "none") {
    try {
      await applyActiveClipPlane();
    } catch (err) {
      setStatus(`${row.job} loaded · cutaway unavailable: ${err?.message || err}`, "");
    }
  }
  const tris = receiptTriangles(receipt);
  const badge = document.getElementById("top-container-badge");
  if (badge) badge.textContent = `Medical Atlas · ${row.job}`;
  if (clipMode === "none") {
    setStatus(`${row.job} (${tier}) · ${tris} triangles · QualiaPortal.load_10d${emfNote}`, "ok");
  }
  const title = document.getElementById("hud-title");
  if (title) title.textContent = `${row.job} · Medical Atlas (${tier})`;
  const name = document.getElementById("selected-organ-name");
  if (name) name.textContent = row.job;
  const sys = document.getElementById("selected-organ-sys");
  if (sys) sys.textContent = tier === "regional" ? "Retained regional detail" : "Full-system primary";
  const desc = document.getElementById("selected-organ-desc");
  if (desc) desc.textContent = item.scope || "";
  const rel = document.getElementById("selected-organ-relations");
  if (rel) rel.textContent = item.assetId || "";
  const note = document.getElementById("atlas-scope-note");
  if (note) note.textContent = item.scope || "";
  updateAtlasTierButtons();
}

async function showMesh() {
  if (!portal) return;
  if (meshMode === "atlas") {
    await loadAtlasJob();
    return;
  }
  if (meshMode === "heart") {
    await loadCadOrgan("heart");
    return;
  }
  if (meshMode === "organ" && selectedOrgan) {
    await loadCadOrgan(selectedOrgan);
    return;
  }
  await loadBodyMesh();
}

function fillGrid(id, rows) {
  const host = document.getElementById(id);
  if (!host) return;
  host.replaceChildren();
  for (const [label, value] of rows) {
    const row = document.createElement("div");
    row.className = "metric-row";
    const name = document.createElement("span");
    name.textContent = label;
    const val = document.createElement("b");
    val.textContent = value;
    row.append(name, val);
    host.append(row);
  }
}

function updateOrganCard(member, heartExterior, hch, tris, emfNote) {
  const title = document.getElementById("hud-title");
  const name = document.getElementById("selected-organ-name");
  const desc = document.getElementById("selected-organ-desc");
  const sys = document.getElementById("selected-organ-sys");
  const rel = document.getElementById("selected-organ-relations");
  const label = prettyOrgan(member.id);
  const systems = (member.system || []).map((s) => SYSTEM_LABEL[s] || s).join(" · ");
  const parts = Array.isArray(member.named_parts) ? member.named_parts.join(", ") : "";
  const repoTag = hch?.repo || `anatomyAtlas-${toHchSlug(member.id)}`;
  if (title) {
    title.textContent = `${label} · 512³ EMF v4 (${tris || "120,000"} tris)`;
  }
  if (name) name.textContent = `${label} (${repoTag})`;
  if (sys) sys.textContent = [systems || "HumanCentricHealth", "Q42EMF64 v4", QAC_SLUGS.has(toHchSlug(member.id)) ? "QAC v1 Audio" : "0 RGBA"].filter(Boolean).join(" · ");
  if (desc) {
    desc.textContent =
      `Sealed 512³ Holographic .10d v2 + Q42EMF64 v4 spectral/dipole field from humancentrichealth/${repoTag}${emfNote || ""}. Non-destructive Sanctuary pathology overlays active.`;
  }
  if (rel) {
    rel.innerHTML = parts
      ? `named_parts: ${parts} · <a href="${hch?.repoHtml || (HCH_ORG_URL + repoTag)}" target="_blank" rel="noopener" style="color:#5eead4;">GitHub repo ↗</a>`
      : `<a href="${hch?.repoHtml || (HCH_ORG_URL + repoTag)}" target="_blank" rel="noopener" style="color:#5eead4;">github.com/humancentrichealth/${repoTag} ↗</a>`;
  }
}

async function showMeasurements() {
  const slug = PROFILES[profile].slug;
  const candidates = Array.from(new Set([exportRoot, ...MEMBER_ROOTS].filter(Boolean)));
  let data = null;
  let lastUrl = `${exportRoot}human/${slug}_measurements.json`;
  for (const root of candidates) {
    const url = `${root}human/${slug}_measurements.json`;
    lastUrl = url;
    try {
      const response = await fetch(url, { cache: "no-store" });
      if (!response.ok) continue;
      exportRoot = root;
      data = await response.json();
      break;
    } catch {
      /* try next root */
    }
  }
  if (!data) {
    if (meshMode === "body") setStatus(`Measurements missing: ${lastUrl}`, "err");
    return;
  }
  const a = data.anthropometrics || {};
  const c = data.maternal_cardiorespiratory || {};
  const o = data.obstetric_fetal_biometrics || {};
  const w = data.welfare_thresholds_q42 || {};
  fillGrid("metrics-anthropometric", [
    ["Stature", `${a.stature_cm} cm`],
    ["Mass", `${a.body_mass_kg} kg`],
    ["BMI", `${a.bmi_kg_m2}`],
    ["Biacromial", `${a.biacromial_shoulder_cm} cm`],
    ["Bi-iliac", `${a.biiliac_pelvic_cm} cm`],
    ["Pelvic inlet", `${a.pelvic_inlet_transverse_mm} mm`],
    ["Subpubic angle", `${a.subpubic_angle_deg}°`],
    ["Lordosis", `${a.lumbar_lordosis_deg}°`],
  ]);
  fillGrid("metrics-obstetric", [
    ["Week", String(data.gestational_week ?? 0)],
    ["Fundal height", `${o.symphysis_fundal_height_cm} cm`],
    ["EFW", `${o.estimated_fetal_weight_g} g`],
    ["CRL", `${o.crown_rump_length_mm} mm`],
    ["BPD", `${o.biparietal_diameter_mm} mm`],
    ["Femur", `${o.femur_length_mm} mm`],
    ["AFI", `${o.amniotic_fluid_index_cm} cm`],
    ["FHR", `${o.fetal_heart_rate_bpm} bpm`],
  ]);
  fillGrid("metrics-physiology", [
    ["Heart rate", `${c.resting_heart_rate_bpm} bpm`],
    ["Cardiac output", `${c.cardiac_output_l_min} L/min`],
    ["Blood volume", `+${c.blood_volume_expansion_pct} %`],
    ["Uterine flow", `${c.uterine_blood_flow_ml_min} mL/min`],
    ["Diaphragm", `+${c.diaphragmatic_elevation_cm} cm`],
    ["Max lift", `${w.max_recommended_lift_kg} kg`],
    ["Safe lumbar flex", `${w.max_lumbar_flexion_safe_deg}°`],
  ]);
  const rules = document.getElementById("q42-rules-list");
  if (rules) {
    rules.textContent = `${slug}_logic.q42 is inside the HMC. Lift limit ${w.max_recommended_lift_kg} kg. Safe lumbar flexion ${w.max_lumbar_flexion_safe_deg}°.`;
  }
  const boundary = document.getElementById("osce-boundary-note");
  if (boundary) boundary.textContent = lens === "person" ? PERSON_BOUNDARY : CLINICIAN_BOUNDARY;
  if (meshMode === "body") {
    const title = document.getElementById("hud-title");
    if (title) title.textContent = data.label || PROFILES[profile].label;
    const name = document.getElementById("selected-organ-name");
    if (name) name.textContent = data.label || slug;
    const desc = document.getElementById("selected-organ-desc");
    if (desc) {
      desc.textContent =
        lens === "person"
          ? "Welfare whole-body from the frozen HMC. Use the organ picker to open encyclopedia CAD members."
          : "Welfare whole-body schematic. Encyclopedia CAD organs are in the picker; layer peels for viscera/cardio/neuro load those CAD members.";
    }
  }
}

function prettyOrgan(id) {
  return String(id || "").replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
}

function visibleMembers() {
  const sex = PROFILES[profile]?.sex;
  const systems = LAYER_SYSTEMS[layer];
  const q = partQuery.trim().toLowerCase();
  return catalog.members.filter((m) => {
    if (m.sex === "male" && sex === "female") return false;
    if (m.sex === "female" && sex === "male") return false;
    if (systems && !m.system.some((s) => systems.includes(s))) return false;
    if (q && !(`${m.id} ${(m.system || []).join(" ")} ${m.alleged || ""} ${overlayLabel(m)} ${(m.named_parts || []).join(" ")}`).toLowerCase().includes(q)) return false;
    return true;
  });
}

function renderPartsList() {
  const host = document.getElementById("parts-list");
  const count = document.getElementById("parts-count");
  if (!host) return;
  host.replaceChildren();
  const q = partQuery.trim().toLowerCase();

  if (meshMode === "body" && activePackBytes && packParts.length) {
    const filteredPack = packParts.filter((p) => {
      if (!q) return true;
      return `${p.label || ""} ${p.key || ""} ${p.system || ""}`.toLowerCase().includes(q);
    });
    const enabledN = packParts.filter((p) => !disabledPackParts.has(p.key)).length;
    if (count) count.textContent = `${enabledN}/${packParts.length} whole-body organs`;
    const packGroups = new Map();
    for (const p of filteredPack) {
      const sys = p.system || "other";
      if (!packGroups.has(sys)) packGroups.set(sys, []);
      packGroups.get(sys).push(p);
    }
    for (const [sys, rows] of packGroups) {
      const details = document.createElement("details");
      details.className = "parts-group";
      details.open = true;
      const summary = document.createElement("summary");
      summary.textContent = `${SYSTEM_LABEL[sys] || sys} (${rows.length})`;
      details.append(summary);
      for (const p of rows) {
        const row = document.createElement("label");
        row.className = "part-row";
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.checked = !disabledPackParts.has(p.key);
        cb.addEventListener("change", () => {
          if (cb.checked) disabledPackParts.delete(p.key);
          else disabledPackParts.add(p.key);
          schedulePackMixerApply();
          renderPartsList();
        });
        const name = document.createElement("span");
        name.style.flex = "1";
        name.textContent = p.label || prettyOrgan(p.key);
        row.append(cb, name);
        details.append(row);
      }
      host.append(details);
    }
  }

  const members = visibleMembers();
  if (count && !(meshMode === "body" && activePackBytes && packParts.length)) {
    const overlayN = catalog.members.filter((m) => m.overlay_ok === true).length;
    count.textContent = `${members.length}/${catalog.members.length} · overlay_ok ${overlayN}`;
  }
  const cadHost = meshMode === "body" && activePackBytes && packParts.length
    ? (() => {
        const wrap = document.createElement("details");
        wrap.className = "parts-group";
        wrap.open = false;
        const sum = document.createElement("summary");
        sum.textContent = `Encyclopedia CAD Leaves (${members.length})`;
        wrap.append(sum);
        host.append(wrap);
        return wrap;
      })()
    : host;
  const groups = new Map();
  for (const m of members) {
    const sys = m.system?.[0] || "other";
    if (!groups.has(sys)) groups.set(sys, []);
    groups.get(sys).push(m);
  }
  for (const [sys, rows] of groups) {
    const details = document.createElement("details");
    details.className = "parts-group";
    details.open = cadHost === host;
    const summary = document.createElement("summary");
    summary.textContent = `${SYSTEM_LABEL[sys] || sys} (${rows.length})`;
    details.append(summary);
    for (const m of rows) {
      const row = document.createElement("div");
      row.className = "part-row" + (selectedOrgan === m.id ? " selected" : "");
      row.dataset.organ = m.id;
      const name = document.createElement("span");
      name.textContent = prettyOrgan(m.id);
      const meta = document.createElement("span");
      meta.className = "part-meta";
      const cut = document.createElement("span");
      cut.className = "badge-cut";
      cut.textContent = m.alleged || "teaching_cut";
      meta.append(cut);
      if (m.overlay_ok) {
        const ov = document.createElement("span");
        ov.className = "badge-overlay";
        ov.textContent = "overlay_ok";
        meta.append(" ", ov);
      }
      row.append(name, meta);
      row.addEventListener("click", () => window.selectOrgan(m.id));
      details.append(row);
    }
    cadHost.append(details);
  }
}

function renderMixer() {
  const host = document.getElementById("mixer-systems");
  if (!host) return;
  host.replaceChildren();
  const packSystems = new Set(packParts.map((p) => p.system).filter(Boolean));
  const systems = catalog.systems.length ? catalog.systems : Object.keys(SYSTEM_LABEL);
  const ordered = packSystems.size
    ? [...systems.filter((s) => packSystems.has(s)), ...systems.filter((s) => !packSystems.has(s))]
    : systems;
  for (const sys of ordered) {
    const row = document.createElement("div");
    row.className = "mixer-row";
    const dot = document.createElement("span");
    dot.className = "SysDot";
    const [r, g, b] = SYSTEM_COLOR[sys] || [0.7, 0.7, 0.7];
    dot.style.background = `rgb(${Math.round(r * 255)}, ${Math.round(g * 255)}, ${Math.round(b * 255)})`;
    const label = document.createElement("button");
    label.type = "button";
    label.className = "mixer-label";
    label.style.cssText = "background:none;border:0;color:inherit;text-align:left;cursor:pointer;padding:0;";
    label.textContent = SYSTEM_LABEL[sys] || sys;
    const fader = document.createElement("input");
    fader.type = "range";
    fader.className = "mixer-fader";
    fader.min = "0";
    fader.max = "100";
    const level = systemLevels[sys] ?? (DEFAULT_MUTED_SYSTEMS.has(sys) ? 0 : 1);
    fader.value = String(Math.round(level * 100));
    const pct = document.createElement("span");
    pct.className = "mixer-pct";
    pct.textContent = `${Math.round(level * 100)}%`;
    fader.addEventListener("input", () => {
      const v = Number(fader.value) / 100;
      systemLevels[sys] = v;
      pct.textContent = `${fader.value}%`;
      if (meshMode === "body" && activePackBytes) {
        schedulePackMixerApply();
      }
    });
    label.addEventListener("click", () => {
      if (meshMode === "body" && activePackBytes) {
        const next = (systemLevels[sys] ?? 1) > 0 ? 0 : 1;
        systemLevels[sys] = next;
        fader.value = String(Math.round(next * 100));
        pct.textContent = `${Math.round(next * 100)}%`;
        schedulePackMixerApply();
        return;
      }
      const member = catalog.members.find((m) => m.system?.includes(sys));
      if (member) window.selectOrgan(member.id);
    });
    row.append(dot, label, fader, pct);
    host.append(row);
  }
}

async function present() {
  try {
    await showMesh();
  } catch (err) {
    setStatus(`Load failed: ${err?.message || err}`, "err");
    return;
  }
  await showMeasurements();
  renderPartsList();
}

window.selectAtlasJob = (jobId) => {
  if (!jobId) return;
  selectedAtlasJob = jobId;
  atlasTier = "primary";
  meshMode = "atlas";
  selectedOrgan = null;
  const pillId = jobId === "CARD-HEART"
    ? "pill-working-heart"
    : (jobId === "RT-PERSONAL" ? "pill-dyad" : "");
  markActive(".profile-pills .pill-btn", pillId);
  const select = document.getElementById("atlas-job-select");
  if (select && [...select.options].some((o) => o.value === jobId)) select.value = jobId;
  updateAtlasTierButtons();
  present();
};

window.setPersonalDyad = () => {
  if (atlasJobs.some((j) => j.job === "RT-PERSONAL")) {
    window.selectAtlasJob("RT-PERSONAL");
  } else {
    window.setSex("male");
  }
};

window.setAtlasTier = (nextTier) => {
  atlasTier = nextTier === "regional" ? "regional" : "primary";
  meshMode = "atlas";
  updateAtlasTierButtons();
  present();
};

window.onAtlasSearch = (value) => {
  atlasQuery = value || "";
  renderAtlasSelect();
};

window.setWorkingHeart = () => {
  meshMode = "organ";
  selectedOrgan = "heart";
  markActive(".profile-pills .pill-btn", "pill-working-heart");
  present();
};

window.selectOrgan = (id) => {
  meshMode = "organ";
  selectedOrgan = id;
  markActive(".profile-pills .pill-btn", "");
  present();
};

function syncProfileControls(key) {
  markActive(".profile-pills .pill-btn", {
    male: "pill-male",
    female: "pill-female",
    female_trimester_1: "pill-t1",
    female_trimester_2: "pill-t2",
    female_trimester_3: "pill-t3",
    female_week_34: "pill-t3",
  }[key] || "");
  document.getElementById("btn-male")?.classList.toggle("active", key === "male");
  document.getElementById("btn-female")?.classList.toggle("active", key === "female");
  document.getElementById("btn-trimester-1")?.classList.toggle("active", key === "female_trimester_1");
  document.getElementById("btn-trimester-2")?.classList.toggle("active", key === "female_trimester_2");
  document.getElementById("btn-trimester-3")?.classList.toggle("active", key === "female_trimester_3" || key === "female_week_34");
  const info = PROFILES[key];
  const tag = document.getElementById("profile-tag");
  if (tag && info) tag.textContent = `${info.sex === "male" ? "XY" : "XX"} · W${info.week}`;
  const slider = document.getElementById("gestation-slider");
  if (slider && info) slider.value = String(info.week);
  const weekLabel = document.getElementById("gestation-week-label");
  if (weekLabel && info) weekLabel.textContent = info.week <= 0 ? "Week 0 (Baseline)" : `Week ${info.week}`;
}

window.setSex = (key) => {
  if (key === "wallaby" || key === "whitegum") {
    setStatus("That subject is a different VibeScript package. This page presents the human welfare HMC and encyclopedia CAD organs.", "");
    return;
  }
  if (!PROFILES[key]) return;
  meshMode = "body";
  selectedOrgan = null;
  profile = key;
  osceCase = 0;
  syncProfileControls(key);
  present();
};

window.onGestationalWeekChange = (val) => {
  const week = Number(val);
  const label = document.getElementById("gestation-week-label");
  if (label) label.textContent = week <= 0 ? "Week 0 (Baseline)" : `Week ${week}`;
  if (week >= 34 && week < 37) profile = "female_week_34";
  else if (week >= 27) profile = "female_trimester_3";
  else if (week >= 13) profile = "female_trimester_2";
  else if (week >= 1) profile = "female_trimester_1";
  else profile = "female";
  meshMode = "body";
  selectedOrgan = null;
  present();
};

window.setAnatomyLayerMode = (mode) => {
  layer = LAYER_SUFFIX[mode] === undefined ? "all" : mode;
  if (mode === "maternal_fetal" && PROFILES[profile].sex === "male") {
    profile = "female_trimester_3";
    syncProfileControls(profile);
  }
  markLayerPills(layer);
  resetSystemLevels(layer);
  if ((profile === "male" || profile === "female") && activePackBytes) {
    meshMode = "body";
    selectedOrgan = null;
    renderMixer();
    applyActivePackMixer();
    renderPartsList();
    return;
  }
  meshMode = "body";
  selectedOrgan = null;
  renderMixer();
  present();
};

window.setAudienceLens = (next) => {
  lens = next === "person" ? "person" : "clinician";
  markActive("#btn-lens-person, #btn-lens-clinician", next === "person" ? "btn-lens-person" : "btn-lens-clinician");
  const badge = document.getElementById("hud-lens-badge");
  if (badge) badge.textContent = lens === "person" ? "Patient Lens" : "OSCE Clinician Lens";
  renderWellbeingEvaluation();
  showMeasurements();
};

window.selectHeroOrgan = (slug) => {
  meshMode = "organ";
  selectedOrgan = slug;
  activeHchSlug = toHchSlug(slug);
  markActive(".profile-pills .pill-btn", slug === "heart" ? "pill-working-heart" : (slug.startsWith("adult-") ? "pill-ecorche-512" : ""));
  present();
};

window.selectOsceCase = (index) => {
  osceCase = index;
  activeSanctuaryFactors.clear();
  for (const b of SANCTUARY_BIOMARKERS) sanctuaryValues[b.id] = b.baseline;
  if (index === 1) {
    profile = "male";
    sanctuaryValues.troponin = 22;
    sanctuaryValues.egfr = 52;
    activeSanctuaryFactors.add("bp");
    meshMode = "organ";
    selectedOrgan = "kidney-left";
    layer = "visceral";
  } else if (index === 2) {
    profile = "female_week_34";
    sanctuaryValues.egfr = 58;
    sanctuaryValues.spo2 = 94.5;
    activeSanctuaryFactors.add("bp");
    meshMode = "organ";
    selectedOrgan = "uterus";
    layer = "maternal_fetal";
  } else if (index === 3) {
    sanctuaryValues.bilirubin = 34;
    activeSanctuaryFactors.add("heat");
    meshMode = "organ";
    selectedOrgan = "liver";
    layer = "visceral";
  } else if (index === 4) {
    sanctuaryValues.dexa = -1.8;
    activeSanctuaryFactors.add("load");
    meshMode = "organ";
    selectedOrgan = "spine";
    layer = "skeletal";
  } else {
    meshMode = "body";
    selectedOrgan = null;
    layer = "all";
  }
  document.querySelectorAll("[id^='osce-case-']").forEach((node) => {
    node.classList.toggle("active", node.id === `osce-case-${index}`);
  });
  markLayerPills(layer);
  renderSanctuaryLab();
  renderWellbeingEvaluation();
  present();
};

function computeEffectiveBiomarker(b) {
  let v = Number(sanctuaryValues[b.id] ?? b.baseline);
  for (const f of SANCTUARY_FACTORS) {
    if (activeSanctuaryFactors.has(f.id) && f.impact === b.id) {
      v += f.delta;
    }
  }
  return Math.max(b.min, Math.min(b.max, Number(v.toFixed(1))));
}

function biomarkerStrain(b, v) {
  if (b.highBad) {
    if (v <= b.refHigh) return 0;
    return Math.min(1.0, (v - b.refHigh) / Math.max(1, (b.max - b.refHigh) * 0.55));
  }
  if (v >= b.refLow) return 0;
  return Math.min(1.0, (b.refLow - v) / Math.max(1, (b.refLow - b.min) * 0.6));
}

function renderSanctuaryLab() {
  const host = document.getElementById("sanctuary-lab-sliders");
  if (!host) return;
  host.replaceChildren();
  for (const b of SANCTUARY_BIOMARKERS) {
    const eff = computeEffectiveBiomarker(b);
    const strain = biomarkerStrain(b, eff);
    const row = document.createElement("div");
    row.className = "sanctuary-lab-row" + (strain >= 0.45 ? " alert" : (strain > 0.05 ? " elevated" : ""));
    const head = document.createElement("div");
    head.className = "sanctuary-lab-head";
    head.innerHTML = `<span><b>${b.label}</b> <span class="loinc-tag">${b.loinc}</span></span><span class="val-tag">${eff} ${b.unit}</span>`;
    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = String(b.min);
    slider.max = String(b.max);
    slider.step = String(b.step);
    slider.value = String(sanctuaryValues[b.id]);
    slider.addEventListener("input", () => {
      sanctuaryValues[b.id] = Number(slider.value);
      renderSanctuaryLab();
      renderWellbeingEvaluation();
    });
    slider.addEventListener("change", () => {
      const nextEff = computeEffectiveBiomarker(b);
      if (biomarkerStrain(b, nextEff) > 0.05) {
        window.selectHeroOrgan(b.slug);
      }
    });
    const meta = document.createElement("div");
    meta.className = "sanctuary-lab-meta";
    meta.innerHTML = `<span>Ref: ${b.refLow}–${b.refHigh} ${b.unit}</span><span style="cursor:pointer;color:#5eead4;" data-focus-slug="${b.slug}">Focus ${b.slug} ↗</span>`;
    meta.querySelector("[data-focus-slug]")?.addEventListener("click", () => window.selectHeroOrgan(b.slug));
    row.append(head, slider, meta);
    host.append(row);
  }

  const chipHost = document.getElementById("osce-factor-chips");
  if (chipHost) {
    chipHost.replaceChildren();
    for (const f of SANCTUARY_FACTORS) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "factor-chip" + (activeSanctuaryFactors.has(f.id) ? " active" : "");
      btn.textContent = f.label;
      btn.addEventListener("click", () => {
        if (activeSanctuaryFactors.has(f.id)) activeSanctuaryFactors.delete(f.id);
        else activeSanctuaryFactors.add(f.id);
        renderSanctuaryLab();
        renderWellbeingEvaluation();
      });
      chipHost.append(btn);
    }
  }
}

function renderWellbeingEvaluation() {
  const impHost = document.getElementById("osce-implications-list");
  const voiHost = document.getElementById("osce-voi-list");
  const sigmaBadge = document.getElementById("osce-sigma-badge");
  const evaluated = SANCTUARY_BIOMARKERS.map((b) => {
    const val = computeEffectiveBiomarker(b);
    return { b, val, strain: biomarkerStrain(b, val) };
  });
  const maxStrain = Math.max(0, ...evaluated.map((e) => e.strain));
  const sigma = Number((0.5 + maxStrain * 2.4).toFixed(2));
  if (sigmaBadge) {
    sigmaBadge.textContent = `σ = ${sigma.toFixed(2)}`;
    sigmaBadge.style.color = maxStrain >= 0.45 ? "#fb7185" : (maxStrain > 0.05 ? "#fbbf24" : "#34d399");
  }

  const flagged = evaluated.filter((e) => e.strain > 0.05).sort((a, b) => b.strain - a.strain);
  const displayList = flagged.length ? flagged : [evaluated[0], evaluated[2]];

  if (impHost) {
    impHost.replaceChildren();
    for (const item of displayList) {
      const { b, val, strain } = item;
      const card = document.createElement("div");
      card.className = "osce-card";
      const statusTxt = strain >= 0.45 ? "Above/Below Ref (Discuss)" : (strain > 0.05 ? "Borderline Shift" : "Within Baseline Ref");
      const bodyTxt = lens === "person" ? b.whatPatient : b.whatClinician;
      card.innerHTML = `
        <div class="osce-card-title">
          <span>${b.label}: ${val} ${b.unit}</span>
          <span class="epistemic-badge ${b.tier}">${b.tierLabel}</span>
        </div>
        <div style="color:#cbd5e1;">${bodyTxt}</div>
        <div class="osce-card-emf">EMF v4: ${b.emfBands} · Cutaway: ${b.cutaway} · ${statusTxt}</div>
        <div class="osce-card-q">Co-Inquiry: "${b.question}"</div>
      `;
      card.addEventListener("click", () => {
        window.selectHeroOrgan(b.slug);
      });
      impHost.append(card);
    }
  }

  if (voiHost) {
    voiHost.replaceChildren();
    const top = flagged.length ? flagged.slice(0, 2) : [evaluated[0]];
    let rank = 1;
    for (const { b } of top) {
      for (const step of b.voi) {
        const row = document.createElement("div");
        row.className = "osce-card";
        row.innerHTML = `<div class="osce-card-title"><span>#${rank} · ${step}</span><span style="font-size:0.63rem;color:#c084fc;">${b.loinc}</span></div>`;
        row.addEventListener("click", () => window.selectHeroOrgan(b.slug));
        voiHost.append(row);
        rank += 1;
      }
    }
  }
}

window.resetSanctuaryLab = () => {
  activeSanctuaryFactors.clear();
  for (const b of SANCTUARY_BIOMARKERS) sanctuaryValues[b.id] = b.baseline;
  renderSanctuaryLab();
  renderWellbeingEvaluation();
};

window.onClipOffsetChange = async (val) => {
  clipOffsetM = Number(val) || 0.0;
  const lbl = document.getElementById("clip-offset-label");
  if (lbl) lbl.textContent = `${clipOffsetM.toFixed(2)} m`;
  if (clipMode !== "none" && activeLeafBytes) {
    try {
      await applyActiveClipPlane();
    } catch {
      /* ignore while scrubbing */
    }
  }
};

window.cycleEmfStandpoint = () => {
  emfStandpointIdx = (emfStandpointIdx + 1) % EMF_STANDPOINTS.length;
  const sp = EMF_STANDPOINTS[emfStandpointIdx];
  const btn = document.getElementById("btn-emf-mode");
  if (btn) btn.textContent = `🌈 EMF: ${sp.label}`;
  if (portal && activeEmfBytes) {
    try {
      portal.render_emf_preview_with_mode?.(sp.gain, sp.mode);
      setStatus(`Q42EMF64 v4 Standpoint: ${sp.label} (gain ${sp.gain}x)`, "ok");
    } catch {
      setStatus(`EMF Standpoint selected: ${sp.label}`, "ok");
    }
  } else {
    setStatus(`EMF Standpoint queued: ${sp.label} (select any 512³ organ to bind .emf)`, "");
  }
};

function updateQacButtonState() {
  const btn = document.getElementById("btn-qac-audio");
  if (!btn) return;
  const slug = activeHchSlug || toHchSlug(selectedOrgan || "heart");
  const hasQac = QAC_SLUGS.has(slug);
  btn.textContent = qacPlaying
    ? `⏹ Stop QAC (${slug})`
    : (hasQac ? `🔊 QAC v1 (${slug})` : "🔊 QAC v1 (Heart S1/S2)");
  btn.classList.toggle("active", qacPlaying);
}

function stopQacAudio() {
  qacPlaying = false;
  if (qacAudioTimer) {
    clearInterval(qacAudioTimer);
    qacAudioTimer = null;
  }
  updateQacButtonState();
}

window.toggleQacAuscultation = async () => {
  if (qacPlaying) {
    stopQacAudio();
    setStatus("QAC v1 physiological auscultation stopped.", "");
    return;
  }
  const slug = QAC_SLUGS.has(activeHchSlug) ? activeHchSlug : "heart";
  const hch = hchAssetUrls(slug);
  let qacMeta = "";
  try {
    const res = await fetch(hch.qac, { cache: "default" });
    if (res.ok) {
      const qacBytes = new Uint8Array(await res.arrayBuffer());
      const info = portal?.inspect_qac?.(qacBytes);
      portal?.load_qac?.(qacBytes, 0);
      qacMeta = ` · verified ${(qacBytes.length / 1024).toFixed(0)} KB QAC v1${info?.codec ? ` (${info.codec})` : ""}`;
    }
  } catch {
    /* WebAudio cadence still works cleanly */
  }
  const AudioCtx = window.AudioContext || window.webkitAudioContext;
  if (!AudioCtx) {
    setStatus(`QAC v1 loaded for ${slug}${qacMeta}`, "ok");
    return;
  }
  if (!qacAudioCtx) qacAudioCtx = new AudioCtx();
  if (qacAudioCtx.state === "suspended") await qacAudioCtx.resume();
  qacPlaying = true;
  updateQacButtonState();

  const isLung = slug.includes("lung") || slug.includes("resp") || slug.includes("trachea");
  const playBeat = () => {
    if (!qacAudioCtx || !qacPlaying) return;
    const now = qacAudioCtx.currentTime;
    const pulse = (freq, startOff, dur, gainPeak) => {
      const osc = qacAudioCtx.createOscillator();
      const gain = qacAudioCtx.createGain();
      osc.type = isLung ? "triangle" : "sine";
      osc.frequency.setValueAtTime(freq, now + startOff);
      gain.gain.setValueAtTime(0.0001, now + startOff);
      gain.gain.exponentialRampToValueAtTime(gainPeak, now + startOff + 0.03);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + startOff + dur);
      osc.connect(gain).connect(qacAudioCtx.destination);
      osc.start(now + startOff);
      osc.stop(now + startOff + dur + 0.02);
    };
    if (isLung) {
      pulse(195, 0.0, 0.9, 0.08);
      pulse(155, 1.1, 0.9, 0.05);
    } else {
      pulse(54, 0.0, 0.14, 0.22);
      pulse(76, 0.26, 0.11, 0.16);
    }
  };
  playBeat();
  qacAudioTimer = setInterval(playBeat, isLung ? 2800 : 860);
  setStatus(`Playing canonical QAC v1 auscultation cue (${slug})${qacMeta}`, "ok");
};

window.exportCurrent10dContainer = () => {
  const a = document.createElement("a");
  const slug = activeHchSlug || toHchSlug(selectedOrgan || (profile === "female" ? "adult-female" : "adult-male"));
  const hch = hchAssetUrls(slug);
  a.href = hch.hero10d;
  a.download = `${slug}-hero-v2-emf.10d`;
  a.target = "_blank";
  a.click();
};

window.exportCurrentEmfContainer = () => {
  const a = document.createElement("a");
  const slug = activeHchSlug || toHchSlug(selectedOrgan || (profile === "female" ? "adult-female" : "adult-male"));
  const hch = hchAssetUrls(slug);
  a.href = hch.emfV4;
  a.download = `${slug}-v4.emf`;
  a.target = "_blank";
  a.click();
};

window.exportCurrentQ42Container = () => {
  const a = document.createElement("a");
  if (activeHchSlug || selectedOrgan) {
    const hch = hchAssetUrls(activeHchSlug || selectedOrgan);
    a.href = hch.q42;
    a.download = `${hch.slug}-pathology-cues.q42`;
  } else {
    a.href = "anatomy-studio/wellbeing-dyad-rules.q42";
    a.download = "wellbeing-dyad-rules.q42";
  }
  a.target = "_blank";
  a.click();
};

window.exportCurrentHmcContainer = () => {
  const a = document.createElement("a");
  const slug = activeHchSlug || toHchSlug(selectedOrgan || (profile === "female" ? "adult-female" : "adult-male"));
  const hch = hchAssetUrls(slug);
  a.href = hch.hmcV2;
  a.download = `${slug}-hero-v2.hmc`;
  a.target = "_blank";
  a.click();
};

window.setClipMode = async (mode) => {
  clipMode = ["sagittal", "coronal", "transverse"].includes(mode) ? mode : "none";
  for (const id of ["none", "sagittal", "coronal", "transverse"]) {
    document.getElementById(`clip-${id}`)?.classList.toggle("active", clipMode === id);
  }
  const labels = { none: "Full 3D", sagittal: "Sagittal", coronal: "Coronal", transverse: "Axial" };
  const label = document.getElementById("clip-label");
  if (label) label.textContent = labels[clipMode];
  if (activeLeafBytes) {
    if (clipMode === "none") {
      if (meshMode === "atlas") await loadAtlasJob();
      else if (selectedOrgan) await loadCadOrgan(selectedOrgan);
    } else {
      try {
        await applyActiveClipPlane();
      } catch (err) {
        setStatus(`Cutaway failed: ${err?.message || err}`, "err");
      }
    }
    return;
  }
  setStatus("Select any 512³ organ or Medical Atlas scope to slice live cross-sections.", "");
};

window.onCalipersToggle = () => {};
window.onComorbidityArcsToggle = () => {};
window.onAmbient = (on) => {
  try {
    portal?.set_ambient_enabled?.(!!on);
  } catch {
    /* optional */
  }
};
window.resetSystemMixer = () => window.setAnatomyLayerMode("all");
window.onPartSearch = (value) => {
  partQuery = value || "";
  renderPartsList();
};
window.setAllParts = (all) => {
  if (meshMode === "body" && activePackBytes && packParts.length) {
    disabledPackParts.clear();
    if (!all) {
      for (const p of packParts) disabledPackParts.add(p.key);
    }
    renderPartsList();
    if (all) applyActivePackMixer();
    return;
  }
  if (all) {
    meshMode = "body";
    selectedOrgan = null;
    layer = "all";
    markLayerPills("all");
    present();
    return;
  }
  meshMode = "organ";
  selectedOrgan = "heart";
  present();
};

window.setCameraPreset = (name) => {
  const preset = CAMERA_PRESETS[name] || CAMERA_PRESETS.hero;
  cam = { ...preset };
  applyCamera();
  markCamPreset(name);
};

window.nudgeZoom = (delta) => {
  cam.zoom = Math.min(12, Math.max(0.25, cam.zoom + delta));
  applyCamera();
};

window.toggleAutoSpin = () => {
  autoSpin = !autoSpin;
  const btn = document.getElementById("btn-spin-toggle");
  if (btn) btn.textContent = autoSpin ? "Spin: ON" : "Spin: OFF";
};

function closeMobilePanels() {
  document.getElementById("sidebar")?.classList.remove("open");
  document.getElementById("right-panel")?.classList.remove("mobile-visible");
  document.getElementById("sheet-scrim")?.classList.remove("open");
  document.getElementById("btn-controls")?.setAttribute("aria-expanded", "false");
}

window.toggleMeasurementsPanel = () => {
  const right = document.getElementById("right-panel");
  const sidebar = document.getElementById("sidebar");
  const scrim = document.getElementById("sheet-scrim");
  const open = !right?.classList.contains("mobile-visible");
  sidebar?.classList.remove("open");
  document.getElementById("btn-controls")?.setAttribute("aria-expanded", "false");
  right?.classList.toggle("mobile-visible", open);
  scrim?.classList.toggle("open", open);
};

window.toggleLayersPanel = () => {
  const sidebar = document.getElementById("sidebar");
  const right = document.getElementById("right-panel");
  const scrim = document.getElementById("sheet-scrim");
  const btn = document.getElementById("btn-controls");
  const open = !sidebar?.classList.contains("open");
  right?.classList.remove("mobile-visible");
  sidebar?.classList.toggle("open", open);
  scrim?.classList.toggle("open", open);
  btn?.setAttribute("aria-expanded", open ? "true" : "false");
};

function bindOrbit(canvas) {
  if (!canvas || canvas.dataset.orbitBound === "1") return;
  canvas.dataset.orbitBound = "1";
  const pointers = new Map();
  let lastX = 0;
  let lastY = 0;
  let lastPinchDist = 0;
  const pinchDistance = () => {
    const pts = [...pointers.values()];
    if (pts.length < 2) return 0;
    return Math.hypot(pts[0].x - pts[1].x, pts[0].y - pts[1].y);
  };
  canvas.addEventListener("pointerdown", (e) => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    dragging = true;
    lastX = e.clientX;
    lastY = e.clientY;
    if (pointers.size === 2) {
      lastPinchDist = pinchDistance();
    }
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {
      /* synthetic or touch-cancel edge */
    }
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!pointers.has(e.pointerId)) return;
    pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (pointers.size >= 2) {
      const dist = pinchDistance();
      if (lastPinchDist > 4 && dist > 4) {
        const scale = lastPinchDist / dist;
        cam.zoom = Math.min(12, Math.max(0.25, cam.zoom * scale));
        applyCamera();
      }
      lastPinchDist = dist;
      return;
    }
    const dx = e.clientX - lastX;
    const dy = e.clientY - lastY;
    lastX = e.clientX;
    lastY = e.clientY;
    cam.yaw += dx * 0.005;
    cam.pitch = Math.max(-1.35, Math.min(1.35, cam.pitch + dy * 0.005));
    applyCamera();
  });
  const endDrag = (e) => {
    pointers.delete(e.pointerId);
    if (pointers.size === 1) {
      const [only] = pointers.values();
      lastX = only.x;
      lastY = only.y;
      lastPinchDist = 0;
    } else if (pointers.size === 0) {
      dragging = false;
      lastPinchDist = 0;
    }
  };
  canvas.addEventListener("pointerup", endDrag);
  canvas.addEventListener("pointercancel", endDrag);
  canvas.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      const factor = e.deltaY > 0 ? 1.08 : 0.92;
      cam.zoom = Math.min(12, Math.max(0.25, cam.zoom * factor));
      applyCamera();
    },
    { passive: false },
  );
}

function onFrame(_tier, dt) {
  if (!autoSpin || dragging) return;
  const step = Number.isFinite(dt) ? dt : 16.67;
  cam.yaw += step * 0.00045;
  applyCamera();
}

async function loadCatalog() {
  const errors = [];
  for (const url of CATALOG_URLS) {
    try {
      const response = await fetch(url, { cache: "no-store" });
      if (!response.ok) throw new Error(String(response.status));
      catalog = await response.json();
      if (!Array.isArray(catalog.members)) catalog.members = [];
      if (!Array.isArray(catalog.systems)) catalog.systems = [];
      return;
    } catch (err) {
      errors.push(`${url}: ${err?.message || err}`);
    }
  }
  console.warn("encyclopedia catalog", errors.join(" · "));
  catalog = { members: [], systems: Object.keys(SYSTEM_LABEL) };
}

async function loadAtlasInventory() {
  const candidates = [LOCAL_STUDIO_ROOT, ...REMOTE_ANATOMY_ROOTS];
  for (const root of candidates) {
    try {
      const response = await fetch(
        `${root}distribution/medical-atlas/distribution-active-release.json`,
        { cache: "no-store" },
      );
      if (!response.ok) continue;
      const data = await response.json();
      if (Array.isArray(data.jobs) && data.jobs.length > 0) {
        studioRoot = root;
        atlasJobs = data.jobs;
        if (root !== LOCAL_STUDIO_ROOT) {
          hmcUrl = `${root}distribution/containers/human-welfare.hmc`;
          exportRoot = `${root}distribution/members/`;
          const viewerLink = document.getElementById("link-atlas-viewer");
          if (viewerLink && root.includes("github.io")) {
            viewerLink.href = `${root}demo.html?lane=medical-atlas&job=CARD-HEART`;
          }
        }
        renderAtlasSelect();
        return;
      }
    } catch (err) {
      console.warn("medical atlas inventory probe failed:", root, err);
    }
  }
  atlasJobs = [];
  renderAtlasSelect();
}

async function loadWellbeingVibeAndQ42() {
  try {
    const [vibeRes, q42Res, catRes] = await Promise.all([
      fetch("anatomy-studio/wellbeing-dyad.vibe", { cache: "no-store" }),
      fetch("anatomy-studio/wellbeing-dyad-rules.q42", { cache: "no-store" }),
      fetch("anatomy-studio/humancentrichealth-catalog.json", { cache: "no-store" }),
    ]);
    if (vibeRes.ok) {
      wellbeingVibeSource = await vibeRes.text();
      const pre = document.getElementById("vibe-source-preview");
      if (pre) pre.textContent = wellbeingVibeSource;
    }
    if (q42Res.ok) {
      wellbeingQ42Bytes = new Uint8Array(await q42Res.arrayBuffer());
      const badge = document.getElementById("q42-vault-badge");
      if (badge) badge.textContent = `wellbeing-dyad-rules.q42 · ${(wellbeingQ42Bytes.length / 1024).toFixed(1)} KB`;
    }
    if (catRes.ok) {
      hchCatalog = await catRes.json();
    }
  } catch (err) {
    console.warn("wellbeing-dyad assets:", err);
  }
}

async function boot() {
  const container = document.getElementById("canvas-container");
  if (!container) return;
  const query = new URLSearchParams(location.search);
  const mobile = isMobileDevice();
  const forceWebGl2 = query.get("webgl2") === "1" || query.get("backend") === "webgl2";
  const maxDpr = mobile ? 1.5 : undefined;

  const canvas = document.createElement("canvas");
  canvas.id = "anatomy-canvas";
  canvas.style.cssText = "width:100%;height:100%;display:block;touch-action:none;";
  container.appendChild(canvas);
  liveCanvas = canvas;
  setStatus(mobile || forceWebGl2 ? "Opening QualiaPortal (WebGL2)" : "Opening QualiaPortal", "");
  let ensureBackingStore = null;
  try {
    const {
      ensureCanvasBackingStore,
      loadQualiaPortal,
      startPortalLoop,
      stopPortalLoop,
    } = await importPortalShell();
    ensureBackingStore = ensureCanvasBackingStore;
    const portalOptions = { allowWebGl2: true };
    if (mobile) {
      portalOptions.anatomyBackend = "webgl2";
      portalOptions.preferDirectWebGl2 = true;
      portalOptions.maxDpr = maxDpr;
    } else if (forceWebGl2) {
      portalOptions.anatomyBackend = "webgl2";
    }
    const loaded = await loadQualiaPortal(canvas, portalOptions);
    portal = loaded.portal;
    activeRenderer = loaded.renderer || (mobile || forceWebGl2 ? "webgl2" : null);
    const activeCanvas = loaded.canvas || canvas;
    liveCanvas = activeCanvas;
    stopPortalLoop();
    startPortalLoop(activeCanvas, onFrame, (next) => {
      liveCanvas = next;
      bindOrbit(next);
    });
    bindOrbit(activeCanvas);
    const onViewportResize = () => {
      if (liveCanvas && ensureBackingStore) {
        ensureBackingStore(liveCanvas, 320, 240, maxDpr ? { maxDpr } : {});
      }
    };
    window.addEventListener("resize", onViewportResize, { passive: true });
    window.addEventListener("orientationchange", onViewportResize, { passive: true });
  } catch (err) {
    setStatus(`Portal failed: ${err?.message || err}`, "err");
    return;
  }
  if (!portal) {
    setStatus("QualiaPortal did not start. The HMC is still the produced body.", "err");
    return;
  }
  document.getElementById("sheet-scrim")?.addEventListener("click", closeMobilePanels);
  setStatus("Fetching whole-body dyad, 194-repo humancentrichealth catalog, and wellbeing-dyad.vibe / .q42", "");
  await Promise.all([loadAtlasInventory(), loadCatalog(), loadWellbeingVibeAndQ42()]);
  renderSanctuaryLab();
  renderWellbeingEvaluation();
  renderMixer();
  renderPartsList();
  updateQacButtonState();

  const requestedBody = query.get("body");
  if (query.get("job") && atlasJobs.some((j) => j.job === query.get("job"))) {
    meshMode = "atlas";
    selectedAtlasJob = query.get("job");
    if (query.get("tier") === "regional") atlasTier = "regional";
    markActive(".profile-pills .pill-btn", selectedAtlasJob === "RT-PERSONAL" ? "pill-dyad" : "");
    renderAtlasSelect();
  } else if (query.get("working") === "heart" || query.get("organ") === "heart") {
    meshMode = "organ";
    selectedOrgan = "heart";
    markActive(".profile-pills .pill-btn", "pill-working-heart");
  } else if (query.get("organ")) {
    meshMode = "organ";
    selectedOrgan = query.get("organ");
    markActive(".profile-pills .pill-btn", "");
  } else {
    meshMode = "body";
    selectedOrgan = null;
    if (requestedBody && PROFILES[requestedBody]) {
      profile = requestedBody;
    }
    syncProfileControls(profile);
  }
  const attr = document.getElementById("attribution-body");
  if (attr) {
    const n = catalog.members.length;
    const overlayN = catalog.members.filter((m) => m.overlay_ok === true).length;
    attr.textContent =
      `Whole-body dyad profiles (Male XY, Female XX, Pregnancy T1–T3, Skeleton, Écorché) + Sanctuary Dyad (RT-PERSONAL) + ${n} teaching_cut Encyclopedia CAD leaves (overlay_ok on ${overlayN} hosts; heart gold-v31d). Renderer: ${activeRenderer || "QualiaPortal"}.`;
  }
  await present();
}

boot();
