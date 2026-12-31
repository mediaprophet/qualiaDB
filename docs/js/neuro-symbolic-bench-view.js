/**
 * Shared renderer for the 5-track Neuro-Symbolic benchmark telemetry JSON
 * produced by `synth-audit neuro-symbolic --json` (`synth.neuro-symbolic-tracks/v1`).
 *
 * Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
 */

const STYLE_ID = 'ns-bench-view-styles';

const TRACK_ACCENTS = {
    1: { border: 'rgba(167, 139, 250, 0.38)', text: '#c4b5fd', bg: 'rgba(167, 139, 250, 0.12)', bar: '#a78bfa' },
    2: { border: 'rgba(52, 211, 153, 0.38)', text: '#6ee7b7', bg: 'rgba(52, 211, 153, 0.12)', bar: '#34d399' },
    3: { border: 'rgba(34, 211, 238, 0.38)', text: '#67e8f9', bg: 'rgba(34, 211, 238, 0.12)', bar: '#22d3ee' },
    4: { border: 'rgba(251, 191, 36, 0.38)', text: '#fcd34d', bg: 'rgba(251, 191, 36, 0.12)', bar: '#fbbf24' },
    5: { border: 'rgba(96, 165, 250, 0.38)', text: '#93c5fd', bg: 'rgba(96, 165, 250, 0.12)', bar: '#60a5fa' },
};

const SLM_COLORS = [
    '#22d3ee',
    '#34d399',
    '#a78bfa',
    '#fbbf24',
    '#60a5fa',
    '#fb7185',
    '#2dd4bf',
    '#c084fc',
];

export function escapeHtml(value) {
    return String(value ?? '').replace(/[&<>"']/g, (ch) => {
        switch (ch) {
            case '&': return '&amp;';
            case '<': return '&lt;';
            case '>': return '&gt;';
            case '"': return '&quot;';
            case "'": return '&#39;';
            default: return ch;
        }
    });
}

function ensureStyles() {
    if (typeof document === 'undefined' || !document.head || typeof document.getElementById !== 'function') {
        return;
    }
    if (document.getElementById(STYLE_ID)) return;
    const style = document.createElement('style');
    style.id = STYLE_ID;
    style.textContent = `
        .nsb-wrap { display: flex; flex-direction: column; gap: 1.5rem; color: #e2e8f0; font-family: 'Inter', system-ui, -apple-system, sans-serif; }
        .nsb-kpi-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(185px, 1fr)); gap: 0.85rem; }
        .nsb-kpi { background: rgba(5, 7, 12, 0.82); border: 1px solid rgba(148, 163, 184, 0.18); border-radius: 1rem; padding: 0.95rem 1.05rem; }
        .nsb-kpi-label { font-size: 0.68rem; text-transform: uppercase; letter-spacing: 0.08em; color: #94a3b8; font-weight: 600; }
        .nsb-kpi-val { font-family: 'JetBrains Mono', ui-monospace, monospace; font-size: 1.25rem; font-weight: 700; margin-top: 0.3rem; line-height: 1.2; font-variant-numeric: tabular-nums; }
        .nsb-kpi-sub { font-size: 0.72rem; color: #94a3b8; margin-top: 0.25rem; line-height: 1.35; }
        .nsb-tracks { display: flex; flex-direction: column; gap: 1.15rem; }
        .nsb-card { background: rgba(5, 7, 12, 0.86); border: 1px solid rgba(148, 163, 184, 0.18); border-radius: 1.25rem; padding: 1.2rem 1.35rem; backdrop-filter: blur(18px); -webkit-backdrop-filter: blur(18px); }
        .nsb-card-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.65rem; padding-bottom: 0.8rem; border-bottom: 1px solid rgba(148, 163, 184, 0.14); }
        .nsb-card-title { display: flex; flex-wrap: wrap; align-items: center; gap: 0.55rem; font-size: 1.02rem; font-weight: 700; color: #f8fafc; }
        .nsb-pill { display: inline-flex; align-items: center; gap: 0.32rem; border-radius: 9999px; padding: 0.18rem 0.62rem; font-size: 0.68rem; font-weight: 700; font-family: 'JetBrains Mono', ui-monospace, monospace; letter-spacing: 0.04em; white-space: nowrap; }
        .nsb-pill-pass { background: rgba(52, 211, 153, 0.14); color: #6ee7b7; border: 1px solid rgba(52, 211, 153, 0.38); }
        .nsb-pill-fail { background: rgba(251, 113, 133, 0.14); color: #fda4af; border: 1px solid rgba(251, 113, 133, 0.38); }
        .nsb-wp { background: rgba(148, 163, 184, 0.1); color: #cbd5e1; border: 1px solid rgba(148, 163, 184, 0.22); border-radius: 9999px; padding: 0.14rem 0.5rem; font-size: 0.65rem; font-family: 'JetBrains Mono', ui-monospace, monospace; }
        .nsb-dur { font-family: 'JetBrains Mono', ui-monospace, monospace; font-size: 0.72rem; color: #94a3b8; }
        .nsb-table-wrap { overflow-x: auto; margin-top: 0.75rem; }
        .nsb-table { width: 100%; border-collapse: collapse; font-size: 0.8rem; }
        .nsb-table th { text-align: left; font-size: 0.66rem; text-transform: uppercase; letter-spacing: 0.08em; color: #64748b; padding: 0.5rem 0.65rem; border-bottom: 1px solid rgba(148, 163, 184, 0.14); }
        .nsb-table td { padding: 0.5rem 0.65rem; border-bottom: 1px solid rgba(148, 163, 184, 0.08); vertical-align: middle; }
        .nsb-table td.mono { font-family: 'JetBrains Mono', ui-monospace, monospace; font-variant-numeric: tabular-nums; }
        .nsb-table tr:last-child td { border-bottom: none; }
        .nsb-slm { margin-top: 1rem; padding: 0.9rem 1rem; border-radius: 0.9rem; background: rgba(15, 23, 42, 0.65); border: 1px solid rgba(167, 139, 250, 0.24); }
        .nsb-slm-head { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.5rem; font-size: 0.76rem; color: #e2e8f0; margin-bottom: 0.65rem; }
        .nsb-slm-row { display: grid; grid-template-columns: minmax(130px, 165px) minmax(0, 1fr) minmax(105px, 130px); align-items: center; gap: 0.65rem; margin-bottom: 0.42rem; font-size: 0.72rem; }
        .nsb-slm-row:last-child { margin-bottom: 0; }
        .nsb-slm-name { font-family: 'JetBrains Mono', ui-monospace, monospace; color: #cbd5e1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
        .nsb-slm-track { position: relative; height: 14px; border-radius: 6px; background: rgba(2, 6, 23, 0.9); border: 1px solid rgba(148, 163, 184, 0.16); overflow: hidden; }
        .nsb-slm-bar { position: absolute; top: 1px; bottom: 1px; border-radius: 4px; opacity: 0.9; }
        .nsb-slm-meta { font-family: 'JetBrains Mono', ui-monospace, monospace; color: #94a3b8; text-align: right; white-space: nowrap; }
        .nsb-notes { margin: 0.85rem 0 0; padding-left: 1.1rem; font-size: 0.76rem; color: #94a3b8; line-height: 1.5; }
        .nsb-callout { background: rgba(251, 191, 36, 0.08); border: 1px solid rgba(251, 191, 36, 0.34); border-radius: 1.15rem; padding: 1.1rem 1.25rem; }
        .nsb-callout-title { font-size: 0.86rem; font-weight: 700; color: #fde68a; display: flex; flex-wrap: wrap; align-items: center; gap: 0.45rem; margin-bottom: 0.45rem; }
        .nsb-callout p { margin: 0.35rem 0; font-size: 0.8rem; color: #e2e8f0; line-height: 1.5; }
        .nsb-repro { background: rgba(5, 7, 12, 0.9); border: 1px solid rgba(34, 211, 238, 0.25); border-radius: 1.15rem; padding: 1rem 1.2rem; display: flex; flex-direction: column; gap: 0.7rem; }
        .nsb-cmd-row { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0.65rem; background: rgba(2, 6, 23, 0.85); border: 1px solid rgba(148, 163, 184, 0.16); border-radius: 0.75rem; padding: 0.6rem 0.85rem; }
        .nsb-cmd-code { font-family: 'JetBrains Mono', ui-monospace, monospace; font-size: 0.76rem; color: #67e8f9; word-break: break-all; }
        .nsb-copy-btn { appearance: none; cursor: pointer; border-radius: 0.55rem; padding: 0.3rem 0.68rem; font-size: 0.7rem; font-weight: 600; background: rgba(34, 211, 238, 0.14); color: #a5f3fc; border: 1px solid rgba(34, 211, 238, 0.34); transition: background 0.15s ease; }
        .nsb-copy-btn:hover { background: rgba(34, 211, 238, 0.26); }
        @media (max-width: 640px) {
            .nsb-slm-row { grid-template-columns: 1fr; gap: 0.2rem; }
            .nsb-slm-meta { text-align: left; }
        }
    `;
    document.head.appendChild(style);
}

function trackPassed(track) {
    if (!track) return false;
    if (typeof track.status === 'string') return track.status.toLowerCase() === 'pass';
    return track.passed === true;
}

function findMetric(tracks, trackId, name) {
    const track = tracks.find((t) => t && t.track_id === trackId);
    if (!track || !Array.isArray(track.metrics)) return null;
    return track.metrics.find((m) => m && m.name === name) || null;
}

const isFinNum = (v) => typeof v === 'number' && Number.isFinite(v);

const formatSavedPct = (pre, post) => {
    if (!(isFinNum(pre) && pre > 0 && isFinNum(post) && post >= 0)) return null;
    const pct = ((pre - post) / pre) * 100;
    return isFinNum(pct) ? pct.toFixed(1) : null;
};

function formatDuration(us) {
    if (!isFinNum(us) || us < 0) return '—';
    if (us >= 1000) return `${(us / 1000).toFixed(us >= 10000 ? 1 : 2)} ms`;
    return `${Math.round(us)} µs`;
}

function formatMetricValue(value, unit) {
    if (typeof value === 'number' && !Number.isFinite(value)) return 'invalid';
    if (typeof value !== 'number') return escapeHtml(value ?? '—');
    const u = String(unit || '').toLowerCase();
    let numStr;
    if (value === 0) {
        numStr = '0';
    } else if (Math.abs(value) < 1e-3) {
        numStr = value.toExponential(2);
    } else if (u === 'b' || u === 'bytes' || u === 'count' || u === 'steps' || u === 'vgprs' || u === 'waves' || u === 'fps') {
        numStr = Math.round(value).toLocaleString('en-US');
    } else if (Math.abs(value) >= 100) {
        numStr = value.toFixed(1);
    } else if (u === 'x' || u === 'ratio') {
        numStr = value.toFixed(2);
    } else {
        numStr = value.toFixed(3);
    }
    return escapeHtml(unit ? `${numStr} ${unit}` : numStr);
}

function renderSlmPlacements(track1) {
    const details = track1 && track1.details;
    const placements = details && Array.isArray(details.slm_placements) ? details.slm_placements : [];
    if (placements.length === 0) return '';

    const rawPre = findMetric([track1], 1, 'slm_pre_alias_bytes')?.value;
    const rawPost = findMetric([track1], 1, 'slm_post_alias_bytes')?.value;
    const postValid = isFinNum(rawPost) && rawPost >= 0;

    const maxEnd = placements.reduce((acc, p) => {
        const safeOff = isFinNum(p?.offset) && p.offset >= 0 ? p.offset : 0;
        const safeSz = isFinNum(p?.bytes) && p.bytes >= 0 ? p.bytes : 0;
        const end = safeOff + safeSz;
        return Number.isFinite(end) && end > acc ? end : acc;
    }, 0);
    const capacity = Math.max(
        1,
        postValid ? rawPost : 0,
        Number.isFinite(maxEnd) ? maxEnd : 0,
    );
    const rawOverlaps = details.slm_overlap_violations;
    const hasValidOverlaps = Number.isInteger(rawOverlaps) && rawOverlaps >= 0;
    const overlapsLabel = hasValidOverlaps ? `${rawOverlaps} overlap violations` : 'invalid overlap violations';
    const overlapsPass = hasValidOverlaps && rawOverlaps === 0;
    const savingsPct = formatSavedPct(rawPre, rawPost);

    const rows = placements.map((p, idx) => {
        const offset = isFinNum(p?.offset) && p.offset >= 0 ? p.offset : 0;
        const bytes = isFinNum(p?.bytes) && p.bytes >= 0 ? p.bytes : 0;
        const leftPct = capacity > 0 ? Math.min(100, Math.max(0, (offset / capacity) * 100)) : 0;
        const rawWidth = capacity > 0 ? (bytes / capacity) * 100 : 0;
        const widthPct = Math.max(0, Math.min(100 - leftPct, bytes > 0 ? Math.max(1.5, rawWidth) : 0));
        const color = SLM_COLORS[idx % SLM_COLORS.length];
        return `
            <div class="nsb-slm-row">
                <span class="nsb-slm-name" title="${escapeHtml(p?.name)}">${escapeHtml(p?.name)}</span>
                <div class="nsb-slm-track" aria-label="${escapeHtml(p?.name)} offset ${offset} bytes size ${bytes} bytes">
                    <div class="nsb-slm-bar" style="left:${leftPct.toFixed(2)}%;width:${widthPct.toFixed(2)}%;background:${color};"></div>
                </div>
                <span class="nsb-slm-meta">@${offset.toLocaleString('en-US')} · ${bytes.toLocaleString('en-US')} B</span>
            </div>
        `;
    }).join('');

    return `
        <div class="nsb-slm">
            <div class="nsb-slm-head">
                <strong>SLM Allocation Aliasing (${escapeHtml(placements.length)} buffers · scale 0–${capacity.toLocaleString('en-US')} B)</strong>
                <span class="nsb-pill ${overlapsPass ? 'nsb-pill-pass' : 'nsb-pill-fail'}">
                    ${escapeHtml(overlapsLabel)}${savingsPct !== null ? ` · ${savingsPct}% saved` : ''}
                </span>
            </div>
            ${rows}
        </div>
    `;
}

export function renderNeuroSymbolicBenchmarks(rootEl, data) {
    if (!rootEl) return '';
    ensureStyles();

    if (!data || typeof data !== 'object' || !Array.isArray(data.tracks)) {
        const errHtml = '<div class="nsb-callout"><div class="nsb-callout-title">Invalid Neuro-Symbolic telemetry format</div><p>Expected <code>synth.neuro-symbolic-tracks/v1</code> JSON with a <code>tracks</code> array.</p></div>';
        rootEl.innerHTML = errHtml;
        return errHtml;
    }

    const tracks = data.tracks;
    const passedCount = tracks.filter(trackPassed).length;
    const totalUs = isFinNum(data.total_duration_us) ? data.total_duration_us : NaN;
    const overallPass = data.passed === true && passedCount === tracks.length;

    const slmPre = findMetric(tracks, 1, 'slm_pre_alias_bytes')?.value;
    const slmPost = findMetric(tracks, 1, 'slm_post_alias_bytes')?.value;
    const slmPostValid = isFinNum(slmPost) && slmPost >= 0;
    const slmSavedPct = formatSavedPct(slmPre, slmPost);
    const slmRangeText = (isFinNum(slmPre) && slmPre >= 0 && slmPostValid)
        ? `${Math.round(slmPre).toLocaleString('en-US')} → ${Math.round(slmPost).toLocaleString('en-US')} B`
        : '—';
    const tdrCap = findMetric(tracks, 1, 'max_raymarch_steps')?.value;
    const rungsUs = findMetric(tracks, 3, 'rungs_1_to_3_mean_latency')?.value;
    const rungsNs = isFinNum(rungsUs) && rungsUs >= 0 ? rungsUs * 1000 : NaN;
    const compRatio = findMetric(tracks, 3, 'q42_token_compression_ratio')?.value;
    const int4Spd = findMetric(tracks, 4, 'int4_fused_speedup')?.value;
    const int8Spd = findMetric(tracks, 4, 'int8_fused_speedup')?.value;
    const int4TokS = findMetric(tracks, 4, 'int4_fused_cpu_tok_s_equiv')?.value;
    const jReduction = findMetric(tracks, 4, 'modeled_j_per_tok_reduction')?.value;
    const psoHitches = findMetric(tracks, 5, 'tier1_2_pso_hitches')?.value;
    const t1VgprsChk = findMetric(tracks, 1, 'vgprs_checkpointed')?.value;
    const t1WavesChk = findMetric(tracks, 1, 'waves_per_simd_checkpointed')?.value;
    const t1SubParts = [slmSavedPct !== null ? `${slmSavedPct}% saved` : '—'];
    if (isFinNum(t1VgprsChk) && t1VgprsChk >= 0) {
        const wavesLabel = isFinNum(t1WavesChk) && t1WavesChk >= 0 ? `${Math.round(t1WavesChk)}w` : '—';
        t1SubParts.push(`${Math.round(t1VgprsChk)} VGPRs / ${wavesLabel}`);
    } else if (isFinNum(t1WavesChk) && t1WavesChk >= 0) {
        t1SubParts.push(`${Math.round(t1WavesChk)}w`);
    }

    const prov = (data.provenance && typeof data.provenance === 'object') ? data.provenance : {};
    const etalonEv = (prov.separate_etalon_unit_evidence && typeof prov.separate_etalon_unit_evidence === 'object')
        ? prov.separate_etalon_unit_evidence
        : null;

    const kpiHtml = `
        <div class="nsb-kpi-grid">
            <div class="nsb-kpi">
                <div class="nsb-kpi-label">Suite Status</div>
                <div class="nsb-kpi-val" style="color:${overallPass ? '#34d399' : '#fb7185'};">${passedCount}/${tracks.length} ${overallPass ? 'PASS' : 'FAIL'}</div>
                <div class="nsb-kpi-sub">${escapeHtml(data.schema || 'unknown schema')}</div>
            </div>
            <div class="nsb-kpi">
                <div class="nsb-kpi-label">Total Duration</div>
                <div class="nsb-kpi-val" style="color:#f8fafc;">${escapeHtml(formatDuration(totalUs))}</div>
                <div class="nsb-kpi-sub">All ${tracks.length} standalone tracks (${escapeHtml(prov.build_profile || 'measured')})</div>
            </div>
            <div class="nsb-kpi">
                <div class="nsb-kpi-label">Track 1 SLM Aliasing</div>
                <div class="nsb-kpi-val" style="color:#c4b5fd;font-size:1.05rem;">${slmRangeText}</div>
                <div class="nsb-kpi-sub">${escapeHtml(t1SubParts.join(' · '))}</div>
            </div>
            <div class="nsb-kpi">
                <div class="nsb-kpi-label">Track 3 RLVR Check</div>
                <div class="nsb-kpi-val" style="color:#67e8f9;">${isFinNum(rungsNs) ? `${Math.round(rungsNs).toLocaleString('en-US')} ns` : '—'}</div>
                <div class="nsb-kpi-sub">Rungs 1–3 mean/iter${isFinNum(compRatio) && compRatio >= 0 ? ` · ${compRatio.toFixed(1)}× tok comp.` : ''}</div>
            </div>
            <div class="nsb-kpi">
                <div class="nsb-kpi-label">Track 4 Fused INT4 / INT8</div>
                <div class="nsb-kpi-val" style="color:#fcd34d;">${isFinNum(int4Spd) && int4Spd >= 0 && isFinNum(int8Spd) && int8Spd >= 0 ? `${int4Spd.toFixed(2)}× / ${int8Spd.toFixed(2)}×` : '—'}</div>
                <div class="nsb-kpi-sub">${isFinNum(int4TokS) && int4TokS >= 0 ? `${int4TokS.toFixed(2)} tok/s eq` : '—'}${isFinNum(jReduction) && jReduction >= 0 ? ` · ${jReduction.toFixed(1)}× J/tok` : ''}</div>
            </div>
            <div class="nsb-kpi">
                <div class="nsb-kpi-label">TDR Cap / PSO Hitches</div>
                <div class="nsb-kpi-val" style="color:#6ee7b7;">${isFinNum(tdrCap) && tdrCap >= 0 ? `${Math.round(tdrCap)}u` : '—'} · ${isFinNum(psoHitches) && psoHitches >= 0 ? Math.round(psoHitches) : '—'}</div>
                <div class="nsb-kpi-sub">Track 1 raymarch cap · Track 5 hitches</div>
            </div>
        </div>
    `;

    const tracksHtml = tracks.map((track) => {
        const id = Number.isInteger(track?.track_id) ? track.track_id : 0;
        const accent = TRACK_ACCENTS[id] || TRACK_ACCENTS[1];
        const ok = trackPassed(track);
        const wps = Array.isArray(track?.owning_wps) ? track.owning_wps : [];
        const metrics = Array.isArray(track?.metrics) ? track.metrics : [];
        const notes = Array.isArray(track?.notes) ? track.notes : [];

        const metricRows = metrics.map((m) => `
            <tr>
                <td class="mono" style="color:#e2e8f0;">${escapeHtml(m?.name)}</td>
                <td class="mono" style="color:${accent.text};font-weight:600;">${formatMetricValue(m?.value, m?.unit)}</td>
                <td class="mono" style="color:#94a3b8;">${escapeHtml(m?.threshold ?? '—')}</td>
                <td><span class="nsb-pill ${m?.passed === true ? 'nsb-pill-pass' : 'nsb-pill-fail'}">${m?.passed === true ? 'PASS' : 'FAIL'}</span></td>
            </tr>
        `).join('');

        const notesHtml = notes.length
            ? `<ul class="nsb-notes">${notes.map((n) => `<li>${escapeHtml(n)}</li>`).join('')}</ul>`
            : '';

        const slmHtml = id === 1 ? renderSlmPlacements(track) : '';

        return `
            <article class="nsb-card" style="border-color:${accent.border};">
                <div class="nsb-card-head">
                    <div class="nsb-card-title">
                        <span class="nsb-pill" style="background:${accent.bg};color:${accent.text};border:1px solid ${accent.border};">Track ${escapeHtml(id)}</span>
                        <span>${escapeHtml(track?.name || `Track ${id}`)}</span>
                        ${wps.map((wp) => `<span class="nsb-wp">${escapeHtml(wp)}</span>`).join('')}
                    </div>
                    <div style="display:flex;align-items:center;gap:0.65rem;">
                        <span class="nsb-dur">${escapeHtml(formatDuration(isFinNum(track?.duration_us) ? track.duration_us : NaN))}</span>
                        <span class="nsb-pill ${ok ? 'nsb-pill-pass' : 'nsb-pill-fail'}">${ok ? 'PASS' : 'FAIL'}</span>
                    </div>
                </div>
                <div class="nsb-table-wrap">
                    <table class="nsb-table">
                        <thead>
                            <tr>
                                <th>Metric</th>
                                <th>Measured</th>
                                <th>Threshold</th>
                                <th>Status</th>
                            </tr>
                        </thead>
                        <tbody>${metricRows}</tbody>
                    </table>
                </div>
                ${slmHtml}
                ${notesHtml}
            </article>
        `;
    }).join('');

    const etalonCalloutHtml = etalonEv ? `
        <section class="nsb-callout" aria-label="Separate etalon-wgsl-forge unit-test evidence">
            <div class="nsb-callout-title">
                <span>Separate Unit-Test Evidence: <code>etalon-wgsl-forge</code></span>
                <span class="nsb-pill nsb-pill-fail" style="color:#fde68a;border-color:rgba(251,191,36,0.45);background:rgba(251,191,36,0.12);">called_by_synth_audit: ${escapeHtml(String(etalonEv.called_by_synth_audit === true))}</span>
            </div>
            <p>
                <code>etalon-wgsl-forge</code> is <strong>NOT</strong> called by <code>synth-audit</code>. Track 1 above executes its own standalone model inside <code>synth-audit</code>. Separately, the Rust unit test <code>${escapeHtml(etalonEv.test)}</code> verifies the Etalon checkpointing planner:
            </p>
            <p class="mono" style="font-size:0.78rem;color:#fef3c7;">
                VGPRs: ${escapeHtml(etalonEv.unchk_vgprs)} → ${escapeHtml(etalonEv.chk_vgprs)} ·
                Occupancy: ${escapeHtml(etalonEv.unchk_waves)} → ${escapeHtml(etalonEv.chk_waves)} waves/SIMD ·
                Spills: ${escapeHtml(String(etalonEv.spills))} ·
                FD parity: ${escapeHtml(etalonEv.fd_parity)}
            </p>
        </section>
    ` : '';

    const synthCmd = prov.command || 'cargo run -p synth-audit -- neuro-symbolic --json';
    const etalonCmd = etalonEv?.command || 'cargo test -p etalon-wgsl-forge rdna_checkpoint_plan_achieves_target_vgpr_and_wave_occupancy -- --nocapture';

    const reproHtml = `
        <section class="nsb-repro" aria-label="Reproduce Neuro-Symbolic Benchmarks">
            <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:0.5rem;">
                <strong style="font-size:0.86rem;color:#f8fafc;">Reproduce Telemetry</strong>
                <span style="font-size:0.7rem;font-family:'JetBrains Mono',ui-monospace,monospace;color:#94a3b8;">
                    v${escapeHtml(prov.engine_version || '0.0.41')} · branch ${escapeHtml(prov.branch || '0.0.41.8')}${prov.captured_at ? ` · captured ${escapeHtml(prov.captured_at)}` : ''}
                </span>
            </div>
            <div class="nsb-cmd-row">
                <code class="nsb-cmd-code">${escapeHtml(synthCmd)}</code>
                <button type="button" class="nsb-copy-btn" data-copy-cmd="${escapeHtml(synthCmd)}">Copy</button>
            </div>
            ${etalonEv ? `
            <div class="nsb-cmd-row">
                <code class="nsb-cmd-code">${escapeHtml(etalonCmd)}</code>
                <button type="button" class="nsb-copy-btn" data-copy-cmd="${escapeHtml(etalonCmd)}">Copy</button>
            </div>` : ''}
            ${prov.note ? `<div style="font-size:0.72rem;color:#94a3b8;">${escapeHtml(prov.note)}</div>` : ''}
        </section>
    `;

    const html = `<div class="nsb-wrap">${kpiHtml}<div class="nsb-tracks">${tracksHtml}</div>${etalonCalloutHtml}${reproHtml}</div>`;
    rootEl.innerHTML = html;

    if (typeof rootEl.querySelectorAll === 'function') {
        rootEl.querySelectorAll('[data-copy-cmd]').forEach((btn) => {
            btn.addEventListener('click', async () => {
                const cmd = btn.getAttribute('data-copy-cmd') || '';
                try {
                    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
                        await navigator.clipboard.writeText(cmd);
                        const prev = btn.textContent;
                        btn.textContent = 'Copied';
                        setTimeout(() => { btn.textContent = prev; }, 1400);
                    }
                } catch {
                    btn.textContent = 'Copy failed';
                }
            });
        });
    }

    return html;
}

export async function loadNeuroSymbolicBenchmarks(rootEl, jsonPath = './neuro_symbolic_benchmark_results.json') {
    if (!rootEl) return null;
    ensureStyles();
    rootEl.innerHTML = '<div style="font-family:\'JetBrains Mono\',ui-monospace,monospace;font-size:0.82rem;color:#94a3b8;padding:0.75rem 0;">Loading Neuro-Symbolic 5-track telemetry…</div>';
    try {
        const res = await fetch(jsonPath);
        if (!res.ok) throw new Error(`${jsonPath} → HTTP ${res.status}`);
        const data = await res.json();
        renderNeuroSymbolicBenchmarks(rootEl, data);
        return data;
    } catch (err) {
        rootEl.innerHTML = `<div class="nsb-callout"><div class="nsb-callout-title">Failed to load Neuro-Symbolic telemetry</div><p>${escapeHtml(err?.message || String(err))}</p></div>`;
        return null;
    }
}
