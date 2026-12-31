import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const docsRoot = path.resolve(import.meta.dirname, '..');
const read = (rel) => fs.readFileSync(path.join(docsRoot, rel), 'utf8');

const menu = JSON.parse(read('menu.json').replace(/^\uFEFF/, ''));
assert.equal(menu.version, '0.0.41', 'menu.json version must remain 0.0.41');
assert.ok(Array.isArray(menu.navigation) && menu.navigation.length > 0, 'menu.json navigation must be non-empty');

const externalOrIgnoredScheme = /^(https?:|mailto:|tel:|data:|javascript:|blob:|#|qualia:\/\/|did:)/i;

function checkLocalTarget(sourceFile, rawRef) {
  if (!rawRef || externalOrIgnoredScheme.test(rawRef)) return;
  const clean = rawRef.split('#')[0].split('?')[0];
  if (!clean || clean.startsWith('rustdoc/') || clean.includes('${')) return;
  const target = path.resolve(path.dirname(path.join(docsRoot, sourceFile)), clean);
  assert.ok(
    fs.existsSync(target),
    `${sourceFile}: broken local reference "${rawRef}" (resolved to ${path.relative(docsRoot, target)})`,
  );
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
  { code: 'N006/N007', re: /\b(?:self-)?sovereign(?:ty)?\b/i, hint: 'use human-rights, fiduciary, guardianship, and human-agency vocabulary' },
  { code: 'N004', re: /\bliving[- ]world\b/i, hint: 'use Characterized Place (STEP)' },
  { code: 'N003', re: /\bliving[- ]form\b/i, hint: 'use Characterized Form (STEM-E)' },
  { code: 'N004', re: /\bliving[- ]place\b/i, hint: 'use Characterized Place (STEP)' },
  { code: 'N005', re: /\btrueform\b/i, hint: 'use Characterized Form (STEM-E)' },
  { code: 'WCTS-3.1', re: /\benlivening\b/i, hint: 'do not claim computational outputs are alive' },
];

function stripExplicitRetiredQuotes(html) {
  return html
    .replace(/<([a-z0-9]+)[^>]*\bdata-wcts-retired\b[^>]*>[\s\S]*?<\/\1>/gi, ' ')
    .replace(/<([a-z0-9]+)[^>]*\bclass="[^"]*\bwcts-retired\b[^"]*"[^>]*>[\s\S]*?<\/\1>/gi, ' ');
}

for (const file of topLevelHtml) {
  const html = read(file);
  const proseForWcts = stripExplicitRetiredQuotes(html);
  for (const rule of wctsProhibited) {
    assert.doesNotMatch(
      proseForWcts,
      rule.re,
      `${file}: WCTS-0001 ${rule.code} violation (${rule.re}) — ${rule.hint}`,
    );
  }

  for (const match of html.matchAll(/\b(?:href|src)="([^"]+)"/gi)) {
    checkLocalTarget(file, match[1]);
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

console.log(
  `Site integrity & WCTS-0001 checks passed (${menu.navigation.length} menu entries, ${topLevelHtml.length} top-level HTML pages, ${requiredNewPages.length} new 0.0.41.8 hub pages).`,
);
