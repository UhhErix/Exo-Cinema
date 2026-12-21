#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { loadCanvasKit, solidPath } from './icons/geometry.mjs';
import { GAP_ALLOWLIST, compare, lintSmall, tightGaps } from './icons/verify.mjs';

const USAGE = `node tools/gen-icons.mjs [--check | --verify]   (run from apps/launcher/; npm ci --prefix tools first)
  (no flag)  write generated.rs and sources.rs from the SVG sources; fails when concepts.json maps a concept twice,
             leaves an icon without a concept, or two icon names share one drawing
  --check    fail when the checked-in Rust differs from what the sources generate
  --verify   rasterise every source and every checked-in glyph at 8x, fail when they differ or a 16 px
             source breaks its drawing rules (needs no npm packages)`;
const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ASSETS = path.join(APP, 'native-ui/crates/exo-kit/assets/icons');
const OUT_DIR = path.join(APP, 'native-ui/crates/exo-kit/src/icons');
const GENERATED = path.join(OUT_DIR, 'generated.rs');
const SOURCES = path.join(OUT_DIR, 'sources.rs');
const SIZES = [
  { view: 20, dir: '', stroke: '1.75' },
  { view: 16, dir: '16/', stroke: '1.5' },
];

if (process.argv.includes('--help')) {
  console.log(USAGE);
  process.exit(0);
}

const fnv = (text) => {
  let h = 0xcbf29ce484222325n;
  for (const ch of text) {
    h ^= BigInt(ch.codePointAt(0));
    h = (h * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return h.toString(16).padStart(16, '0');
};
const read = (p) => fs.readFileSync(p, 'utf8').replace(/\r\n/g, '\n');
const source = (file) => read(path.join(ASSETS, file));
const snake = (s) => s.replaceAll('-', '_');
const byCodeUnit = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

function listNames() {
  const files = SIZES.map(({ dir }) => fs.readdirSync(path.join(ASSETS, dir)).filter((f) => f.endsWith('.svg')).sort());
  const names = files[0].filter((f) => !f.endsWith('-fill.svg')).map((f) => f.slice(0, -4));
  const expected = names.flatMap((n) => [`${n}.svg`, `${n}-fill.svg`]).sort();
  for (const [i, list] of files.entries()) {
    const missing = expected.filter((f) => !list.includes(f));
    const extra = list.filter((f) => !expected.includes(f));
    if (missing.length || extra.length) throw new Error(`${SIZES[i].view}px set: missing [${missing}] unpaired [${extra}]`);
  }
  return names;
}

function checkConcepts(names) {
  const text = source('concepts.json');
  const table = JSON.parse(text);
  const keys = [...text.matchAll(/^\s*"([^"]+)"\s*:/gm)].map((m) => m[1]);
  const twice = keys.filter((key, i) => keys.indexOf(key) !== i);
  if (twice.length) throw new Error(`concepts.json: a concept has two icons [${twice}]`);
  const unknown = Object.entries(table).filter(([, glyph]) => !names.includes(glyph)).map(([concept]) => concept);
  if (unknown.length) throw new Error(`concepts.json: no such icon for [${unknown}]`);
  const used = new Set(Object.values(table));
  const orphans = names.filter((name) => !used.has(name));
  if (orphans.length) throw new Error(`concepts.json: icons without a concept [${orphans}]`);
  const drawn = new Map();
  for (const name of names) {
    const body = source(`${name}.svg`);
    if (drawn.has(body)) throw new Error(`${name}.svg is the same drawing as ${drawn.get(body)}.svg; map both concepts to one icon in concepts.json`);
    drawn.set(body, name);
  }
}

function strokedBody(svg, stroke, file) {
  if (svg.includes('<mask')) throw new Error(`${file}: an outline glyph cannot use a mask; draw the gap as geometry`);
  if (svg.match(/<svg[^>]*\sstroke-width="([^"]+)"/)?.[1] !== stroke) throw new Error(`${file}: stroke-width must be ${stroke}`);
  const inner = svg.match(/<svg[^>]*>([\s\S]*)<\/svg>/)[1].replace(/>\s+</g, '><').trim();
  if (inner.includes('stroke-width')) throw new Error(`${file}: only the root sets stroke-width`);
  return `<g fill="none" stroke="currentColor" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round">${inner}</g>`;
}

async function build() {
  const CK = await loadCanvasKit();
  const names = listNames();
  checkConcepts(names);
  const glyphs = [];
  const symbols = {};
  for (const name of names) {
    const outline = {};
    const filled = {};
    for (const { view, dir, stroke } of SIZES) {
      const key = view === 16 ? 'small' : 'large';
      const tag = `ICON_EXO_${snake(name).toUpperCase()}`;
      const svg = source(`${dir}${name}.svg`);
      const twin = source(`${dir}${name}-fill.svg`);
      outline[key] = `${tag}_${view}`;
      glyphs.push({ tag: outline[key], name: `exo-${name}-${view}`, view, body: strokedBody(svg, stroke, `${dir}${name}.svg`) });
      if (twin === svg) {
        filled[key] = outline[key];
        continue;
      }
      filled[key] = `${tag}_FILL_${view}`;
      let d;
      try {
        d = solidPath(CK, twin);
      } catch (error) {
        throw new Error(`${dir}${name}-fill.svg: ${error.message}`);
      }
      glyphs.push({ tag: filled[key], name: `exo-${name}-fill-${view}`, view, body: `<path d="${d}" fill="currentColor" stroke="none"/>` });
    }
    symbols[name] = outline;
    symbols[`${name}-fill`] = filled;
  }

  const map = JSON.parse(source('rust-map.json'));
  const fns = [];
  for (const [fn, glyph] of Object.entries(map)) {
    if (!symbols[glyph]) throw new Error(`unknown glyph ${glyph} for ${fn}`);
    fns.push({ fn, ...symbols[glyph] });
  }
  const mapped = new Set(Object.values(map));
  for (const name of names) {
    for (const [glyph, plain, taken] of [[name, `icon_${snake(name)}`, '_outline'], [`${name}-fill`, `icon_${snake(name)}_filled`, null]]) {
      if (mapped.has(glyph)) continue;
      if (!(plain in map)) fns.push({ fn: plain, ...symbols[glyph] });
      else if (taken) fns.push({ fn: `${plain}${taken}`, ...symbols[glyph] });
      else throw new Error(`${plain} is mapped away from ${glyph}`);
    }
  }
  fns.sort((a, b) => byCodeUnit(a.fn, b.fn));
  if (new Set(fns.map((f) => f.fn)).size !== fns.length) throw new Error('duplicate function name');

  const digest = fnv([source('rust-map.json'), ...glyphs.map((g) => g.body)].join('\n'));
  const header = `// Generated from tools/gen-icons.mjs ${digest}`;
  const lines = [header, '', 'use super::stroke_scale;', 'use rune::{Color, El, Icon, icon};', ''];
  for (const g of glyphs) lines.push(`glyph!(${g.tag}, "${g.name}", ${g.view}.0, r#"${g.body}"#);`);
  lines.push('', '#[cfg(test)]', 'pub static GLYPHS: &[(&str, &Icon, &Icon)] = &[');
  for (const name of names) {
    for (const glyph of [name, `${name}-fill`]) lines.push(`    ("${glyph}", &${symbols[glyph].small}, &${symbols[glyph].large}),`);
  }
  lines.push('];', '');
  for (const f of fns) lines.push(`icon_fn!(${f.fn}, ${f.small}, ${f.large});`);
  const generated = lines.join('\n') + '\n';

  const files = ['rust-map.json', ...names.flatMap((n) => SIZES.flatMap(({ dir }) => [`${dir}${n}.svg`, `${dir}${n}-fill.svg`]))].sort(byCodeUnit);
  const sources = [
    header,
    '',
    `pub const GENERATED_FNV: u64 = 0x${fnv(generated)};`,
    '',
    'pub static SOURCES: &[(&str, &str, u64)] = &[',
    ...files.map((f) => `    ("${f}", include_str!("../../assets/icons/${f}"), 0x${fnv(source(f))}),`),
    '];',
    '',
  ].join('\n');
  const bytes = glyphs.reduce((sum, g) => sum + Buffer.byteLength(g.body), 0);
  return { generated, sources, summary: `${names.length * 4} glyphs in ${glyphs.length} constants, ${bytes} bytes of glyph data, ${fns.length} functions` };
}

function verify() {
  const text = read(GENERATED);
  const bodies = new Map([...text.matchAll(/glyph!\((\w+), "[^"]+", [\d.]+, r#"(.*?)"#\);/g)].map((m) => [m[1], m[2]]));
  const table = new Map([...text.matchAll(/\("([a-z0-9-]+)", &(\w+), &(\w+)\),/g)].map((m) => [m[1], { 16: m[2], 20: m[3] }]));
  const failures = [];
  let renders = 0;
  let worst = 0;
  const unused = new Set(Object.keys(GAP_ALLOWLIST));
  for (const name of listNames()) {
    for (const glyph of [name, `${name}-fill`]) {
      for (const { view, dir, stroke } of SIZES) {
        const file = `${dir}${glyph}.svg`;
        const svg = source(file);
        const tag = table.get(glyph)?.[view];
        const body = bodies.get(tag);
        renders++;
        if (view === 16) {
          const gaps = tightGaps(svg);
          if (gaps.length) unused.delete(glyph);
          failures.push(...[...lintSmall(svg), ...(glyph in GAP_ALLOWLIST ? [] : gaps)].map((p) => `${file}: ${p}`));
        }
        if (!body) {
          failures.push(`${file}: no generated glyph`);
          continue;
        }
        if (tag.includes('_FILL_') ? /stroke="currentColor"|fill-rule|<mask/.test(body) : !body.includes(`stroke-width="${stroke}"`)) {
          failures.push(`${file}: ${tag} is not ${tag.includes('_FILL_') ? 'fill-only geometry' : `stroked at ${stroke}`}`);
        }
        try {
          const result = compare(svg, body, view);
          worst = Math.max(worst, result.share);
          if (!result.ok) failures.push(`${file}: differs from ${tag} (${(result.share * 100).toFixed(2)}% of its ink, ${result.thick} samples deeper than the edge)`);
        } catch (error) {
          failures.push(`${file}: ${error.message}`);
        }
      }
    }
  }
  failures.push(...[...unused].map((glyph) => `${glyph}: the gap allowlist entry is no longer needed`));
  for (const failure of failures) console.error(failure);
  console.log(`icons verified at 8x: ${renders} renders, ${failures.length} failures, worst difference ${(worst * 100).toFixed(3)}% of ink, ${Object.keys(GAP_ALLOWLIST).length} gap exceptions`);
  return failures.length ? 1 : 0;
}

if (process.argv.includes('--verify')) process.exit(verify());

const { generated, sources, summary } = await build();

if (process.argv.includes('--check')) {
  const bad = [];
  if (!fs.existsSync(GENERATED) || read(GENERATED) !== generated) bad.push('generated.rs');
  if (!fs.existsSync(SOURCES) || read(SOURCES) !== sources) bad.push('sources.rs');
  if (bad.length) {
    console.error(`out of date: ${bad.join(', ')}`);
    process.exit(1);
  }
  console.log(`icons up to date (${summary})`);
} else {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  fs.writeFileSync(GENERATED, generated.replaceAll('\n', '\r\n'));
  fs.writeFileSync(SOURCES, sources.replaceAll('\n', '\r\n'));
  console.log(`wrote ${summary}`);
}
