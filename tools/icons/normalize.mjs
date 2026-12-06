#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { GAP_ALLOWLIST, lintSmall, rasterise, tightGaps } from './verify.mjs';

const USAGE = `node tools/icons/normalize.mjs [--check | --report]   (run from apps/launcher/)
  (no flag)  snap every icon source to the 0.5 px grid, the Exo (optimized) treatment
  --check    fail when a source differs from its normalised form
  --report   print what each source would become, write nothing
An arc radius keeps its value when the snapped one would flatten the curve by more than 0.25 px
(a semicircular shackle whose chord halves on the grid cannot stay a semicircle); every other
number lands on the grid.`;
const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const ASSETS = path.join(APP, 'native-ui/crates/exo-kit/assets/icons');
const SIZES = [
  { dir: '', view: 20, stroke: 2 },
  { dir: '16/', view: 16, stroke: 1.75 },
];
const GRID = 0.5;
const DRIFT = 0.25;
const MOVE = 0.75;
const SCALE = 8;
const NEAR = 4;
const FUSE = 0.25;

const TOKENS = /([MmLlHhVvCcSsQqTtAaZz])|([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)/g;
const snap = (v) => {
  const q = v / GRID;
  const floor = Math.floor(q);
  const rest = q - floor;
  const n = rest > 0.5 ? floor + 1 : rest < 0.5 ? floor : floor % 2 === 0 ? floor : floor + 1;
  const r = n * GRID;
  return Object.is(r, -0) ? 0 : r;
};
const fmt = (v) => {
  const r = Math.round(v * 100) / 100;
  return String(Object.is(r, -0) ? 0 : r);
};
const pair = (p) => p.map(fmt).join(' ');
const same = (a, b) => Math.abs(a[0] - b[0]) < 1e-9 && Math.abs(a[1] - b[1]) < 1e-9;
const chordOf = (a, b) => Math.hypot(b[0] - a[0], b[1] - a[1]);

function parse(d) {
  const tokens = [...d.matchAll(TOKENS)].map((m) => m[1] ?? Number(m[2]));
  const subs = [];
  let sub = null;
  let at = [0, 0];
  let start = [0, 0];
  let i = 0;
  let command = '';
  const point = (relative) => {
    const x = tokens[i++];
    const y = tokens[i++];
    if (typeof x !== 'number' || typeof y !== 'number') throw new Error('a path ends mid-point');
    return relative ? [at[0] + x, at[1] + y] : [x, y];
  };
  const number = () => {
    const v = tokens[i++];
    if (typeof v !== 'number') throw new Error('a path ends mid-point');
    return v;
  };
  while (i < tokens.length) {
    if (typeof tokens[i] === 'string') command = tokens[i++];
    if (!command) throw new Error('a path has no command');
    const upper = command.toUpperCase();
    const relative = command !== upper;
    if (upper === 'Z') {
      if (sub) sub.closed = true;
      at = start;
      sub = null;
      continue;
    }
    if (upper === 'M') {
      at = point(relative);
      start = at;
      sub = { start: at, segments: [], closed: false };
      subs.push(sub);
      command = relative ? 'l' : 'L';
      continue;
    }
    if (!sub) {
      sub = { start: at, segments: [], closed: false };
      subs.push(sub);
    }
    if (upper === 'L') {
      at = point(relative);
      sub.segments.push({ op: 'L', to: at });
    } else if (upper === 'H' || upper === 'V') {
      const axis = upper === 'H' ? 0 : 1;
      const to = [...at];
      to[axis] = (relative ? at[axis] : 0) + number();
      sub.segments.push({ op: 'L', to });
      at = to;
    } else if (upper === 'C') {
      const points = [point(relative), point(relative), point(relative)];
      sub.segments.push({ op: 'C', points });
      at = points[2];
    } else if (upper === 'S' || upper === 'Q' || upper === 'T') {
      const previous = sub.segments[sub.segments.length - 1];
      const mirror = (op, index) => (previous?.op === op ? [2 * at[0] - previous.points[index][0], 2 * at[1] - previous.points[index][1]] : at);
      if (upper === 'S') {
        const points = [mirror('C', 1), point(relative), point(relative)];
        sub.segments.push({ op: 'C', points });
        at = points[2];
      } else {
        const only = upper === 'Q' ? point(relative) : mirror('Q', 0);
        const to = point(relative);
        sub.segments.push({ op: 'Q', points: [only, to] });
        at = to;
      }
    } else if (upper === 'A') {
      const radius = [Math.abs(number()), Math.abs(number())];
      const rotation = number();
      const large = number();
      const sweep = number();
      at = point(relative);
      sub.segments.push({ op: 'A', radius, rotation, large, sweep, to: at });
    } else throw new Error(`unknown command ${command}`);
  }
  return subs;
}

function stretch(from, to, radius) {
  const phi = 0;
  const dx = (from[0] - to[0]) / 2;
  const dy = (from[1] - to[1]) / 2;
  const px = Math.cos(phi) * dx + Math.sin(phi) * dy;
  const py = -Math.sin(phi) * dx + Math.cos(phi) * dy;
  return Math.sqrt(Math.max(1, (px * px) / (radius[0] * radius[0]) + (py * py) / (radius[1] * radius[1])));
}

function sagitta(chord, radius, large) {
  const r = Math.max(radius, chord / 2);
  const d = Math.sqrt(Math.max(0, r * r - (chord * chord) / 4));
  return large ? r + d : r - d;
}

const radiusFor = (chord, bulge) => {
  if (bulge <= 0.02) return null;
  const r = (chord * chord) / 4 / (2 * bulge) + bulge / 2;
  return r <= 80 ? Math.round(r * 100) / 100 : null;
};

function snapArc(from, to, start, segment) {
  const [rx, ry] = segment.radius;
  if (Math.abs(rx - ry) < 1e-9) {
    const chord = chordOf(from, to);
    const before = sagitta(chordOf(start, segment.to), rx, segment.large);
    const drift = (radius) => Math.abs(sagitta(chord, radius, segment.large) - before);
    const snapped = snap(rx);
    if (drift(snapped) <= DRIFT) return { radius: [snapped, snapped], reasons: [] };
    const held = radiusFor(chord, before);
    if (held !== null && drift(held) <= DRIFT) return { radius: [held, held], reasons: [] };
    return { radius: [Math.max(rx, chord / 2), Math.max(ry, chord / 2)], reasons: [`an arc cannot keep its curve (bulge moves ${drift(held ?? rx).toFixed(2)} px)`] };
  }
  const drifted = (radius) => {
    const k = stretch(from, to, radius);
    const was = stretch(start, segment.to, segment.radius);
    return Math.max(Math.abs(radius[0] * k - segment.radius[0] * was), Math.abs(radius[1] * k - segment.radius[1] * was));
  };
  const snapped = segment.radius.map(snap);
  if (drifted(snapped) <= DRIFT) return { radius: snapped, reasons: [] };
  if (drifted(segment.radius) <= DRIFT) return { radius: segment.radius.slice(), reasons: [] };
  return { radius: segment.radius.slice(), reasons: ['an ellipse cannot keep its curve on the grid'] };
}

function snapSub(sub, reasons) {
  let at = sub.start.map(snap);
  let start = sub.start;
  const segments = sub.segments.map((segment) => {
    if (segment.op === 'L') {
      const to = segment.to.map(snap);
      const out = { op: 'L', to };
      at = to;
      start = segment.to;
      return out;
    }
    if (segment.op === 'C' || segment.op === 'Q') {
      const points = segment.points.map((p) => p.map(snap));
      at = points[points.length - 1];
      start = segment.points[segment.points.length - 1];
      return { op: segment.op, points };
    }
    const to = segment.to.map(snap);
    const result = snapArc(at, to, start, segment);
    reasons.push(...result.reasons);
    at = to;
    start = segment.to;
    return { op: 'A', radius: result.radius, rotation: snap(segment.rotation), large: segment.large, sweep: segment.sweep, to };
  });
  return { start: sub.start.map(snap), closed: sub.closed, segments };
}

function build(subs) {
  let d = '';
  for (const sub of subs) {
    let body = '';
    let at = sub.start;
    for (const segment of sub.segments) {
      if (segment.op === 'L') {
        if (same(at, segment.to)) continue;
        body += `L${pair(segment.to)}`;
        at = segment.to;
      } else if (segment.op === 'A') {
        const [rx, ry] = segment.radius;
        if (rx <= 0 || ry <= 0) {
          if (same(at, segment.to)) continue;
          body += `L${pair(segment.to)}`;
        } else {
          if (same(at, segment.to)) continue;
          body += `A${fmt(rx)} ${fmt(ry)} ${fmt(segment.rotation)} ${segment.large ? 1 : 0} ${segment.sweep ? 1 : 0} ${pair(segment.to)}`;
        }
        at = segment.to;
      } else {
        const points = segment.points;
        if (points.every((p) => same(at, p))) continue;
        body += `${segment.op}${points.flat().map(fmt).join(' ')}`;
        at = points[points.length - 1];
      }
    }
    if (!body) {
      if (!sub.segments.length) continue;
      body = 'h0';
    }
    d += `M${pair(sub.start)}${body}${sub.closed ? 'Z' : ''}`;
  }
  return d;
}

const ATTRIBUTE = (raw, key) => raw.match(new RegExp(`\\s${key}="([^"]*)"`))?.[1];
const setAttribute = (raw, key, value) => raw.replace(new RegExp(`(\\s${key}=")[^"]*(")`), `$1${value}$2`);

export function normalise(svg) {
  const reasons = [];
  const next = svg.replace(/<(path|circle|rect)\b([^>]*?)(\/?)>/g, (tag, name, raw, self) => {
    if (name === 'path') {
      const d = ATTRIBUTE(raw, 'd');
      if (d === undefined) return tag;
      const subs = parse(d).map((sub) => snapSub(sub, reasons));
      const built = build(subs);
      if (!built) {
        reasons.push('a path draws nothing');
        return '';
      }
      return `<path${setAttribute(raw, 'd', built)}${self}>`;
    }
    let out = raw;
    for (const key of name === 'circle' ? ['cx', 'cy', 'r'] : ['x', 'y', 'width', 'height', 'rx', 'ry']) {
      const value = ATTRIBUTE(out, key);
      if (value !== undefined) out = setAttribute(out, key, fmt(snap(Number(value))));
    }
    if (name === 'circle' && Number(ATTRIBUTE(out, 'r')) <= 0) {
      reasons.push('a circle has no radius');
      return '';
    }
    return `<${name}${out}${self}>`;
  });
  return { svg: next, reasons };
}

function moved(before, after, view) {
  const a = rasterise(before, view).grid;
  const b = rasterise(after, view).grid;
  const size = Math.round(Math.sqrt(a.length));
  const limit = Math.ceil(MOVE * SCALE);
  const near = (grid, x, y) => {
    for (let dy = -limit; dy <= limit; dy++) {
      const row = y + dy;
      if (row < 0 || row >= size) continue;
      for (let dx = -limit; dx <= limit; dx++) {
        const column = x + dx;
        if (column < 0 || column >= size) continue;
        if (dx * dx + dy * dy > limit * limit) continue;
        if (grid[row * size + column]) return true;
      }
    }
    return false;
  };
  for (let row = 0; row < size; row++) {
    for (let column = 0; column < size; column++) {
      const i = row * size + column;
      if (a[i] === b[i]) continue;
      if (!near(b, column, row) || !near(a, column, row)) return true;
    }
  }
  return false;
}

const place = (finding) => {
  const m = finding.match(/near ([\d.]+) ([\d.]+)/);
  return m ? [Number(m[1]), Number(m[2])] : null;
};

function newGaps(before, after, width, floor) {
  const known = tightGaps(before, width).map(place);
  return tightGaps(after, width).filter((finding) => {
    const gap = Number(finding.match(/strokes (-?[\d.]+) px apart/)?.[1] ?? 0);
    if (gap >= floor) return false;
    const at = place(finding);
    if (!at) return !known.some((k) => k === null);
    return !known.some((k) => k && Math.hypot(k[0] - at[0], k[1] - at[1]) <= NEAR);
  });
}

export function settle(text) {
  let current = text;
  for (let pass = 0; pass < 6; pass++) {
    const next = normalise(current).svg;
    if (next === current) return current;
    current = next;
  }
  return null;
}

export function touch(text, { view, stroke }, name) {
  const settled = settle(text);
  if (settled === null) return { text, reasons: ['does not settle on a stable shape'] };
  const svg = settled;
  const reasons = [];
  if (!/(<path\b|<circle\b)/.test(svg.replace(/<mask[\s\S]*?<\/mask>/g, ''))) reasons.push('no ink is left');
  if (name in GAP_ALLOWLIST) return { text: svg, reasons };
  try {
    if (moved(text, svg, view)) reasons.push(`ink moves past ${MOVE} px`);
  } catch (error) {
    reasons.push(`does not draw: ${error.message}`);
  }
  if (view === 16) for (const problem of lintSmall(svg)) reasons.push(`16 px: ${problem}`);
  for (const gap of newGaps(text, svg, stroke, view === 16 ? 1 : FUSE)) reasons.push(`${view} px: ${gap}`);
  return { text: svg, reasons };
}

const read = (file) => fs.readFileSync(path.join(ASSETS, file), 'utf8').replace(/\r\n/g, '\n');

function main() {
  const check = process.argv.includes('--check');
  const report = process.argv.includes('--report');
  const names = fs.readdirSync(path.join(ASSETS, '16')).filter((f) => f.endsWith('.svg')).sort();
  const stale = [];
  const kept = [];
  const changed = [];
  let written = 0;
  for (const name of names) {
    for (const size of SIZES) {
      const file = `${size.dir}${name}`;
      const original = read(file);
      const { text, reasons } = touch(original, size, name.replace('.svg', ''));
      if (reasons.length) {
        kept.push({ file, reasons });
        continue;
      }
      if (text === original) continue;
      changed.push({ file, before: original, after: text });
      if (check) stale.push(file);
      else if (!report) {
        fs.writeFileSync(path.join(ASSETS, file), text);
        written++;
      }
    }
  }
  if (report) {
    const strip = (svg) => svg.replace(/^.*?<svg[^>]*>/, '').replace(/<\/svg>\s*$/, '');
    for (const entry of changed) console.log(`${entry.file}\n  before ${strip(entry.before)}\n  after  ${strip(entry.after)}`);
  }
  for (const entry of kept) console.log(`kept ${entry.file}: ${entry.reasons[0]}`);
  console.log(`${changed.length} sources to normalise, ${kept.length} kept as is, ${written} written`);
  if (stale.length) {
    for (const line of stale) console.error(line);
    console.error(`${stale.length} out of date`);
    process.exit(1);
  }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (process.argv.includes('--help')) {
    console.log(USAGE);
    process.exit(0);
  }
  main();
}