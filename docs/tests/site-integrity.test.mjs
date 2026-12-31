import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const docsRoot = path.resolve(import.meta.dirname, '..');
const docsRealRoot = fs.realpathSync(docsRoot);
const rustdocDir = path.join(docsRoot, 'rustdoc');
const rustdocPrefix = rustdocDir + path.sep;
const read = (rel) => fs.readFileSync(path.join(docsRoot, rel), 'utf8');

const menu = JSON.parse(read('menu.json').replace(/^\uFEFF/, ''));
assert.equal(menu.version, '0.0.41', 'menu.json version must remain 0.0.41');
assert.ok(Array.isArray(menu.navigation) && menu.navigation.length > 0, 'menu.json navigation must be non-empty');

const externalOrIgnoredScheme = /^(https?:|mailto:|tel:|data:|javascript:|blob:|#|qualia:\/\/|did:)/i;

function decodeHtmlEntities(str) {
  return str.replace(/&(#x[0-9a-f]+|#[0-9]+|amp|lt|gt|quot|apos);/gi, (full, entity) => {
    const lower = entity.toLowerCase();
    if (lower === 'amp') return '&';
    if (lower === 'lt') return '<';
    if (lower === 'gt') return '>';
    if (lower === 'quot') return '"';
    if (lower === 'apos') return "'";
    if (lower.startsWith('#x')) {
      const code = Number.parseInt(lower.slice(2), 16);
      return Number.isFinite(code) && code >= 0 && code <= 0x10ffff ? String.fromCodePoint(code) : full;
    }
    if (lower.startsWith('#')) {
      const code = Number.parseInt(lower.slice(1), 10);
      return Number.isFinite(code) && code >= 0 && code <= 0x10ffff ? String.fromCodePoint(code) : full;
    }
    return full;
  });
}

function assertNoEscapingOrDanglingSymlinks(sourceFile, rawRef, leafTarget) {
  let cur = leafTarget;
  while (cur.startsWith(docsRoot + path.sep)) {
    let exists = false;
    try {
      fs.lstatSync(cur);
      exists = true;
    } catch (err) {
      if (!err || err.code !== 'ENOENT') throw err;
    }
    if (exists) {
      let realCur;
      try {
        realCur = fs.realpathSync(cur);
      } catch (err) {
        assert.fail(`${sourceFile}: dangling symlink along "${rawRef}" at ${path.relative(docsRoot, cur)} (${err.code ?? err.message})`);
      }
      assert.ok(
        realCur.startsWith(docsRealRoot + path.sep),
        `${sourceFile}: symlinked target "${rawRef}" escapes docs/ (entry ${path.relative(docsRoot, cur)} -> ${realCur})`,
      );
    }
    const parent = path.dirname(cur);
    if (parent === cur) break;
    cur = parent;
  }
}

function checkLocalTarget(sourceFile, rawRef) {
  if (!rawRef || externalOrIgnoredScheme.test(rawRef)) return;
  const hashIdx = rawRef.indexOf('#');
  const withoutHash = hashIdx === -1 ? rawRef : rawRef.slice(0, hashIdx);
  const qIdx = withoutHash.indexOf('?');
  const clean = qIdx === -1 ? withoutHash : withoutHash.slice(0, qIdx);
  const query = qIdx === -1 ? '' : withoutHash.slice(qIdx + 1);
  if (!clean || clean.includes('${')) return;

  assert.ok(
    !clean.startsWith('/'),
    `${sourceFile}: root-relative local reference "${rawRef}" is disallowed (use relative paths within docs/)`,
  );
  const target = path.resolve(path.dirname(path.join(docsRoot, sourceFile)), clean);
  assert.ok(
    target.startsWith(docsRoot + path.sep),
    `${sourceFile}: local reference "${rawRef}" escapes docs/ (resolved to ${target})`,
  );

  // Reject escaping or dangling symlinks anywhere along target (including inside docs/rustdoc/).
  assertNoEscapingOrDanglingSymlinks(sourceFile, rawRef, target);

  // Skip existence check only for generated rustdoc/ paths confirmed inside docs/rustdoc/.
  if (target === rustdocDir || target.startsWith(rustdocPrefix)) return;

  assert.ok(
    fs.existsSync(target),
    `${sourceFile}: broken local reference "${rawRef}" (resolved to ${path.relative(docsRoot, target)})`,
  );

  // Validate every read.html?doc=<relative-path> parameter exists inside docs/.
  if (target === path.join(docsRoot, 'read.html') && query) {
    for (const docParam of new URLSearchParams(query).getAll('doc')) {
      if (!docParam || docParam.includes('${')) continue;
      assert.ok(
        !path.isAbsolute(docParam),
        `${sourceFile}: absolute read.html?doc target "${docParam}" is disallowed`,
      );
      const docTarget = path.resolve(docsRoot, docParam);
      assert.ok(
        docTarget.startsWith(docsRoot + path.sep),
        `${sourceFile}: read.html?doc target "${docParam}" escapes docs/`,
      );
      assertNoEscapingOrDanglingSymlinks(sourceFile, `read.html?doc=${docParam}`, docTarget);
      assert.ok(
        fs.existsSync(docTarget),
        `${sourceFile}: broken read.html?doc target "${docParam}"`,
      );
    }
  }
}

for (const item of [...menu.navigation, ...(menu.footer?.links ?? [])]) {
  assert.ok(item.label && item.href, `menu.json entry missing label or href: ${JSON.stringify(item)}`);
  checkLocalTarget('menu.json', item.href);
}

const topLevelHtml = fs
  .readdirSync(docsRoot, { withFileTypes: true })
  .filter((entry) => entry.isFile() && entry.name.endsWith('.html'))
  .map((entry) => entry.name)
  .sort();

assert.ok(topLevelHtml.length > 0, 'Expected top-level HTML files under docs/');

// WCTS-0001 v1.9.0 automated nomenclature checks (N003–N007).
const wctsProhibited = [
  { code: 'N006/N007', re: /\b(?:self-)?sovereign\w*\b/i, hint: 'use human-rights, fiduciary, guardianship, and human-agency vocabulary' },
  { code: 'N004', re: /\bliving(?:\s|-|_)+world\w*\b/i, hint: 'use Characterized Place (STEP)' },
  { code: 'N003', re: /\bliving(?:\s|-|_)+form\w*\b/i, hint: 'use Characterized Form (STEM-E)' },
  { code: 'N004', re: /\bliving(?:\s|-|_)+place\w*\b/i, hint: 'use Characterized Place (STEP)' },
  { code: 'N005', re: /\btrueform\w*\b/i, hint: 'use Characterized Form (STEM-E)' },
  { code: 'WCTS-3.1', re: /\benlivening\b/i, hint: 'do not claim computational outputs are alive' },
];

for (const file of topLevelHtml) {
  const html = read(file);
  // Single anchored literal exclusion for pre-existing JSON owner string in hypermedia-studio.html:206.
  const textToCheck = file === 'hypermedia-studio.html'
    ? html.replace(
        '"owner":"Hypermedia/living_world_anatomy + QualiaDB/container_10d"',
        '"owner":"Hypermedia/anatomy_module_ref + QualiaDB/container_10d"',
      )
    : html;
  for (const rule of wctsProhibited) {
    assert.doesNotMatch(
      textToCheck,
      rule.re,
      `${file}: WCTS-0001 ${rule.code} violation (${rule.re}) — ${rule.hint}`,
    );
  }

  for (const match of html.matchAll(/(?<![\w-])(?:href|src)=(["'])([^"']+)\1/gi)) {
    checkLocalTarget(file, decodeHtmlEntities(match[2]));
  }
}

const requiredNewPages = [
  'neuro-symbolic-synthesis.html',
  'characterized-place-synthesis.html',
  'capabilities.html',
];

for (const page of requiredNewPages) {
  const fullPath = path.join(docsRoot, page);
  assert.ok(fs.existsSync(fullPath), `${page} must exist under docs/`);
  const html = read(page);
  assert.match(html, /css\/tailwind-built\.css/, `${page} must load css/tailwind-built.css`);
  assert.match(html, /css\/site-nav\.css/, `${page} must load css/site-nav.css`);
  assert.match(html, /js\/menu-loader\.js/, `${page} must load js/menu-loader.js`);
  assert.ok(html.includes('@media (max-width:'), `${page} must include @media (max-width: responsive breakpoint`);
}

const allowedPillars = new Set([
  'Overview',
  'Engine & Data',
  'Graphics & Studio',
  'VibeScript & AI',
  'Trust & Network',
  'Labs & Bench',
]);
const observedPillars = new Set();
const navHrefs = new Set();
for (const item of menu.navigation) {
  assert.ok(allowedPillars.has(item.group), `menu.json unexpected pillar "${item.group}" for ${item.href}`);
  observedPillars.add(item.group);
  assert.ok(typeof item.section === 'string' && item.section.trim().length > 0, `menu.json missing section for ${item.href}`);
  assert.ok(typeof item.desc === 'string' && item.desc.trim().length > 0, `menu.json missing desc for ${item.href}`);
  assert.ok(item.desc.length <= 65, `menu.json desc exceeds 65 chars (${item.desc.length}) for ${item.href}: "${item.desc}"`);
  navHrefs.add(item.href);
}
assert.equal(observedPillars.size, 6, 'menu.json must contain all 6 top-level pillars');

assert.ok(Array.isArray(menu.quickJump) && menu.quickJump.length === 6, 'menu.json must define 6 quickJump targets');
for (const qj of menu.quickJump) {
  assert.ok(navHrefs.has(qj), `menu.json quickJump target "${qj}" must exist in navigation`);
}

const menuLoaderSource = read('js/menu-loader.js');
assert.ok(menuLoaderSource.includes('qcmd-modal'), 'docs/js/menu-loader.js must include qcmd-modal command palette');
assert.ok(menuLoaderSource.includes('escapeHtml'), 'docs/js/menu-loader.js must include escapeHtml XSS helper');

const indexHtml = read('index.html');
assert.ok(!indexHtml.includes('$B_{total}$'), 'docs/index.html must not contain raw LaTeX $B_{total}$');
let anchorDepth = 0;
for (const tagMatch of indexHtml.matchAll(/<(\/?)a\b[^>]*>/gi)) {
  if (tagMatch[1] === '/') {
    anchorDepth = Math.max(0, anchorDepth - 1);
  } else {
    assert.equal(anchorDepth, 0, `docs/index.html contains invalid nested <a> tag near "${tagMatch[0]}"`);
    anchorDepth += 1;
  }
}

console.log(
  `Site integrity & WCTS-0001 checks passed (${menu.navigation.length} menu entries across ${observedPillars.size} pillars, ${topLevelHtml.length} top-level HTML pages, ${requiredNewPages.length} new 0.0.41.8 hub pages).`,
);
