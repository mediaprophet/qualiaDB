// QualiaDB & Webizen site navigation — 6-pillar mega-menu, Cmd/Ctrl+K palette, and mobile drawer.
// Resolves paths from any docs subdirectory via the script tag location.

const QNAV_CHEVRON_SVG = '<svg class="qnav-chevron" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 6l4 4 4-4"/></svg>';
const QNAV_SEARCH_SVG = '<svg class="qnav-search-icon" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="9" cy="9" r="6"/><path d="M13.5 13.5L17.5 17.5"/></svg>';
const QNAV_MENU_SVG = '<svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M3 5h14M3 10h14M3 15h14"/></svg>';
const QNAV_CLOSE_SVG = '<svg width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M5 5l10 10M15 5L5 15"/></svg>';

let qnavMenuState = null;
let qnavGlobalListenersBound = false;
let qnavPaletteState = {
    open: false,
    items: [],
    quickJump: [],
    selectedIndex: 0,
    lastFocus: null,
};

function escapeHtml(value) {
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

function slugify(value) {
    return String(value ?? 'group')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '') || 'group';
}

function docsRootFromScript() {
    const script = document.querySelector('script[src*="menu-loader.js"]');
    let root = '';
    if (script) {
        const src = script.getAttribute('src') || '';
        root = src.replace(/js\/menu-loader\.js.*$/, '') || '';
    }
    // GitHub Pages serves under /qualiaDB/ — infer when script path is page-relative.
    const pagesBase = window.location.pathname.match(/^(.*\/qualiaDB\/)/);
    if (pagesBase) {
        const base = pagesBase[1];
        if (!root || (!root.startsWith('/') && !root.startsWith('http'))) {
            return base;
        }
    }
    return root;
}

function ensureSiteNavCss() {
    if (document.querySelector('link[data-site-nav], link[href$="css/site-nav.css"]')) return;
    const root = docsRootFromScript();
    const link = document.createElement('link');
    link.rel = 'stylesheet';
    link.href = root + 'css/site-nav.css';
    link.setAttribute('data-site-nav', '1');
    document.head.appendChild(link);
}

function resolveHref(href) {
    const raw = String(href ?? '').trim();
    if (!raw || /[\u0000-\u001f]/.test(raw)) return '#';
    const probe = raw.replace(/[\u0000-\u0020]+/g, '');
    if (!probe || probe.startsWith('//') || raw.startsWith('\\\\') || probe.startsWith('\\') || probe.startsWith('/\\')) return '#';
    if (probe.startsWith('#')) return raw;
    if (/^https?:\/\//i.test(raw)) return raw;
    if (/^[a-z][a-z0-9+.-]*:/i.test(probe)) return '#';
    const root = docsRootFromScript();
    return root + raw;
}

function normalizeIcon(icon) {
    const raw = String(icon ?? '').trim();
    if (!raw || !/^[a-z0-9\- ]+$/i.test(raw)) return '';
    if (raw.includes('fa-')) {
        if (/^(fa-solid|fa-regular|fa-brands|fab|fas)\b/.test(raw)) {
            return raw;
        }
        return `fa-solid ${raw}`;
    }
    return raw;
}

function pageMatchesHref(href) {
    if (!href || href.startsWith('http') || href.startsWith('#')) return false;
    const target = resolveHref(href);
    const hasQueryOrHash = href.includes('?') || href.includes('#');
    try {
        const targetUrl = new URL(target, window.location.href);
        if (hasQueryOrHash) {
            if (
                targetUrl.pathname === window.location.pathname &&
                targetUrl.search === window.location.search &&
                targetUrl.hash === window.location.hash
            ) {
                return true;
            }
            return false;
        }
        if (targetUrl.pathname === window.location.pathname && !window.location.search) return true;
        if (href.endsWith('/') && window.location.pathname.startsWith(targetUrl.pathname)) return true;
    } catch (_) { /* ignore */ }
    if (hasQueryOrHash) return false;
    const leaf = (href.split('/').pop() || href).split('?')[0];
    const path = window.location.pathname;
    if (!leaf) return false;
    return path.endsWith('/' + leaf);
}

function shortcutHint() {
    const plat = navigator.platform || navigator.userAgent || '';
    return /mac|iphone|ipad|ipod/i.test(plat) ? '⌘K' : 'Ctrl K';
}

function injectSkipLink() {
    if (document.querySelector('.qnav-skip-link, .skip-link')) return;
    const target = document.querySelector('main, #main, [role="main"], .max-w-screen-2xl');
    if (!target) return;
    if (!target.id) {
        target.id = 'qnav-main-content';
    }
    if (!target.hasAttribute('tabindex')) {
        target.setAttribute('tabindex', '-1');
    }
    const skip = document.createElement('a');
    skip.className = 'qnav-skip-link';
    skip.href = `#${target.id}`;
    skip.textContent = 'Skip to main content';
    document.body.insertBefore(skip, document.body.firstChild);
}

function groupNavigation(navigation) {
    const grouped = new Map();
    for (const item of navigation) {
        const groupName = item.group || 'Overview';
        if (!grouped.has(groupName)) grouped.set(groupName, []);
        grouped.get(groupName).push(item);
    }
    return grouped;
}

function groupBySection(items) {
    const sections = new Map();
    for (const item of items) {
        const sectionName = item.section || 'Links';
        if (!sections.has(sectionName)) sections.set(sectionName, []);
        sections.get(sectionName).push(item);
    }
    return sections;
}

function renderItemHtml(item, extraClass) {
    const active = pageMatchesHref(item.href);
    const iconCls = normalizeIcon(item.icon);
    const iconHtml = iconCls
        ? `<i class="${escapeHtml(iconCls)}" aria-hidden="true"></i>`
        : '<span aria-hidden="true">·</span>';
    const dot = item.highlight ? '<span class="qnav-item-dot" aria-hidden="true"></span>' : '';
    const desc = item.desc
        ? `<span class="qnav-item-desc">${escapeHtml(item.desc)}</span>`
        : '';
    const cls = [
        'qnav-item',
        item.highlight ? 'qnav-item--highlight' : '',
        active ? 'nav-active' : '',
        extraClass || '',
    ].filter(Boolean).join(' ');
    const currentAttr = active ? ' aria-current="page"' : '';
    return `<a href="${escapeHtml(resolveHref(item.href))}" class="${cls}"${currentAttr}>` +
        `<span class="qnav-item-icon">${iconHtml}</span>` +
        `<span class="qnav-item-body">` +
        `<span class="qnav-item-label-row"><span class="qnav-item-label">${escapeHtml(item.label)}</span>${dot}</span>` +
        desc +
        `</span></a>`;
}

async function loadMenu() {
    ensureSiteNavCss();
    const root = docsRootFromScript();
    try {
        const response = await fetch(root + 'menu.json');
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        renderMenu(await response.json());
    } catch (error) {
        console.error('Failed to load menu:', error);
        renderFallbackMenu();
    }
}

function renderMenu(menu) {
    const items = Array.isArray(menu?.navigation) ? menu.navigation : [];
    qnavMenuState = menu;
    qnavPaletteState.items = items;
    qnavPaletteState.quickJump = Array.isArray(menu?.quickJump) ? menu.quickJump : [];

    injectSkipLink();

    const navHost = document.getElementById('dynamic-nav') || findLegacyNavHost();
    if (!navHost) {
        console.warn('menu-loader: no #dynamic-nav element');
        return;
    }

    const navBar = navHost.closest('nav');
    if (navBar) {
        navBar.classList.add('relative', 'z-50');
        if (getComputedStyle(navBar).position === 'static') {
            navBar.style.position = 'relative';
        }
        if (!navBar.style.zIndex) {
            navBar.style.zIndex = '50';
        }
    }

    navHost.className = 'qnav-host';
    const grouped = groupNavigation(items);
    const kbdLabel = shortcutHint();

    let desktopGroupsHtml = '';
    let activeGroupName = null;

    for (const [groupName, groupItems] of grouped.entries()) {
        const slug = slugify(groupName);
        const panelId = `qnav-panel-${slug}`;
        const hasActive = groupItems.some((item) => pageMatchesHref(item.href));
        if (hasActive && !activeGroupName) activeGroupName = groupName;

        const sections = groupBySection(groupItems);
        const singleSection = sections.size <= 1;
        const sectionsHtml = [...sections.entries()].map(([sectionName, sectionItems]) => `
            <div class="qnav-section">
                <div class="qnav-section-heading">${escapeHtml(sectionName)}</div>
                <div class="qnav-section-list">
                    ${sectionItems.map((item) => renderItemHtml(item)).join('')}
                </div>
            </div>
        `).join('');

        const groupCls = hasActive ? 'nav-group qnav-group qnav-group-active' : 'nav-group qnav-group';
        const panelCls = singleSection ? 'nav-dropdown qnav-panel qnav-panel--narrow' : 'nav-dropdown qnav-panel';
        const gridCls = singleSection ? 'qnav-panel-grid qnav-panel-grid--single' : 'qnav-panel-grid';

        desktopGroupsHtml += `
            <div class="${groupCls}" data-qnav-group="${escapeHtml(slug)}">
                <button type="button" class="qnav-trigger" aria-haspopup="true" aria-expanded="false" aria-controls="${escapeHtml(panelId)}">
                    <span>${escapeHtml(groupName)}</span>
                    ${QNAV_CHEVRON_SVG}
                </button>
                <div id="${escapeHtml(panelId)}" class="${panelCls}" role="region" aria-label="${escapeHtml(groupName)} navigation" data-align="left">
                    <div class="qnav-panel-head">
                        <span class="qnav-panel-title">${escapeHtml(groupName)}</span>
                        <span class="qnav-panel-meta">${groupItems.length} pages</span>
                    </div>
                    <div class="${gridCls}">${sectionsHtml}</div>
                </div>
            </div>`;
    }

    navHost.innerHTML = `
        <div id="desktop-nav" class="qnav-desktop" aria-label="Primary site sections">
            ${desktopGroupsHtml}
        </div>
        <div class="qnav-actions">
            <button type="button" id="qnav-search-trigger" class="qnav-search-btn" aria-haspopup="dialog" aria-controls="qcmd-modal" aria-label="Search documentation (${escapeHtml(kbdLabel)})">
                ${QNAV_SEARCH_SVG}
                <span class="qnav-search-label">Search…</span>
                <span class="qnav-kbd">${escapeHtml(kbdLabel)}</span>
            </button>
            <button type="button" id="mobile-menu-btn" class="qnav-mobile-btn" aria-label="Open site menu" aria-expanded="false" aria-controls="mobile-nav">
                ${QNAV_MENU_SVG}
            </button>
        </div>
    `;

    let mobileNav = document.getElementById('mobile-nav');
    if (!mobileNav) {
        mobileNav = document.createElement('div');
        mobileNav.id = 'mobile-nav';
        (navBar || document.body).appendChild(mobileNav);
    }

    const defaultOpenGroup = activeGroupName || grouped.keys().next().value || '';
    const mobileGroupsHtml = [...grouped.entries()].map(([groupName, groupItems]) => {
        const isExpanded = groupName === defaultOpenGroup;
        const sections = groupBySection(groupItems);
        const sectionMarkup = [...sections.entries()].map(([sectionName, sectionItems]) => `
            <div class="qnav-mobile-section-label">${escapeHtml(sectionName)}</div>
            ${sectionItems.map((item) => renderItemHtml(item)).join('')}
        `).join('');
        const contentId = `qnav-mob-${slugify(groupName)}`;
        return `
            <div class="mobile-dropdown qnav-mobile-group">
                <button type="button" class="mobile-dropdown-btn qnav-mobile-trigger" aria-expanded="${isExpanded ? 'true' : 'false'}" aria-controls="${escapeHtml(contentId)}">
                    <span>${escapeHtml(groupName)}</span>
                    <span class="qnav-mobile-count">${groupItems.length}</span>
                    ${QNAV_CHEVRON_SVG}
                </button>
                <div id="${escapeHtml(contentId)}" class="mobile-dropdown-content qnav-mobile-content${isExpanded ? '' : ' qnav-hidden'}">
                    ${sectionMarkup}
                </div>
            </div>`;
    }).join('');

    mobileNav.className = 'qnav-mobile-drawer qnav-hidden';
    mobileNav.setAttribute('role', 'dialog');
    mobileNav.setAttribute('aria-label', 'Site navigation menu');
    mobileNav.innerHTML = `
        <div class="qnav-mobile-inner">
            <div class="qnav-mobile-head">
                <span class="qnav-mobile-title">Navigate · ${items.length} pages</span>
                <button type="button" id="qnav-mobile-close" class="qnav-mobile-close" aria-label="Close site menu">×</button>
            </div>
            <div class="qnav-mobile-search-wrap">
                ${QNAV_SEARCH_SVG}
                <input type="search" id="qnav-mobile-search" class="qnav-mobile-search" placeholder="Filter all ${items.length} pages…" aria-label="Filter navigation pages" autocomplete="off">
            </div>
            <div id="qnav-mobile-status" class="qnav-mobile-status" role="status" aria-live="polite"></div>
            <div id="qnav-mobile-results" class="qnav-mobile-results qnav-hidden"></div>
            <div id="qnav-mobile-groups">${mobileGroupsHtml}</div>
        </div>
    `;

    ensureCommandPalette(items.length);
    wireDesktopDropdowns();
    wireMobileMenu(items);
    wireSearchTrigger();
    bindGlobalListeners();
    updateBrand(menu);
    updateFooter(menu);
}

function findLegacyNavHost() {
    const selectors = [
        'nav .hidden.md\\:flex',
        'nav .flex.items-center.gap-6.text-sm',
        'nav .flex.items-center.gap-x-1.text-sm',
    ];
    for (const sel of selectors) {
        const el = document.querySelector(sel);
        if (el) {
            el.id = 'dynamic-nav';
            return el;
        }
    }
    return null;
}

function clampPanel(group) {
    const panel = group?.querySelector('.qnav-panel');
    if (!panel) return;

    const pad = 12;
    const vw = window.innerWidth;
    const groupRect = group.getBoundingClientRect();
    const panelWidth = panel.offsetWidth || Math.min(600, vw - pad * 2);

    if (groupRect.left + panelWidth > vw - pad) {
        panel.setAttribute('data-align', 'right');
        const naturalLeft = groupRect.right - panelWidth;
        const shift = naturalLeft < pad ? Math.ceil(pad - naturalLeft) : 0;
        panel.style.setProperty('--qnav-shift', `${shift}px`);
    } else {
        panel.setAttribute('data-align', 'left');
        const shift = groupRect.left < pad ? Math.ceil(pad - groupRect.left) : 0;
        panel.style.setProperty('--qnav-shift', `${shift}px`);
    }
}

function closeAllDesktopGroups(desktop) {
    const root = desktop || document.getElementById('desktop-nav');
    if (!root) return;
    root.querySelectorAll('.nav-group').forEach((g) => {
        g.classList.remove('nav-open');
        const btn = g.querySelector('.qnav-trigger');
        if (btn) btn.setAttribute('aria-expanded', 'false');
    });
}

function openDesktopGroup(desktop, group) {
    if (!desktop || !group) return;
    closeAllDesktopGroups(desktop);
    group.classList.add('nav-open');
    const btn = group.querySelector('.qnav-trigger');
    if (btn) btn.setAttribute('aria-expanded', 'true');
    clampPanel(group);
}

function wireDesktopDropdowns() {
    const desktop = document.getElementById('desktop-nav');
    if (!desktop) return;

    let openTimer = null;
    let closeTimer = null;

    desktop.querySelectorAll('.nav-group').forEach((group) => {
        const btn = group.querySelector('.qnav-trigger');
        if (!btn) return;
        let pointerActive = false;

        group.addEventListener('pointerdown', () => {
            pointerActive = true;
            setTimeout(() => { pointerActive = false; }, 300);
        });

        btn.addEventListener('click', (e) => {
            e.stopPropagation();
            clearTimeout(openTimer);
            clearTimeout(closeTimer);
            const isOpen = group.classList.contains('nav-open');
            closeAllDesktopGroups(desktop);
            if (!isOpen) openDesktopGroup(desktop, group);
        });

        group.addEventListener('mouseenter', () => {
            clearTimeout(closeTimer);
            clearTimeout(openTimer);
            openTimer = setTimeout(() => openDesktopGroup(desktop, group), 70);
        });

        group.addEventListener('mouseleave', () => {
            clearTimeout(openTimer);
            clearTimeout(closeTimer);
            closeTimer = setTimeout(() => {
                group.classList.remove('nav-open');
                btn.setAttribute('aria-expanded', 'false');
            }, 170);
        });

        group.addEventListener('focusin', () => {
            if (pointerActive) return;
            clearTimeout(closeTimer);
            openDesktopGroup(desktop, group);
        });

        group.addEventListener('focusout', (e) => {
            if (!group.contains(e.relatedTarget)) {
                group.classList.remove('nav-open');
                btn.setAttribute('aria-expanded', 'false');
            }
        });
    });
}

function filterItems(items, query) {
    const q = String(query ?? '').trim().toLowerCase();
    if (!q) return items;
    const tokens = q.split(/\s+/).filter(Boolean);
    const scored = [];
    for (const item of items) {
        const label = String(item.label ?? '').toLowerCase();
        const group = String(item.group ?? '').toLowerCase();
        const section = String(item.section ?? '').toLowerCase();
        const desc = String(item.desc ?? '').toLowerCase();
        const href = String(item.href ?? '').toLowerCase();
        const haystack = `${label} ${group} ${section} ${desc} ${href}`;
        if (!tokens.every((tok) => haystack.includes(tok))) continue;
        let score = 0;
        if (label === q) score += 100;
        else if (label.startsWith(q)) score += 60;
        else if (label.includes(q)) score += 35;
        if (group.includes(q)) score += 15;
        if (section.includes(q)) score += 12;
        if (desc.includes(q)) score += 10;
        if (item.highlight) score += 4;
        scored.push({ item, score });
    }
    scored.sort((a, b) => b.score - a.score || a.item.label.localeCompare(b.item.label));
    return scored.map((entry) => entry.item);
}

function setMobileDrawerOpen(open) {
    const btn = document.getElementById('mobile-menu-btn');
    const panel = document.getElementById('mobile-nav');
    if (!btn || !panel) return;
    panel.classList.toggle('qnav-hidden', !open);
    btn.setAttribute('aria-expanded', open ? 'true' : 'false');
    btn.setAttribute('aria-label', open ? 'Close site menu' : 'Open site menu');
    btn.innerHTML = open ? QNAV_CLOSE_SVG : QNAV_MENU_SVG;
    if (open) {
        const searchInput = document.getElementById('qnav-mobile-search');
        if (searchInput) setTimeout(() => searchInput.focus({ preventScroll: true }), 40);
    }
}

function wireMobileMenu(items) {
    const btn = document.getElementById('mobile-menu-btn');
    const panel = document.getElementById('mobile-nav');
    const closeBtn = document.getElementById('qnav-mobile-close');
    const searchInput = document.getElementById('qnav-mobile-search');
    const statusEl = document.getElementById('qnav-mobile-status');
    const resultsEl = document.getElementById('qnav-mobile-results');
    const groupsEl = document.getElementById('qnav-mobile-groups');
    if (!btn || !panel) return;

    btn.addEventListener('click', (e) => {
        e.stopPropagation();
        setMobileDrawerOpen(panel.classList.contains('qnav-hidden'));
    });

    closeBtn?.addEventListener('click', (e) => {
        e.stopPropagation();
        setMobileDrawerOpen(false);
        btn.focus();
    });

    panel.querySelectorAll('.mobile-dropdown-btn').forEach((dropBtn) => {
        dropBtn.addEventListener('click', (e) => {
            e.stopPropagation();
            const content = dropBtn.nextElementSibling;
            const willOpen = content?.classList.contains('qnav-hidden');
            content?.classList.toggle('qnav-hidden', !willOpen);
            dropBtn.setAttribute('aria-expanded', willOpen ? 'true' : 'false');
        });
    });

    panel.addEventListener('click', (e) => {
        if (e.target.closest('a.qnav-item')) {
            setMobileDrawerOpen(false);
        }
    });

    searchInput?.addEventListener('input', () => {
        const q = searchInput.value.trim();
        if (!q) {
            if (statusEl) statusEl.textContent = '';
            resultsEl?.classList.add('qnav-hidden');
            groupsEl?.classList.remove('qnav-hidden');
            return;
        }
        const matches = filterItems(items, q);
        groupsEl?.classList.add('qnav-hidden');
        resultsEl?.classList.remove('qnav-hidden');
        if (statusEl) {
            statusEl.textContent = matches.length === 0
                ? `No pages match "${q}"`
                : `${matches.length} matching page${matches.length === 1 ? '' : 's'}`;
        }
        if (resultsEl) {
            resultsEl.innerHTML = matches.slice(0, 40).map((item) => renderItemHtml(item)).join('');
        }
    });
}

function wireSearchTrigger() {
    const trigger = document.getElementById('qnav-search-trigger');
    trigger?.addEventListener('click', (e) => {
        e.stopPropagation();
        openCommandPalette();
    });
}

function ensureCommandPalette(totalCount) {
    let modal = document.getElementById('qcmd-modal');
    if (!modal) {
        modal = document.createElement('div');
        modal.id = 'qcmd-modal';
        modal.className = 'qcmd-overlay qcmd-hidden';
        modal.setAttribute('role', 'dialog');
        modal.setAttribute('aria-modal', 'true');
        modal.setAttribute('aria-label', 'Quick documentation search');
        modal.innerHTML = `
            <div class="qcmd-dialog" role="document">
                <div class="qcmd-input-row">
                    ${QNAV_SEARCH_SVG}
                    <input type="search" id="qcmd-input" class="qcmd-input" placeholder="Jump to any page, lab, format, or standard…" aria-label="Search all pages" aria-autocomplete="list" aria-controls="qcmd-results" autocomplete="off">
                    <button type="button" id="qcmd-close" class="qcmd-esc-btn" aria-label="Close search">ESC</button>
                </div>
                <div class="qcmd-section-bar">
                    <span id="qcmd-section-label">Quick Jump</span>
                    <span id="qcmd-count-label">${totalCount} pages indexed</span>
                </div>
                <div id="qcmd-results" class="qcmd-results" role="listbox" aria-label="Search results"></div>
                <div class="qcmd-foot">
                    <span class="qcmd-foot-hints">
                        <span><kbd>↑</kbd><kbd>↓</kbd>select</span>
                        <span><kbd>↵</kbd>open</span>
                        <span><kbd>Esc</kbd>close</span>
                    </span>
                    <span id="qcmd-indexed">${totalCount} pages indexed</span>
                </div>
            </div>
        `;
        document.body.appendChild(modal);

        const input = modal.querySelector('#qcmd-input');
        const closeBtn = modal.querySelector('#qcmd-close');
        const results = modal.querySelector('#qcmd-results');

        modal.addEventListener('click', (e) => {
            if (e.target === modal) closeCommandPalette();
        });
        closeBtn?.addEventListener('click', () => closeCommandPalette());

        input?.addEventListener('input', () => {
            qnavPaletteState.selectedIndex = 0;
            renderCommandResults(input.value);
        });

        input?.addEventListener('keydown', (e) => {
            const options = [...(results?.querySelectorAll('.qcmd-option') || [])];
            if (e.key === 'ArrowDown') {
                e.preventDefault();
                if (options.length > 0) {
                    qnavPaletteState.selectedIndex = (qnavPaletteState.selectedIndex + 1) % options.length;
                    syncPaletteSelection(options);
                }
            } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                if (options.length > 0) {
                    qnavPaletteState.selectedIndex = (qnavPaletteState.selectedIndex - 1 + options.length) % options.length;
                    syncPaletteSelection(options);
                }
            } else if (e.key === 'Enter') {
                e.preventDefault();
                const target = options[qnavPaletteState.selectedIndex];
                if (target) {
                    window.location.href = target.getAttribute('href');
                }
            }
        });

        modal.addEventListener('keydown', (e) => {
            if (e.key !== 'Tab') return;
            const focusables = [...modal.querySelectorAll('input, button, a[href]')].filter((el) => el.offsetParent !== null);
            if (!focusables.length) return;
            const first = focusables[0];
            const last = focusables[focusables.length - 1];
            if (e.shiftKey && document.activeElement === first) {
                e.preventDefault();
                last.focus();
            } else if (!e.shiftKey && document.activeElement === last) {
                e.preventDefault();
                first.focus();
            }
        });
    } else {
        const countEl = modal.querySelector('#qcmd-count-label');
        const idxEl = modal.querySelector('#qcmd-indexed');
        if (countEl) countEl.textContent = `${totalCount} pages indexed`;
        if (idxEl) idxEl.textContent = `${totalCount} pages indexed`;
    }
}

function syncPaletteSelection(options) {
    options.forEach((opt, idx) => {
        const selected = idx === qnavPaletteState.selectedIndex;
        opt.setAttribute('aria-selected', selected ? 'true' : 'false');
        if (selected) {
            opt.scrollIntoView({ block: 'nearest' });
            const input = document.getElementById('qcmd-input');
            if (input && opt.id) input.setAttribute('aria-activedescendant', opt.id);
        }
    });
}

function renderCommandResults(rawQuery) {
    const results = document.getElementById('qcmd-results');
    const secLabel = document.getElementById('qcmd-section-label');
    const countLabel = document.getElementById('qcmd-count-label');
    if (!results) return;

    const q = String(rawQuery ?? '').trim();
    const allItems = qnavPaletteState.items;
    let display;
    if (!q) {
        const byHref = new Map(allItems.map((it) => [it.href, it]));
        display = qnavPaletteState.quickJump.map((href) => byHref.get(href)).filter(Boolean);
        if (display.length === 0) display = allItems.slice(0, 6);
        if (secLabel) secLabel.textContent = 'Quick Jump · 0.0.41.8';
        if (countLabel) countLabel.textContent = `${allItems.length} pages indexed`;
    } else {
        display = filterItems(allItems, q).slice(0, 24);
        if (secLabel) secLabel.textContent = 'Search Results';
        if (countLabel) countLabel.textContent = `${display.length} match${display.length === 1 ? '' : 'es'}`;
    }

    if (display.length === 0) {
        results.innerHTML = `<div class="qcmd-empty">No pages matched <strong>${escapeHtml(q)}</strong>. Try "q42", "pqc", "etalon", or "vibe".</div>`;
        return;
    }

    if (qnavPaletteState.selectedIndex >= display.length) {
        qnavPaletteState.selectedIndex = 0;
    }

    results.innerHTML = display.map((item, idx) => {
        const selected = idx === qnavPaletteState.selectedIndex;
        const iconCls = normalizeIcon(item.icon);
        const iconHtml = iconCls
            ? `<i class="${escapeHtml(iconCls)}" aria-hidden="true"></i>`
            : '<span aria-hidden="true">→</span>';
        const desc = item.desc ? `<div class="qcmd-option-desc">${escapeHtml(item.desc)}</div>` : '';
        return `<a id="qcmd-opt-${idx}" role="option" aria-selected="${selected ? 'true' : 'false'}" class="qcmd-option" href="${escapeHtml(resolveHref(item.href))}">` +
            `<span class="qcmd-option-icon">${iconHtml}</span>` +
            `<span class="qcmd-option-body">` +
            `<div class="qcmd-option-title">${escapeHtml(item.label)}</div>` +
            desc +
            `</span>` +
            `<span class="qcmd-option-meta">${escapeHtml(item.group || '')}</span>` +
            `</a>`;
    }).join('');
}

function openCommandPalette() {
    const modal = document.getElementById('qcmd-modal');
    const input = document.getElementById('qcmd-input');
    if (!modal) return;
    closeAllDesktopGroups();
    setMobileDrawerOpen(false);
    qnavPaletteState.lastFocus = document.activeElement;
    qnavPaletteState.open = true;
    qnavPaletteState.selectedIndex = 0;
    modal.classList.remove('qcmd-hidden');
    if (input) {
        input.value = '';
        renderCommandResults('');
        setTimeout(() => input.focus(), 10);
    }
}

function closeCommandPalette() {
    const modal = document.getElementById('qcmd-modal');
    if (!modal) return;
    qnavPaletteState.open = false;
    modal.classList.add('qcmd-hidden');
    const prev = qnavPaletteState.lastFocus;
    qnavPaletteState.lastFocus = null;
    if (prev && typeof prev.focus === 'function') {
        prev.focus();
    }
}

function isEditableTarget(el) {
    if (!el || el === document.body) return false;
    const tag = (el.tagName || '').toLowerCase();
    if (tag === 'input' || tag === 'textarea' || tag === 'select') return true;
    return Boolean(el.isContentEditable);
}

function bindGlobalListeners() {
    if (qnavGlobalListenersBound) return;
    qnavGlobalListenersBound = true;

    document.addEventListener('click', (e) => {
        const desktop = document.getElementById('desktop-nav');
        if (desktop && !desktop.contains(e.target)) {
            closeAllDesktopGroups(desktop);
        }
        const mobileBtn = document.getElementById('mobile-menu-btn');
        const mobilePanel = document.getElementById('mobile-nav');
        if (mobileBtn && mobilePanel && !mobilePanel.classList.contains('qnav-hidden')) {
            if (!mobileBtn.contains(e.target) && !mobilePanel.contains(e.target)) {
                setMobileDrawerOpen(false);
            }
        }
    });

    document.addEventListener('keydown', (e) => {
        if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
            e.preventDefault();
            if (qnavPaletteState.open) closeCommandPalette();
            else openCommandPalette();
            return;
        }
        if (e.key === '/' && !e.metaKey && !e.ctrlKey && !e.altKey && !qnavPaletteState.open && !isEditableTarget(e.target)) {
            e.preventDefault();
            openCommandPalette();
            return;
        }
        if (e.key === 'Escape') {
            if (qnavPaletteState.open) {
                e.preventDefault();
                closeCommandPalette();
                return;
            }
            const desktop = document.getElementById('desktop-nav');
            const openGroup = desktop?.querySelector('.nav-group.nav-open');
            if (openGroup) {
                const trigger = openGroup.querySelector('.qnav-trigger');
                closeAllDesktopGroups(desktop);
                trigger?.focus();
                return;
            }
            const mobilePanel = document.getElementById('mobile-nav');
            if (mobilePanel && !mobilePanel.classList.contains('qnav-hidden')) {
                setMobileDrawerOpen(false);
                document.getElementById('mobile-menu-btn')?.focus();
            }
        }
    });

    window.addEventListener('resize', () => {
        const openGroup = document.querySelector('#desktop-nav .nav-group.nav-open');
        if (openGroup) clampPanel(openGroup);
    });
}

function updateBrand(menu) {
    const brandLink = document.querySelector('nav a[href*="index.html"]');
    if (!brandLink || !menu.brand) return;
    brandLink.href = resolveHref('index.html');
    brandLink.classList.add('qnav-brand-link');
    const rawName = menu.brand.name || 'QualiaDB';
    const brandLabel = rawName === 'Webizen'
        ? '<span class="qnav-brand-primary">Webizen</span><span class="qnav-brand-secondary">/ QualiaDB</span>'
        : `<span class="qnav-brand-primary">${escapeHtml(rawName.replace(/DB$/i, ''))}</span><span class="qnav-brand-secondary qnav-brand-secondary--db">DB</span>`;
    const versionBadge = menu.version
        ? `<span class="qnav-ver-pill">${escapeHtml(menu.version)}</span>`
        : '';
    brandLink.innerHTML =
        `<span class="qnav-brand-mark" aria-hidden="true">${escapeHtml(menu.brand.icon || 'Q')}</span>` +
        `<span class="qnav-brand-text">${brandLabel}${versionBadge}</span>`;
}

function updateFooter(menu) {
    if (!menu.footer?.links) return;
    const footer = document.querySelector('footer');
    if (!footer || footer.hasAttribute('data-footer-custom')) return;
    const footerLinks = footer.querySelector('[data-menu-footer], .flex');
    if (!footerLinks) return;
    footerLinks.innerHTML = menu.footer.links.map((link) => {
        const href = resolveHref(link.href);
        const isExt = /^https?:\/\//i.test(href);
        const target = isExt ? '_blank' : '_self';
        const rel = isExt ? ' rel="noopener noreferrer"' : '';
        const iconCls = normalizeIcon(link.icon);
        const iconHtml = iconCls ? `<i class="${escapeHtml(iconCls)}" aria-hidden="true"></i>` : '';
        return `<a href="${escapeHtml(href)}" class="hover:text-white transition-colors flex items-center gap-2" target="${target}"${rel}>${iconHtml}<span>${escapeHtml(link.label)}</span></a>`;
    }).join('');
}

function renderFallbackMenu() {
    renderMenu({
        version: '0.0.41',
        brand: { name: 'Webizen', icon: 'W' },
        quickJump: ['index.html', 'benchmark.html', 'ontology.html', 'api.html', 'manuals/index.html'],
        navigation: [
            { label: 'Home', href: 'index.html', icon: 'fa-house', group: 'Overview', section: 'Start Here', desc: 'Landing hub' },
            { label: 'Benchmark', href: 'benchmark.html', icon: 'fa-gauge-high', group: 'Labs & Bench', section: 'Benchmarks & Telemetry', desc: 'Telemetry hub' },
            { label: 'Ontology', href: 'ontology.html', icon: 'fa-book-open', group: 'Engine & Data', section: 'Semantic Graph & Query', desc: 'Ontology browser' },
            { label: 'API Docs', href: 'api.html', icon: 'fa-code', group: 'Overview', section: 'Start Here', desc: 'Rust API reference' },
            { label: 'Manuals', href: 'manuals/index.html', icon: 'fa-book', group: 'Overview', section: 'Start Here', desc: 'Documentation manuals' },
        ],
        footer: { links: [] },
    });
}

if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', loadMenu);
} else {
    loadMenu();
}