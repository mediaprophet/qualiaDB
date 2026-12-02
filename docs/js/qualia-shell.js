/**
 * Thin loader for the Qualia WASM portal (Semantic Subjectivity Bifurcation Portal).
 */

import { defaultTelemetry } from './ambient-viz.js';
import { debugEnv, debugLog, debugTime, debugWarn } from './qualia-debug.js';
import { fetchWasmBinary } from './wasm-fetch.js';

let portal = null;
let portalModule = null;
let rafId = null;
let portalRecoveryPolicy = null;

export const DAEMON_DEFAULT_PORT = 4242;
export const DAEMON_BASE = `http://127.0.0.1:${DAEMON_DEFAULT_PORT}`;

export const DaemonLinkState = {
    OFFLINE: 'offline',
    SLICE_UNAVAILABLE: 'slice_unavailable',
    AUTH_FAILED: 'auth_failed',
    LIVE: 'live',
};

const STANDPOINT_IDENTIFIER = 2;

const TENSOR_HEADER_BYTES = 32;
const TENSOR_MAGIC = 0x5134_322a;

let daemonLinkState = DaemonLinkState.OFFLINE;
const daemonLinkListeners = new Set();

let daemonEventSource = null;
let currentRevision = 0;
let refreshDebounceTimer = null;
const REFRESH_DEBOUNCE_MS = 250;
let sessionNonce = null;
let daemonDevMode = false;
const signingKeyCache = new Map();

/** Canonical f32 formatting — must match `daemon_tensor::format_canonical_f32`. */
function formatCanonicalF32(v) {
    const s = Number(v).toFixed(6);
    return s.replace(/\.?0+$/, '');
}

/** Canonical request string: `"{nonce}|{standpoint_class}|{t_slice}|{t_window}"` */
export function canonicalTensorSlicePayload(nonce, standpointClass, tSlice, tWindow) {
    return `${nonce}|${standpointClass}|${formatCanonicalF32(tSlice)}|${formatCanonicalF32(tWindow)}`;
}

export function generateSessionNonce() {
    const bytes = new Uint8Array(12);
    crypto.getRandomValues(bytes);
    return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

export function getSessionNonce() {
    if (!sessionNonce) {
        sessionNonce = generateSessionNonce();
    }
    return sessionNonce;
}

function bytesToHex(bytes) {
    return Array.from(new Uint8Array(bytes), (b) => b.toString(16).padStart(2, '0')).join('');
}

async function importEd25519SigningKey(seed32) {
    return crypto.subtle.importKey(
        'raw',
        seed32,
        { name: 'Ed25519' },
        false,
        ['sign'],
    );
}

/**
 * Resolve signing key for identifier DID. Dev daemon exposes derived seed via
 * `GET /tensor/dev-signing-key` (localhost pairing only).
 */
async function ensureIdentifierSigningKey(identifierDid, base, devMode) {
    if (!identifierDid) return null;
    const cacheKey = `${base}:${identifierDid}`;
    if (signingKeyCache.has(cacheKey)) {
        return signingKeyCache.get(cacheKey);
    }
    if (!devMode) {
        console.warn('Identifier signing requires dev daemon pairing or provisioned key');
        return null;
    }
    try {
        const res = await fetch(
            `${base}/tensor/dev-signing-key?identifier_did=${encodeURIComponent(identifierDid)}`,
            { signal: AbortSignal.timeout(4000) },
        );
        if (!res.ok) return null;
        const body = await res.json();
        const seedHex = body.signing_key_hex;
        if (!seedHex || seedHex.length !== 64) return null;
        const seed = new Uint8Array(32);
        for (let i = 0; i < 32; i++) {
            seed[i] = parseInt(seedHex.slice(i * 2, i * 2 + 2), 16);
        }
        const key = await importEd25519SigningKey(seed);
        signingKeyCache.set(cacheKey, key);
        return key;
    } catch (e) {
        console.warn('Failed to provision identifier signing key:', e);
        return null;
    }
}

async function signTensorSliceRequest({
    identifierDid,
    standpointClass,
    tSlice,
    tWindow,
    nonce,
    base,
    devMode,
}) {
    const signingKey = await ensureIdentifierSigningKey(identifierDid, base, devMode);
    if (!signingKey) {
        throw new Error('identifier_signing_key_unavailable');
    }
    const canonical = canonicalTensorSlicePayload(nonce, standpointClass, tSlice, tWindow);
    const sig = await crypto.subtle.sign(
        'Ed25519',
        signingKey,
        new TextEncoder().encode(canonical),
    );
    return bytesToHex(sig);
}

/**
 * Set canvas backing store from layout box (CSS 100% does not set width/height attributes).
 * @param {HTMLCanvasElement} canvas
 * @param {number} [minW=640]
 * @param {number} [minH=360]
 * @param {{ maxDpr?: number }} [opts] Cap devicePixelRatio on phones to limit WebGPU VRAM
 *   (Pixel DPR is often 2.5–3.5; full-res anatomy surfaces OOMed after pack decode).
 */
export function ensureCanvasBackingStore(canvas, minW = 640, minH = 360, opts = {}) {
    if (!canvas) return { w: minW, h: minH };
    const rect = canvas.getBoundingClientRect();
    const cssW = Math.max(Math.round(rect.width) || minW, 1);
    const cssH = Math.max(Math.round(rect.height) || minH, 1);
    const rawDpr = typeof window !== 'undefined' ? (window.devicePixelRatio || 1) : 1;
    const maxDpr = typeof opts.maxDpr === 'number' && opts.maxDpr > 0 ? opts.maxDpr : Infinity;
    const dpr = Math.min(rawDpr, maxDpr);
    const w = Math.round(cssW * dpr);
    const h = Math.round(cssH * dpr);
    if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
    }
    return { w, h, dpr };
}

/** Published portal artefact names (CI copies wasm-pack output → qualia.js + qualia_bg.wasm). */
function portalPkgUrls() {
    const base = new URL('../pkg/qualia/', import.meta.url);
    return {
        js: new URL('qualia.js?v=0.0.41-cinema17', base).href,
        wasm: new URL('qualia_bg.wasm?v=0.0.41-cinema17', base).href,
    };
}

export async function loadQualiaPortal(canvas, options = {}) {
    const { js, wasm } = portalPkgUrls();
    debugEnv({ portalJs: js, portalWasm: wasm, canvas: canvas?.id ?? null });
    const t = debugTime('loadQualiaPortal');
    let portalError = null;
    try {
        debugLog('import portal module', js);
        const mod = await import(js);
        debugLog('init portal wasm', wasm);
        const wasmResp = await fetchWasmBinary(wasm);
        await mod.default({ module_or_path: wasmResp });
        if (typeof mod.init_panic_hook === 'function') {
            mod.init_panic_hook();
            debugLog('init_panic_hook ok');
        }
        portalModule = mod;
        const backingOpts = typeof options.maxDpr === 'number' && options.maxDpr > 0
            ? { maxDpr: options.maxDpr }
            : {};
        ensureCanvasBackingStore(canvas, 640, 360, backingOpts);
        const directWebGl2 = options.anatomyBackend === 'webgl2' && options.preferDirectWebGl2 === true;
        // Compiled WASM features do not imply that this browser can initialize
        // a compatible GPU device. Probe APIs/adapters on detached resources
        // before claiming the presentation canvas (skipped on mobile direct WebGL2
        // to avoid mobile WebGPU requestAdapter stalls).
        let capabilityReport = null;
        if (!directWebGl2 && typeof mod.probe_portal_graphics === 'function') {
            try {
                capabilityReport = await mod.probe_portal_graphics();
                window.__qualiaGraphicsCapabilities = capabilityReport;
            } catch (e) {
                debugWarn('portal graphics capability probe failed', e);
            }
        }
        // Arm the WebGPU/WebGL2 3D path BEFORE constructing the portal: QualiaPortal::new()
        // paints one frame, and that initial canvas2d paint grabs a 2d context on the canvas, which
        // makes the WebGPU/WebGL2 surface fail to bind ("canvas already in use"). Init first → new()'s
        // first paint adopts the stashed renderer instead.
        const browserGpuApi = typeof navigator !== 'undefined' && !!navigator.gpu;
        const preferredRenderer = options.anatomyBackend
            || capabilityReport?.recommended_backend
            || (browserGpuApi ? 'webgpu' : 'none');
        const allowWebGl2 = preferredRenderer !== 'none' && preferredRenderer !== 'canvas2d'
            && (options.allowWebGl2 === true
                || (options.allowWebGl2 !== false && capabilityReport?.webgl2_context_created === true));
        let armedRenderer = null;
        let rendererError = null;
        let webgpuAttempted = false;
        const replaceClaimedCanvas = () => {
            const replacement = canvas.cloneNode(false);
            canvas.replaceWith(replacement);
            canvas = replacement;
            ensureCanvasBackingStore(canvas, 640, 360, backingOpts);
        };
        const tryDirectWebGl2 = () => {
            if (!allowWebGl2 || typeof mod.portal_init_webgl2 !== 'function') return false;
            let webgl2CanvasClaimed = false;
            try {
                if (mod.portal_init_webgl2(canvas)) {
                    armedRenderer = 'webgl2';
                    debugLog('portal_init_webgl2 ok');
                    return true;
                }
                webgl2CanvasClaimed = true;
            } catch (e) {
                webgl2CanvasClaimed = true;
                rendererError = String((e && e.message) || e).slice(0, 400);
            }
            if (!armedRenderer && webgl2CanvasClaimed) {
                replaceClaimedCanvas();
            }
            return false;
        };
        const tryEtalonGpu = async (preferWebGl2) => {
            const initFn = typeof mod.portal_init_with_backend === 'function'
                ? (c) => mod.portal_init_with_backend(c, preferWebGl2)
                : (!preferWebGl2 && typeof mod.portal_init_webgpu === 'function'
                    ? (c) => mod.portal_init_webgpu(c)
                    : null);
            if (!initFn) return false;
            webgpuAttempted = true;
            const raf2 = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
            const attempts = preferWebGl2 ? 1 : 2;
            for (let attempt = 0; attempt < attempts; attempt++) {
                let ok = false, err = null;
                try { ok = await initFn(canvas); }
                catch (e) { err = String((e && e.message) || e).slice(0, 400); }
                window.__qualiaGpuInit = { ok, err, attempt, preferWebGl2, w: canvas.width, h: canvas.height };
                if (ok) {
                    armedRenderer = (typeof mod.portal_gpu_backend === 'function' && mod.portal_gpu_backend())
                        || (preferWebGl2 ? 'webgl2' : 'webgpu');
                    debugLog('portal_init_with_backend ok', { attempt, preferWebGl2, armedRenderer });
                    return true;
                }
                rendererError = err;
                // Do not keep retrying a timed-out/no-adapter probe or an already-claimed canvas;
                // replace the canvas and fall back to WebGL2 immediately.
                if (!err || mod.portal_webgpu_canvas_claimed?.()) {
                    break;
                }
                if (attempt + 1 < attempts) await raf2();
            }
            return false;
        };
        if (directWebGl2) {
            window.__qualiaGpuInit = { skipped: true, directWebGl2: true, recommendation: 'webgl2' };
            if (!tryDirectWebGl2()) {
                await tryEtalonGpu(true);
            }
        } else if (preferredRenderer === 'webgpu' && browserGpuApi) {
            await tryEtalonGpu(false);
        } else if (allowWebGl2 && (preferredRenderer === 'webgl2' || !browserGpuApi)) {
            await tryEtalonGpu(true);
        } else {
            window.__qualiaGpuInit = {
                skipped: true,
                hasFn: typeof mod.portal_init_with_backend === 'function' || typeof mod.portal_init_webgpu === 'function',
                hasGpu: browserGpuApi,
                recommendation: preferredRenderer,
            };
        }
        // WebGPU and WebGL2/Canvas2D contexts are mutually exclusive on one
        // canvas. A failed WebGPU surface may already have claimed it, so give
        // the next fallback a fresh element with the same DOM attributes.
        if (!armedRenderer && webgpuAttempted) {
            replaceClaimedCanvas();
        }
        if (!armedRenderer && !directWebGl2) {
            tryDirectWebGl2();
        }
        window.__qualiaAnatomyInit = {
            preferredRenderer,
            renderer: armedRenderer,
            error: rendererError,
        };
        portalRecoveryPolicy = {
            initialRenderer: armedRenderer,
            allowWebGl2,
            webgl2Available: capabilityReport?.webgl2_context_created === true || armedRenderer === 'webgl2',
            maxDpr: backingOpts.maxDpr,
        };
        if (options.requireBodyRenderer === true && !armedRenderer) {
            throw new Error(rendererError || 'No WebGPU or WebGL2 Anatomy renderer is available');
        }
        // No armed renderer is a completed initialization refusal, not a GPU
        // still on its way. Notify the existing frame-boundary adoption hook.
        if (!armedRenderer && typeof mod.portal_abort_webgpu === 'function') {
            mod.portal_abort_webgpu();
        }
        portal = new mod.QualiaPortal(canvas);
        const liveBackend = (typeof mod.portal_gpu_backend === 'function' && mod.portal_gpu_backend()) || armedRenderer;
        if (liveBackend) {
            armedRenderer = liveBackend;
            if (window.__qualiaAnatomyInit) window.__qualiaAnatomyInit.renderer = armedRenderer;
            if (portalRecoveryPolicy) portalRecoveryPolicy.initialRenderer = armedRenderer;
        }
        const tier = portal.tier?.() ?? -1;
        debugLog('QualiaPortal ready', { source: 'qualia-portal', tier, renderer: armedRenderer });
        t.end({ source: 'qualia-portal', tier, renderer: armedRenderer });
        return { portal, mod, source: 'qualia-portal', renderer: armedRenderer, canvas, portalError: null };
    } catch (e) {
        portalError = e;
        debugWarn('portal pkg failed, falling back to playground wasm-full', e);
        console.warn('Qualia portal pkg not found, falling back to qualia_core_db.wasm', e);
        try {
            const fallback = new URL('../playground/qualia_core_db.js?v=0.0.40-mobile-recovery4', import.meta.url).href;
            debugLog('import fallback', fallback);
            const mod = await import(fallback);
            const fallbackWasm = new URL('../playground/qualia_core_db_bg.wasm', import.meta.url).href;
            const fbResp = await fetchWasmBinary(fallbackWasm);
            await mod.default({ module_or_path: fbResp });
            portalModule = mod;
            t.end({ source: 'qualia-core-db', portal: false });
            return { portal: null, mod, source: 'qualia-core-db', portalError };
        } catch (fallbackErr) {
            portalError = portalError ?? fallbackErr;
            debugError('portal and playground wasm both failed', { portalError, fallbackErr });
            throw fallbackErr;
        }
    }
}

export function startPortalLoop(canvas, onFrame, onCanvasReplaced) {
    if (!portal) return;
    stopPortalLoop();
    let last = performance.now();
    let recoveryInFlight = false;
    let recoveryCount = 0;
    const replaceCanvas = () => {
        const oldCanvas = canvas;
        const nextCanvas = oldCanvas.cloneNode(false);
        oldCanvas.replaceWith(nextCanvas);
        canvas = nextCanvas;
        const maxDpr = portalRecoveryPolicy?.maxDpr;
        ensureCanvasBackingStore(canvas, 640, 360, maxDpr ? { maxDpr } : {});
        onCanvasReplaced?.(canvas, oldCanvas);
        return canvas;
    };
    const recoverGraphics = async () => {
        if (recoveryInFlight || !portal?.graphics_recovery_requested?.()) return;
        recoveryInFlight = true;
        recoveryCount += 1;
        let backend = 'canvas2d';
        let currentCanvas = replaceCanvas();
        const mod = portalModule;
        const canvasOnly = portal?.graphics_recovery_canvas_only?.() === true;
        const webgpuRetryAllowed = !canvasOnly && recoveryCount <= 2
            && portalRecoveryPolicy?.initialRenderer === 'webgpu'
            && typeof mod?.portal_init_webgpu === 'function';
        const webgl2Allowed = !canvasOnly && portalRecoveryPolicy?.allowWebGl2 === true
            && portalRecoveryPolicy?.webgl2Available === true
            && typeof mod?.portal_init_webgl2 === 'function';
        const chooseRecoveryBackend = (retryWebGpu) => mod?.recommend_graphics_recovery?.(
            retryWebGpu,
            webgl2Allowed,
        ) || (retryWebGpu ? 'webgpu' : (webgl2Allowed ? 'webgl2' : 'canvas2d'));
        try {
            if (chooseRecoveryBackend(webgpuRetryAllowed) === 'webgpu'
                && await mod.portal_init_webgpu(currentCanvas)) {
                backend = (typeof mod.portal_gpu_backend === 'function' && mod.portal_gpu_backend()) || 'webgpu';
            } else if (backend !== 'webgpu') {
                if (mod?.portal_webgpu_canvas_claimed?.()) currentCanvas = replaceCanvas();
                if (chooseRecoveryBackend(false) === 'webgl2') {
                    let webgl2CanvasClaimed = false;
                    try {
                        if (mod.portal_init_webgl2(currentCanvas)) backend = 'webgl2';
                        else webgl2CanvasClaimed = true;
                    } catch (error) {
                        webgl2CanvasClaimed = true;
                        debugWarn('WebGL2 graphics recovery failed', error);
                    }
                    if (backend === 'canvas2d' && webgl2CanvasClaimed) {
                        currentCanvas = replaceCanvas();
                    }
                }
                if (backend === 'canvas2d' && mod?.portal_webgpu_canvas_claimed?.()) {
                    currentCanvas = replaceCanvas();
                }
            }
        } catch (error) {
            debugWarn('WebGPU graphics recovery failed', error);
            if (mod?.portal_webgpu_canvas_claimed?.()) currentCanvas = replaceCanvas();
            if (chooseRecoveryBackend(false) === 'webgl2') {
                let webgl2CanvasClaimed = false;
                try {
                    if (mod.portal_init_webgl2(currentCanvas)) backend = 'webgl2';
                    else webgl2CanvasClaimed = true;
                } catch (webglError) {
                    webgl2CanvasClaimed = true;
                    debugWarn('WebGL2 graphics recovery failed', webglError);
                }
                if (backend === 'canvas2d' && webgl2CanvasClaimed) {
                    currentCanvas = replaceCanvas();
                }
            }
            if (backend === 'canvas2d' && mod?.portal_webgpu_canvas_claimed?.()) {
                currentCanvas = replaceCanvas();
            }
        } finally {
            portal?.complete_graphics_recovery?.(backend);
            window.__qualiaGraphicsRecovery = { backend, attempt: recoveryCount };
            recoveryInFlight = false;
        }
    };
    const loop = (now) => {
        const stamp = Number.isFinite(now) ? now : performance.now();
        let dt = stamp - last;
        last = stamp;
        if (!Number.isFinite(dt) || dt < 0) dt = 16.67;
        dt = Math.min(dt, 50);
        if (!recoveryInFlight) {
            try {
                portal.tick(canvas, dt);
                onFrame?.(portal.tier(), dt);
            } catch (e) {
                console.error('QualiaPortal tick', e);
            }
            if (portal.graphics_recovery_requested?.()) void recoverGraphics();
        }
        rafId = requestAnimationFrame(loop);
    };
    rafId = requestAnimationFrame(loop);
}

export function stopPortalLoop() {
    if (rafId) cancelAnimationFrame(rafId);
    rafId = null;
}

export function getPortal() {
    return portal;
}

export function getPortalModule() {
    return portalModule;
}

/** Human-Centric observer standpoint (decoupled from camera lens). */
export function setPortalStandpoint(
    standpointClass = 0,
    epistemicQ = 1.0,
    tSlice = 0.5,
    tWindow = 1.0,
    identifierDid = '',
) {
    portal?.set_standpoint?.(standpointClass, epistemicQ, tSlice, tWindow, identifierDid);
}

export function setPortalTemporalScrub(tSlice, tWindow = 0.08) {
    if (!portal?.set_standpoint) return;
    const cls = portal.standpoint_class?.() ?? 0;
    const q = portal.epistemic_q?.() ?? 1.0;
    portal.set_standpoint(cls, q, tSlice, tWindow, '');
}

export async function applyTelemetryFromWasm(portalInstance) {
    const mod = portalModule;
    if (!mod) return null;
    try {
        if (typeof mod.sample_browser_telemetry_wasm === 'function') {
            return mod.sample_browser_telemetry_wasm();
        }
        if (portalInstance?.sample_telemetry) {
            return portalInstance.sample_telemetry();
        }
    } catch (_) { /* ignore */ }
    return null;
}

function telemetryToFloats(partial) {
    const base = defaultTelemetry();
    const merged = { ...base, ...partial };
    return new Float32Array([
        merged.memory_pressure, merged.network_ripple, merged.baking_crystallization,
        merged.logic_flashes, merged.llm_heat, merged.quantum_activity,
        merged.spectral_shift, merged.temporal_pulse, merged.epistemic_density,
        merged.manifold_pressure, 0, 0,
    ]);
}

export function getDaemonLinkState() {
    return daemonLinkState;
}

export function onDaemonLinkState(listener) {
    daemonLinkListeners.add(listener);
    return () => daemonLinkListeners.delete(listener);
}

function setDaemonLinkState(state) {
    if (daemonLinkState === state) return;
    daemonLinkState = state;
    for (const fn of daemonLinkListeners) {
        try { fn(state); } catch (_) { /* ignore */ }
    }
}

function pulseNetworkRipple(portalInstance, amount = 0.85) {
    portalInstance?.set_telemetry?.(telemetryToFloats({ network_ripple: amount }));
}

function decayNetworkRipple(portalInstance) {
    pulseNetworkRipple(portalInstance, 0.06);
}

export function parseTensorNodeCount(arrayBuffer) {
    if (!arrayBuffer || arrayBuffer.byteLength < TENSOR_HEADER_BYTES) return 0;
    const view = new DataView(arrayBuffer);
    if (view.getUint32(0, true) !== TENSOR_MAGIC) return 0;
    return view.getUint32(8, true);
}

/** Probe daemon liveness (`GET /health`). */
export async function probeDaemonHealth(base = DAEMON_BASE, timeoutMs = 2000) {
    try {
        const res = await fetch(`${base}/health`, {
            method: 'GET',
            signal: AbortSignal.timeout(timeoutMs),
        });
        if (!res.ok) return null;
        return await res.json();
    } catch (_) {
        return null;
    }
}

/**
 * Fetch binary Tensor10D SOA (`GET /tensor/slice`) — ArrayBuffer for zero-copy WASM upload.
 */
export async function fetchTensorSliceFromDaemon(options = {}) {
    const {
        base = DAEMON_BASE,
        maxNodes = 12_000,
        tSlice = 0.5,
        tWindow = 1.0,
        standpointClass = 0,
        identifierDid = '',
        lane = standpointClass >= STANDPOINT_IDENTIFIER ? 'identifier' : 'commons',
        timeoutMs = 12_000,
        devMode = false,
    } = options;

    const nonce = options.sessionNonce ?? getSessionNonce();

    const params = new URLSearchParams({
        max_nodes: String(maxNodes),
        t_slice: String(tSlice),
        t_window: String(tWindow),
        lane,
    });

    const headers = {
        Accept: 'application/octet-stream',
        'X-Qualia-Standpoint-Class': String(standpointClass),
        'X-Qualia-T-Slice': String(tSlice),
        'X-Qualia-T-Window': String(tWindow),
        'X-Qualia-Lane': lane,
    };

    if (standpointClass >= STANDPOINT_IDENTIFIER) {
        const did = identifierDid?.trim();
        if (!did) {
            const err = new Error('identifier_did_required');
            err.status = 403;
            err.code = 'identifier_did_required';
            throw err;
        }
        headers['X-Qualia-Session-Nonce'] = nonce;
        headers['X-Qualia-Identifier-Did'] = did;
        headers['X-Qualia-Signature'] = await signTensorSliceRequest({
            identifierDid: did,
            standpointClass,
            tSlice,
            tWindow,
            nonce,
            base,
            devMode,
        });
    }

    const res = await fetch(`${base}/tensor/slice?${params}`, {
        method: 'GET',
        headers,
        signal: AbortSignal.timeout(timeoutMs),
    });
    if (!res.ok) {
        const err = new Error(`tensor/slice HTTP ${res.status}`);
        err.status = res.status;
        if (res.status === 403) {
            try {
                const body = await res.json();
                err.code = body.code ?? 'tensor_slice_auth_failed';
            } catch (_) {
                err.code = 'tensor_slice_auth_failed';
            }
        }
        throw err;
    }
    return res.arrayBuffer();
}

function handleTensorSliceAuthFailure(portalInstance, err) {
    setDaemonLinkState(DaemonLinkState.AUTH_FAILED);
    const tSlice = portalInstance?.t_slice?.() ?? 0.5;
    const tWindow = portalInstance?.t_window?.() ?? 1.0;
    setPortalStandpoint(0, 1.0, tSlice, tWindow, '');
    console.warn('Identifier tensor slice rejected — reset to Spectator:', err?.code ?? err);
}

/**
 * Re-fetch tensor slice and upload to portal (no health probe). Used by SSE revision sync.
 */
export async function refreshTensorSliceFromDaemon(portalInstance, options = {}) {
    const {
        base = DAEMON_BASE,
        maxNodes = 12_000,
        onRefreshed,
    } = options;

    if (!portalInstance?.upload_tensor_buffer) {
        return { nodes: 0, byteLength: 0 };
    }

    pulseNetworkRipple(portalInstance, 0.78);

    const tSlice = portalInstance?.t_slice?.() ?? 0.5;
    const tWindow = portalInstance?.t_window?.() ?? 1.0;
    const standpointClass = portalInstance?.standpoint_class?.() ?? 0;

    let buf;
    try {
        buf = await fetchTensorSliceFromDaemon({
            base,
            maxNodes,
            tSlice,
            tWindow,
            standpointClass,
            identifierDid: options.identifierDid,
            devMode: options.devMode ?? daemonDevMode,
        });
    } catch (e) {
        decayNetworkRipple(portalInstance);
        if (e?.status === 403) {
            handleTensorSliceAuthFailure(portalInstance, e);
        }
        throw e;
    }

    if (!buf || buf.byteLength < TENSOR_HEADER_BYTES) {
        decayNetworkRipple(portalInstance);
        return { nodes: 0, byteLength: 0 };
    }

    const nodes = parseTensorNodeCount(buf);
    portalInstance.upload_tensor_buffer(new Uint8Array(buf));
    lastTensorBufferFromDaemon = buf;
    decayNetworkRipple(portalInstance);
    onRefreshed?.({ nodes, byteLength: buf.byteLength });
    return { nodes, byteLength: buf.byteLength };
}

function debouncedRefreshTensorSlice(portalInstance, options = {}) {
    if (refreshDebounceTimer) clearTimeout(refreshDebounceTimer);
    refreshDebounceTimer = setTimeout(() => {
        refreshDebounceTimer = null;
        refreshTensorSliceFromDaemon(portalInstance, options).catch((e) => {
            if (e?.status !== 403) {
                console.warn('Daemon tensor refresh failed:', e);
            }
        });
    }, REFRESH_DEBOUNCE_MS);
}

/**
 * Subscribe to `GET /tensor/events` SSE; debounced re-fetch on graph revision bumps.
 */
export function startDaemonEventStream(portalInstance, options = {}) {
    stopDaemonEventStream();
    if (!portalInstance) return;

    const base = options.base ?? DAEMON_BASE;
    const url = `${base}/tensor/events`;

    try {
        daemonEventSource = new EventSource(url);
    } catch (e) {
        console.warn('EventSource unavailable:', e);
        return;
    }

    daemonEventSource.onmessage = (ev) => {
        try {
            const payload = JSON.parse(ev.data);
            const newRev = payload.revision;
            if (typeof newRev === 'number' && newRev > currentRevision) {
                currentRevision = newRev;
                debouncedRefreshTensorSlice(portalInstance, options);
            }
        } catch (_) { /* ignore malformed SSE payload */ }
    };

    daemonEventSource.onerror = () => {
        // EventSource reconnects automatically; no badge downgrade on transient drops.
    };
}

export function stopDaemonEventStream() {
    if (daemonEventSource) {
        daemonEventSource.close();
        daemonEventSource = null;
    }
    if (refreshDebounceTimer) {
        clearTimeout(refreshDebounceTimer);
        refreshDebounceTimer = null;
    }
}

export function getDaemonGraphRevision() {
    return currentRevision;
}

/**
 * Probe → ripple → binary fetch → `upload_tensor_buffer`. Badge state machine:
 * Offline → Slice unavailable → Live.
 */
export async function connectPortalToDaemon(portalInstance, options = {}) {
    const {
        base = DAEMON_BASE,
        maxNodes = 12_000,
        onLoaded,
    } = options;

    setDaemonLinkState(DaemonLinkState.OFFLINE);
    stopDaemonEventStream();

    const health = await probeDaemonHealth(base, options.healthTimeoutMs ?? 2000);
    if (!health) {
        setDaemonLinkState(DaemonLinkState.OFFLINE);
        return { state: DaemonLinkState.OFFLINE, health: null, nodes: 0 };
    }
    daemonDevMode = health.dev_mode === true;

    pulseNetworkRipple(portalInstance, 0.92);

    try {
        const tSlice = portalInstance?.t_slice?.() ?? 0.5;
        const tWindow = portalInstance?.t_window?.() ?? 1.0;
        const standpointClass = portalInstance?.standpoint_class?.() ?? 0;

        const identifierDid = options.identifierDid
            ?? document.getElementById('identifier-did')?.value?.trim()
            ?? '';
        const buf = await fetchTensorSliceFromDaemon({
            base,
            maxNodes,
            tSlice,
            tWindow,
            standpointClass,
            identifierDid,
            devMode: daemonDevMode,
        });

        if (!buf || buf.byteLength < TENSOR_HEADER_BYTES) {
            decayNetworkRipple(portalInstance);
            setDaemonLinkState(DaemonLinkState.SLICE_UNAVAILABLE);
            return { state: DaemonLinkState.SLICE_UNAVAILABLE, health, nodes: 0 };
        }

        const nodes = parseTensorNodeCount(buf);
        portalInstance.upload_tensor_buffer(new Uint8Array(buf));
        lastTensorBufferFromDaemon = buf;
        decayNetworkRipple(portalInstance);
        setDaemonLinkState(DaemonLinkState.LIVE);
        currentRevision = health.graph_revision ?? currentRevision;
        startDaemonEventStream(portalInstance, {
            base,
            maxNodes,
            onRefreshed: options.onRefreshed,
            identifierDid,
            devMode: daemonDevMode,
        });
        onLoaded?.({ nodes, byteLength: buf.byteLength, health });
        return { state: DaemonLinkState.LIVE, health, nodes };
    } catch (e) {
        decayNetworkRipple(portalInstance);
        if (e?.status === 403) {
            handleTensorSliceAuthFailure(portalInstance, e);
            return { state: DaemonLinkState.AUTH_FAILED, health, nodes: 0, error: e };
        }
        console.warn('Daemon tensor slice failed:', e);
        setDaemonLinkState(DaemonLinkState.SLICE_UNAVAILABLE);
        return { state: DaemonLinkState.SLICE_UNAVAILABLE, health, nodes: 0, error: e };
    }
}

let lastTensorBufferFromDaemon = null;

export function getLastDaemonTensorBuffer() {
    return lastTensorBufferFromDaemon;
}

export function daemonBadgeLabel(state, tier = 0) {
    const tierLabel = `T${tier}`;
    switch (state) {
        case DaemonLinkState.LIVE:
            return `Qualia WASM · ${tierLabel} · Live`;
        case DaemonLinkState.AUTH_FAILED:
            return `Qualia WASM · ${tierLabel} · Auth Failed`;
        case DaemonLinkState.SLICE_UNAVAILABLE:
            return `Qualia WASM · ${tierLabel} · Slice unavailable`;
        default:
            return `Qualia WASM · ${tierLabel} · Local Edge Only`;
    }
}

let acousticContext = null;
let acousticNode = null;
let acousticSab = null;
let acousticSyncTimer = null;

/**
 * Mount U3 AcousticPlane — binaural stereo + optional SAB zero-copy (COOP/COEP).
 */
export async function mountAcousticPlane(portalInstance = portal, options = {}) {
    const {
        workletUrl = new URL('./qualia-audio-worklet.js', import.meta.url).href,
        syncIntervalMs = 50,
        autoStart = true,
        useSab = true,
    } = options;

    if (!portalInstance) {
        console.warn('mountAcousticPlane: portal not loaded');
        return null;
    }

    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return null;

    if (!acousticContext) {
        acousticContext = new AudioCtx({ latencyHint: 'interactive' });
    }
    if (acousticContext.state === 'suspended' && autoStart) {
        await acousticContext.resume();
    }

    const sabOk = useSab && typeof portalInstance.create_acoustic_sab === 'function' && window.crossOriginIsolated;
    if (sabOk) {
        try {
            acousticSab = portalInstance.create_acoustic_sab();
        } catch (e) {
            console.warn('AcousticPlane SAB fallback to MessagePort', e);
            acousticSab = null;
        }
    }

    if (!acousticNode) {
        await acousticContext.audioWorklet.addModule(workletUrl);
        acousticNode = new AudioWorkletNode(acousticContext, 'qualia-acoustic', {
            numberOfOutputs: 1,
            outputChannelCount: [2],
            processorOptions: { sab: acousticSab },
        });
        acousticNode.connect(acousticContext.destination);
        if (acousticSab) {
            acousticNode.port.postMessage({ type: 'sab', buffer: acousticSab });
        }
    }

    const sync = () => {
        try {
            if (acousticSab && typeof portalInstance.publish_acoustic_sab === 'function') {
                portalInstance.publish_acoustic_sab(acousticSab);
            } else if (typeof portalInstance.acoustic_uniform_floats === 'function') {
                const floats = portalInstance.acoustic_uniform_floats();
                acousticNode.port.postMessage({ type: 'uniform', floats });
            }

        } catch (e) {
            console.warn('AcousticPlane sync', e);
        }
    };

    if (acousticSyncTimer) clearInterval(acousticSyncTimer);
    sync();
    acousticSyncTimer = setInterval(sync, syncIntervalMs);
    return { context: acousticContext, node: acousticNode, sab: acousticSab };
}

export function unmountAcousticPlane() {
    if (acousticSyncTimer) {
        clearInterval(acousticSyncTimer);
        acousticSyncTimer = null;
    }
    if (acousticNode) {
        acousticNode.disconnect();
        acousticNode = null;
    }
    if (acousticContext) {
        acousticContext.close().catch(() => {});
        acousticContext = null;
    }
    acousticSab = null;
}

export function setAcousticEnabled(enabled, portalInstance = portal) {
    portalInstance?.set_acoustic_enabled?.(enabled);
    acousticNode?.port.postMessage({ type: 'mute', mute: !enabled });
}

export function updateDaemonBadge(elementId = 'wasm-text', dotId = 'wasm-dot', portalInstance = portal) {
    const textEl = document.getElementById(elementId);
    const dotEl = document.getElementById(dotId);
    if (!textEl) return;

    const tier = portalInstance?.tier?.() ?? 0;
    textEl.textContent = daemonBadgeLabel(daemonLinkState, tier);

    if (dotEl) {
        dotEl.classList.remove('bg-slate-500', 'bg-emerald-500', 'bg-amber-500', 'bg-cyan-500', 'bg-red-500');
        if (daemonLinkState === DaemonLinkState.LIVE) {
            dotEl.classList.add('bg-emerald-500');
        } else if (daemonLinkState === DaemonLinkState.AUTH_FAILED) {
            dotEl.classList.add('bg-red-500');
        } else if (daemonLinkState === DaemonLinkState.SLICE_UNAVAILABLE) {
            dotEl.classList.add('bg-amber-500');
        } else {
            dotEl.classList.add('bg-slate-500');
        }
    }
}
