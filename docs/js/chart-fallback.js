/* Offline Canvas 2D fallback for Chart.js v4 (bar & line charts).
 * Installed strictly when window.Chart is undefined (e.g. CDN blocked/offline).
 * Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
 */
(function (global) {
    'use strict';

    if (typeof global === 'undefined' || typeof global.Chart !== 'undefined') {
        return;
    }

    var DEFAULT_PALETTE = [
        { stroke: 'rgba(52, 211, 153, 1)', fill: 'rgba(52, 211, 153, 0.35)' },
        { stroke: 'rgba(59, 130, 246, 1)', fill: 'rgba(59, 130, 246, 0.32)' },
        { stroke: 'rgba(167, 139, 250, 1)', fill: 'rgba(167, 139, 250, 0.32)' },
        { stroke: 'rgba(251, 191, 36, 1)', fill: 'rgba(251, 191, 36, 0.32)' },
        { stroke: 'rgba(34, 211, 238, 1)', fill: 'rgba(34, 211, 238, 0.32)' },
        { stroke: 'rgba(251, 113, 133, 1)', fill: 'rgba(251, 113, 133, 0.32)' }
    ];

    function pickColor(val, idx, fallback) {
        if (Array.isArray(val)) {
            return val[idx % Math.max(val.length, 1)] || fallback;
        }
        return (typeof val === 'string' && val.trim()) ? val : fallback;
    }

    function formatTick(val) {
        if (!Number.isFinite(val)) return '0';
        var abs = Math.abs(val);
        if (abs === 0) return '0';
        if (abs >= 1e6) return (val / 1e6).toFixed(1) + 'M';
        if (abs >= 1e3) return (val / 1e3).toFixed(abs >= 1e4 ? 0 : 1) + 'k';
        if (abs >= 100) return val.toFixed(0);
        if (abs >= 1) return Number.isInteger(val) ? String(val) : val.toFixed(1);
        if (abs >= 0.01) return val.toFixed(2);
        return val.toExponential(1);
    }

    function truncateLabel(text, maxChars) {
        var str = String(text == null ? '' : text);
        if (str.length <= maxChars) return str;
        return str.slice(0, Math.max(1, maxChars - 1)) + '…';
    }

    function resolveCanvas(canvasOrCtx) {
        if (!canvasOrCtx) return { canvas: null, ctx: null };
        if (typeof canvasOrCtx.getContext === 'function') {
            return { canvas: canvasOrCtx, ctx: canvasOrCtx.getContext('2d') };
        }
        if (canvasOrCtx.canvas && typeof canvasOrCtx.fillRect === 'function') {
            return { canvas: canvasOrCtx.canvas, ctx: canvasOrCtx };
        }
        return { canvas: null, ctx: null };
    }

    function niceScale(minRaw, maxRaw) {
        var minVal = Number.isFinite(minRaw) ? minRaw : 0;
        var maxVal = Number.isFinite(maxRaw) ? maxRaw : 0;
        if (minVal > 0) minVal = 0;
        if (maxVal < 0) maxVal = 0;
        if (minVal === maxVal) {
            return { min: 0, max: 1, step: 0.25, ticks: 4 };
        }
        var span = maxVal - minVal;
        var roughStep = span / 4;
        var mag = Math.pow(10, Math.floor(Math.log10(Math.max(roughStep, 1e-12))));
        var norm = roughStep / mag;
        var niceNorm = norm <= 1 ? 1 : (norm <= 2 ? 2 : (norm <= 5 ? 5 : 10));
        var step = niceNorm * mag;
        var min = Math.floor(minVal / step) * step;
        var max = Math.ceil(maxVal / step) * step;
        var ticks = Math.max(1, Math.round((max - min) / step));
        return { min: min, max: max, step: step, ticks: ticks };
    }

    function FallbackChart(canvasOrCtx, config) {
        var resolved = resolveCanvas(canvasOrCtx);
        this.canvas = resolved.canvas;
        this.ctx = resolved.ctx;
        var cfg = config && typeof config === 'object' ? config : {};
        this.type = cfg.type || 'bar';
        this.data = cfg.data && typeof cfg.data === 'object' ? cfg.data : { labels: [], datasets: [] };
        if (!Array.isArray(this.data.labels)) this.data.labels = [];
        if (!Array.isArray(this.data.datasets)) this.data.datasets = [];
        this.options = cfg.options && typeof cfg.options === 'object' ? cfg.options : {};
        this._destroyed = false;

        if (this.canvas) {
            if (this.canvas.__qualiaFallbackChart && this.canvas.__qualiaFallbackChart !== this) {
                this.canvas.__qualiaFallbackChart.destroy();
            }
            this.canvas.__qualiaFallbackChart = this;
        }

        this.update();
    }

    FallbackChart.prototype.update = function update() {
        if (this._destroyed || !this.canvas || !this.ctx) return;

        var canvas = this.canvas;
        var ctx = this.ctx;
        var dpr = (typeof global.devicePixelRatio === 'number' && global.devicePixelRatio > 0)
            ? Math.min(global.devicePixelRatio, 3)
            : 1;

        var rect = (typeof canvas.getBoundingClientRect === 'function')
            ? canvas.getBoundingClientRect()
            : { width: 0, height: 0 };
        var cssWidth = rect.width || canvas.clientWidth || parseInt(canvas.getAttribute && canvas.getAttribute('width'), 10) || 480;
        var cssHeight = rect.height || canvas.clientHeight || parseInt(canvas.getAttribute && canvas.getAttribute('height'), 10) || 240;
        if (cssWidth < 120) cssWidth = 480;
        if (cssHeight < 100) cssHeight = 220;

        var pxWidth = Math.round(cssWidth * dpr);
        var pxHeight = Math.round(cssHeight * dpr);
        if (canvas.width !== pxWidth) canvas.width = pxWidth;
        if (canvas.height !== pxHeight) canvas.height = pxHeight;

        ctx.save();
        if (typeof ctx.setTransform === 'function') {
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        }
        ctx.clearRect(0, 0, cssWidth, cssHeight);

        var scales = (this.options && this.options.scales) || {};
        var plugins = (this.options && this.options.plugins) || {};
        var tickColorX = (scales.x && scales.x.ticks && scales.x.ticks.color) || 'rgba(226, 232, 240, 0.65)';
        var tickColorY = (scales.y && scales.y.ticks && scales.y.ticks.color) || 'rgba(226, 232, 240, 0.65)';
        var gridColor = (scales.y && scales.y.grid && scales.y.grid.color) || 'rgba(255, 255, 255, 0.08)';
        var legendColor = (plugins.legend && plugins.legend.labels && plugins.legend.labels.color) || 'rgba(226, 232, 240, 0.85)';

        var datasets = Array.isArray(this.data.datasets) ? this.data.datasets : [];
        var labels = Array.isArray(this.data.labels) ? this.data.labels : [];

        var showLegend = !(plugins.legend && plugins.legend.display === false) && datasets.some(function (ds) {
            return ds && ds.label;
        });
        var padTop = showLegend ? 32 : 16;
        var padRight = 16;
        var padBottom = 38;
        var padLeft = 56;
        var plotW = Math.max(20, cssWidth - padLeft - padRight);
        var plotH = Math.max(20, cssHeight - padTop - padBottom);

        ctx.font = '11px Inter, system-ui, sans-serif';

        // Legend row
        if (showLegend) {
            var lx = padLeft;
            var ly = 16;
            datasets.forEach(function (ds, di) {
                if (!ds || !ds.label) return;
                var pal = DEFAULT_PALETTE[di % DEFAULT_PALETTE.length];
                var swatch = pickColor(ds.borderColor, 0, pickColor(ds.backgroundColor, 0, pal.stroke));
                var text = truncateLabel(ds.label, 28);
                var textW = typeof ctx.measureText === 'function' ? ctx.measureText(text).width : text.length * 6;
                if (lx + 18 + textW > cssWidth - 10 && lx > padLeft) {
                    lx = padLeft;
                    ly += 14;
                }
                ctx.fillStyle = swatch;
                ctx.fillRect(lx, ly - 8, 10, 10);
                ctx.fillStyle = legendColor;
                ctx.textAlign = 'left';
                ctx.textBaseline = 'middle';
                ctx.fillText(text, lx + 14, ly - 3);
                lx += 24 + textW;
            });
        }

        // Gather numeric bounds safely
        var maxPoints = labels.length;
        var minVal = Infinity;
        var maxVal = -Infinity;
        var hasFiniteData = false;

        datasets.forEach(function (ds) {
            var arr = ds && Array.isArray(ds.data) ? ds.data : [];
            if (arr.length > maxPoints) maxPoints = arr.length;
            arr.forEach(function (raw) {
                var v = typeof raw === 'number' ? raw : Number(raw);
                if (raw !== null && raw !== undefined && Number.isFinite(v)) {
                    hasFiniteData = true;
                    if (v < minVal) minVal = v;
                    if (v > maxVal) maxVal = v;
                }
            });
        });

        var scale = hasFiniteData ? niceScale(minVal, maxVal) : { min: 0, max: 1, step: 0.25, ticks: 4 };
        var range = scale.max - scale.min;
        if (!Number.isFinite(range) || range <= 0) range = 1;

        var yFor = function (v) {
            return padTop + plotH - ((v - scale.min) / range) * plotH;
        };

        // Horizontal gridlines & Y ticks
        ctx.lineWidth = 1;
        ctx.textAlign = 'right';
        ctx.textBaseline = 'middle';
        ctx.font = '10px "JetBrains Mono", ui-monospace, monospace';
        for (var t = 0; t <= scale.ticks; t++) {
            var tv = scale.min + t * scale.step;
            var ty = yFor(tv);
            ctx.strokeStyle = gridColor;
            ctx.beginPath();
            ctx.moveTo(padLeft, ty);
            ctx.lineTo(padLeft + plotW, ty);
            ctx.stroke();

            ctx.fillStyle = tickColorY;
            ctx.fillText(formatTick(tv), padLeft - 8, ty);
        }

        // Axes
        ctx.strokeStyle = 'rgba(148, 163, 184, 0.28)';
        ctx.beginPath();
        ctx.moveTo(padLeft, padTop);
        ctx.lineTo(padLeft, padTop + plotH);
        ctx.lineTo(padLeft + plotW, padTop + plotH);
        ctx.stroke();

        // Empty or all-zero state notice (still keeps axes clean, never NaN)
        var allZero = !hasFiniteData || (minVal >= 0 && maxVal <= 0);
        if (maxPoints === 0 || allZero) {
            ctx.fillStyle = 'rgba(148, 163, 184, 0.65)';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            ctx.font = '11px Inter, system-ui, sans-serif';
            ctx.fillText(
                maxPoints === 0 ? 'Awaiting measurement (offline Chart fallback)' : 'No non-zero samples yet',
                padLeft + plotW / 2,
                padTop + plotH / 2
            );
            ctx.restore();
            return;
        }

        // Draw series
        var zeroY = yFor(0);
        if (this.type === 'line') {
            datasets.forEach(function (ds, di) {
                var arr = ds && Array.isArray(ds.data) ? ds.data : [];
                if (arr.length === 0) return;
                var pal = DEFAULT_PALETTE[di % DEFAULT_PALETTE.length];
                var stroke = pickColor(ds.borderColor, 0, pal.stroke);
                var fill = pickColor(ds.backgroundColor, 0, pal.fill);
                var pts = [];
                for (var i = 0; i < arr.length; i++) {
                    var raw = arr[i];
                    var v = typeof raw === 'number' ? raw : Number(raw);
                    if (raw === null || raw === undefined || !Number.isFinite(v)) continue;
                    var x = maxPoints === 1 ? padLeft + plotW / 2 : padLeft + (i / (maxPoints - 1)) * plotW;
                    pts.push({ x: x, y: yFor(v) });
                }
                if (pts.length === 0) return;

                if (ds.fill && pts.length > 1) {
                    ctx.beginPath();
                    ctx.moveTo(pts[0].x, zeroY);
                    pts.forEach(function (p) { ctx.lineTo(p.x, p.y); });
                    ctx.lineTo(pts[pts.length - 1].x, zeroY);
                    ctx.closePath();
                    ctx.fillStyle = fill;
                    ctx.fill();
                }

                ctx.beginPath();
                ctx.moveTo(pts[0].x, pts[0].y);
                for (var j = 1; j < pts.length; j++) {
                    ctx.lineTo(pts[j].x, pts[j].y);
                }
                ctx.strokeStyle = stroke;
                ctx.lineWidth = 2;
                ctx.stroke();

                pts.forEach(function (p) {
                    ctx.beginPath();
                    ctx.arc(p.x, p.y, 3, 0, Math.PI * 2);
                    ctx.fillStyle = stroke;
                    ctx.fill();
                });
            });
        } else {
            // Grouped bar chart
            var dsCount = Math.max(1, datasets.length);
            var groupW = plotW / maxPoints;
            var groupPad = Math.min(12, groupW * 0.22);
            var innerW = Math.max(4, groupW - groupPad);
            var barW = Math.max(2, innerW / dsCount - (dsCount > 1 ? 2 : 0));

            datasets.forEach(function (ds, di) {
                var arr = ds && Array.isArray(ds.data) ? ds.data : [];
                var pal = DEFAULT_PALETTE[di % DEFAULT_PALETTE.length];
                for (var i = 0; i < arr.length; i++) {
                    var raw = arr[i];
                    var v = typeof raw === 'number' ? raw : Number(raw);
                    if (raw === null || raw === undefined || !Number.isFinite(v)) continue;
                    var x = padLeft + i * groupW + groupPad / 2 + di * (innerW / dsCount);
                    var y = yFor(v);
                    var top = Math.min(y, zeroY);
                    var h = Math.abs(zeroY - y);
                    ctx.fillStyle = pickColor(ds.backgroundColor, i, pal.fill);
                    ctx.strokeStyle = pickColor(ds.borderColor, i, pal.stroke);
                    ctx.lineWidth = Number.isFinite(ds.borderWidth) ? ds.borderWidth : 1;
                    ctx.fillRect(x, top, barW, h);
                    if (h > 0.5 && ctx.lineWidth > 0) {
                        ctx.strokeRect(x, top, barW, h);
                    }
                }
            });
        }

        // X-axis tick labels
        var labelStep = Math.max(1, Math.ceil(maxPoints / 8));
        var maxLabelChars = Math.max(6, Math.floor((plotW / Math.min(maxPoints, 8)) / 6.5));
        ctx.fillStyle = tickColorX;
        ctx.textAlign = 'center';
        ctx.textBaseline = 'top';
        ctx.font = '10px Inter, system-ui, sans-serif';
        for (var k = 0; k < labels.length; k += labelStep) {
            var lxPos;
            if (this.type === 'line') {
                lxPos = maxPoints === 1 ? padLeft + plotW / 2 : padLeft + (k / (maxPoints - 1)) * plotW;
            } else {
                lxPos = padLeft + (k + 0.5) * (plotW / maxPoints);
            }
            ctx.fillText(truncateLabel(labels[k], maxLabelChars), lxPos, padTop + plotH + 8);
        }

        // Subtle offline indicator in bottom-right corner
        ctx.fillStyle = 'rgba(148, 163, 184, 0.38)';
        ctx.textAlign = 'right';
        ctx.textBaseline = 'bottom';
        ctx.font = '9px "JetBrains Mono", ui-monospace, monospace';
        ctx.fillText('canvas2d fallback', cssWidth - 6, cssHeight - 4);

        ctx.restore();
    };

    FallbackChart.prototype.destroy = function destroy() {
        this._destroyed = true;
        if (this.canvas && this.ctx && typeof this.ctx.clearRect === 'function') {
            this.ctx.clearRect(0, 0, this.canvas.width || 0, this.canvas.height || 0);
        }
        if (this.canvas && this.canvas.__qualiaFallbackChart === this) {
            delete this.canvas.__qualiaFallbackChart;
        }
    };

    FallbackChart.__isFallback = true;
    global.Chart = FallbackChart;
})(typeof window !== 'undefined' ? window : globalThis);
