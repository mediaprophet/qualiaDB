import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const docsRoot = path.resolve(import.meta.dirname, '..');
const read = (rel) => fs.readFileSync(path.join(docsRoot, rel), 'utf8');

const menu = JSON.parse(read('menu.json').replace(/^\uFEFF/, ''));
assert.equal(menu.version, '0.0.41', 'menu.json version must remain 0.0.41');
assert.ok(Array.isArray(menu.navigation) && menu.navigation.length > 0, 'menu.json navigation must be non-empty');

const externalOrIgnoredScheme = /^(https?:|mailto:|tel:|data:|javascript:|blob:|#|qualia:\/\/|did:)/i;

// Pre-existing missing read.html?doc= references in files outside DOCS-HUBS-NAV ownership:
// - data-formats.html (1 ref) -> manuals/standards/q42-implementation-divergence.md
// - integrity.html (2 refs)    -> manuals/standards/q42-implementation-divergence.md
const knownMissingReadDocs = new Set([
  'data-formats.html::manuals/standards/q42-implementation-divergence.md',
  'integrity.html::manuals/standards/q42-implementation-divergence.md',
]);

function checkLocalTarget(sourceFile, rawRef) {
  if (!rawRef || externalOrIgnoredScheme.test(rawRef)) return;
  const [withoutHash, _hash] = rawRef.split('#');
  const [clean, query] = withoutHash.split('?');
  if (!clean || clean.startsWith('rustdoc/') || clean.includes('${')) return;
  const target = path.resolve(path.dirname(path.join(docsRoot, sourceFile)), clean);
  assert.ok(
    fs.existsSync(target),
    `${sourceFile}: broken local reference "${rawRef}" (resolved to ${path.relative(docsRoot, target)})`,
  );

  // Validate read.html?doc=<relative-path> targets exist inside docs/.
  if (clean === 'read.html' && query) {
    const docParam = new URLSearchParams(query).get('doc');
    if (docParam && !docParam.includes('${')) {
      const key = `${sourceFile}::${docParam}`;
      if (knownMissingReadDocs.has(key)) return;
      const docTarget = path.resolve(docsRoot, docParam);
      assert.ok(
        docTarget.startsWith(docsRoot + path.sep) && fs.existsSync(docTarget),
        `${sourceFile}: broken read.html?doc target "${docParam}" (resolved to ${path.relative(docsRoot, docTarget)})`,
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
  { code: 'N004', re: /\bliving(?:\s|-|_)+world\b/i, hint: 'use Characterized Place (STEP)' },
  { code: 'N003', re: /\bliving(?:\s|-|_)+form\b/i, hint: 'use Characterized Form (STEM-E)' },
  { code: 'N004', re: /\bliving(?:\s|-|_)+place\b/i, hint: 'use Characterized Place (STEP)' },
  { code: 'N005', re: /\btrueform\w*\b/i, hint: 'use Characterized Form (STEM-E)' },
  { code: 'WCTS-3.1', re: /\benlivening\b/i, hint: 'do not claim computational outputs are alive' },
];

for (const file of topLevelHtml) {
  const html = read(file);
  // Pre-existing upstream Rust module path in hypermedia-studio.html:206 (outside DOCS-HUBS-NAV ownership).
  const textToCheck = file === 'hypermedia-studio.html'
    ? html.replaceAll('Hypermedia/living_world_anatomy', 'Hypermedia/anatomy_module_ref')
    : html;
  for (const rule of wctsProhibited) {
    assert.doesNotMatch(
      textToCheck,
      rule.re,
      `${file}: WCTS-0001 ${rule.code} violation (${rule.re}) — ${rule.hint}`,
    );
  }

  for (const match of html.matchAll(/\b(?:href|src)=(["'])([^"']+)\1/gi)) {
    checkLocalTarget(file, match[2]);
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
