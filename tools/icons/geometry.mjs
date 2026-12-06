import { createRequire } from 'node:module';
import path from 'node:path';

const STROKE_PRECISION = 20;
const FIT_TOLERANCE = 0.012;
const FIT_MAX_SWEEP = (100 * Math.PI) / 180;
const MIN_CONTOUR_AREA = 0.01;
const VERB_SIZE = [2, 2, 4, 5, 6, 0];

export async function loadCanvasKit() {
  const require = createRequire(import.meta.url);
  let entry;
  try {
    entry = require.resolve('canvaskit-wasm');
  } catch {
    throw new Error('canvaskit-wasm is missing. Run: npm ci --prefix tools');
  }
  const init = require(entry);
  return init({ locateFile: (file) => path.join(path.dirname(entry), file) });
}

const num = (v) => Number(v || 0);
const attrs = (raw) => Object.fromEntries([...raw.matchAll(/([a-zA-Z-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]]));

function parseTree(svg) {
  const root = { tag: '', a: {}, children: [] };
  const stack = [root];
  for (const m of svg.matchAll(/<(\/?)([a-zA-Z]+)([^>]*?)(\/?)>/g)) {
    const [, closing, tag, raw, selfClosing] = m;
    if (closing) {
      stack.pop();
      continue;
    }
    const node = { tag, a: attrs(raw), children: [] };
    stack[stack.length - 1].children.push(node);
    if (!selfClosing) stack.push(node);
  }
  const doc = root.children.find((n) => n.tag === 'svg');
  if (!doc) throw new Error('not an svg document');
  return doc;
}

const circleData = (cx, cy, r) => `M${cx - r} ${cy}A${r} ${r} 0 1 0 ${cx + r} ${cy}A${r} ${r} 0 1 0 ${cx - r} ${cy}Z`;

const PRESENTATION = ['fill', 'stroke', 'stroke-width', 'stroke-linecap', 'stroke-linejoin', 'fill-rule'];
const inherit = (style, a) => {
  const next = { ...style };
  for (const key of PRESENTATION) if (a[key] !== undefined) next[key] = a[key];
  return next;
};

function readInk(svg) {
  const doc = parseTree(svg);
  const ink = [];
  const masks = new Map();
  const shape = (node, style) => {
    if (node.tag !== 'path' && node.tag !== 'circle') throw new Error(`unsupported element <${node.tag}>`);
    if (style['stroke-linecap'] !== 'round' || style['stroke-linejoin'] !== 'round') throw new Error('icons use round caps and joins');
    return { node, style, width: num(style['stroke-width']) };
  };
  const walkMask = (nodes, style, out) => {
    for (const node of nodes) {
      const own = inherit(style, node.a);
      if (node.tag === 'g') walkMask(node.children, own, out);
      else if (node.tag === 'rect' && node.a.fill === '#fff') continue;
      else {
        const s = shape(node, own);
        const fill = own.fill === '#000';
        const stroke = own.stroke === '#000';
        if (!fill && !stroke) throw new Error('a mask element must paint black');
        out.push({ ...s, fill, stroke });
      }
    }
  };
  const walk = (nodes, style, mask) => {
    for (const node of nodes) {
      const own = inherit(style, node.a);
      if (node.tag === 'mask') {
        const list = [];
        walkMask(node.children, own, list);
        masks.set(node.a.id, list);
      } else if (node.tag === 'g') {
        const ref = node.a.mask?.match(/^url\(#(.+)\)$/)?.[1];
        if (ref && mask) throw new Error('nested masks are not supported');
        walk(node.children, own, ref ?? mask);
      } else {
        ink.push({ ...shape(node, own), fill: own.fill !== 'none', stroke: own.stroke !== 'none', mask });
      }
    }
  };
  walk(doc.children, inherit({}, doc.a), null);
  return { ink, masks };
}

function regions(CK, element) {
  const { node, width, fill, stroke, style } = element;
  const circle = node.tag === 'circle';
  const [cx, cy, r] = [num(node.a.cx), num(node.a.cy), num(node.a.r)];
  const make = (d) => {
    const p = CK.Path.MakeFromSVGString(d);
    if (!p) throw new Error(`bad path data ${d}`);
    return p;
  };
  if (circle && stroke && r <= width / 2) return [make(circleData(cx, cy, r + width / 2))];
  const source = make(circle ? circleData(cx, cy, r) : node.a.d);
  const out = [];
  if (fill) {
    const area = source.copy();
    area.setFillType(style['fill-rule'] === 'evenodd' ? CK.FillType.EvenOdd : CK.FillType.Winding);
    out.push(area);
  }
  if (stroke) {
    const outline = source.makeStroked({ width, cap: CK.StrokeCap.Round, join: CK.StrokeJoin.Round, precision: STROKE_PRECISION });
    if (!outline) throw new Error('stroke failed');
    out.push(outline);
  }
  return out;
}

function combine(CK, a, b, op) {
  const out = CK.Path.MakeFromOp(a, b, op);
  if (!out) throw new Error('path boolean failed');
  return out;
}

function union(CK, elements) {
  let acc = CK.Path.MakeFromSVGString('M0 0');
  for (const element of elements) for (const region of regions(CK, element)) acc = combine(CK, acc, region, CK.PathOp.Union);
  return acc;
}

export function solidPath(CK, svg) {
  const { ink, masks } = readInk(svg);
  let acc = union(CK, ink.filter((e) => !e.mask));
  for (const [id, knockouts] of masks) {
    const masked = union(CK, ink.filter((e) => e.mask === id));
    const cut = combine(CK, masked, union(CK, knockouts), CK.PathOp.Difference);
    acc = combine(CK, acc, cut, CK.PathOp.Union);
  }
  const wound = acc.makeAsWinding();
  if (!wound) throw new Error('could not rewind the filled path');
  return compact(contours(wound.toCmds()));
}

function contours(cmds) {
  const out = [];
  let current = null;
  let at = [0, 0];
  for (let i = 0; i < cmds.length; ) {
    const verb = cmds[i];
    const args = Array.from(cmds.slice(i + 1, i + 1 + VERB_SIZE[verb]));
    i += 1 + VERB_SIZE[verb];
    if (verb === 0) {
      current = { start: [args[0], args[1]], segments: [] };
      out.push(current);
      at = current.start;
    } else if (verb !== 5) {
      const w = verb === 3 ? args.pop() : 1;
      const points = [at];
      for (let k = 0; k < args.length; k += 2) points.push([args[k], args[k + 1]]);
      current.segments.push({ points, w });
      at = points[points.length - 1];
    } else if (distance(at, current.start) > 1e-4) {
      current.segments.push({ points: [at, current.start], w: 1 });
      at = current.start;
    }
  }
  return out;
}

const distance = (a, b) => Math.hypot(b[0] - a[0], b[1] - a[1]);
const isLine = (s) => s.points.length === 2;
const end = (s) => s.points[s.points.length - 1];
const reach = (s) => s.points.reduce((sum, p, i) => (i ? sum + distance(s.points[i - 1], p) : 0), 0);

function evaluate(segment, t) {
  const p = segment.points;
  const u = 1 - t;
  const weights = p.length === 2 ? [u, t] : p.length === 3 ? [u * u, 2 * u * t * segment.w, t * t] : [u ** 3, 3 * u * u * t, 3 * u * t * t, t ** 3];
  const total = weights.reduce((a, b) => a + b, 0);
  return [0, 1].map((axis) => weights.reduce((sum, k, i) => sum + k * p[i][axis], 0) / total);
}

function offLine(p, a, b) {
  const len = distance(a, b);
  if (len < 1e-9) return distance(p, a);
  return Math.abs((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / len;
}

function fitArc(run) {
  const samples = [];
  for (const s of run) for (let k = samples.length ? 1 : 0; k <= 8; k++) samples.push(evaluate(s, k / 8));
  const a = samples[0];
  const b = samples[samples.length >> 1];
  const c = samples[samples.length - 1];
  const d = 2 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
  if (Math.abs(d) < 1e-6) return null;
  const sq = (p) => p[0] * p[0] + p[1] * p[1];
  const cx = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
  const cy = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
  const r = distance([cx, cy], a);
  if (r < 0.05 || r > 80) return null;
  let sweep = 0;
  let previous = Math.atan2(a[1] - cy, a[0] - cx);
  let direction = 0;
  for (let i = 1; i < samples.length; i++) {
    const p = samples[i];
    if (Math.abs(distance([cx, cy], p) - r) > FIT_TOLERANCE) return null;
    const angle = Math.atan2(p[1] - cy, p[0] - cx);
    let step = angle - previous;
    if (step > Math.PI) step -= 2 * Math.PI;
    if (step < -Math.PI) step += 2 * Math.PI;
    previous = angle;
    if (Math.abs(step) * r < 1e-4) continue;
    if (direction && Math.sign(step) !== direction) return null;
    direction = Math.sign(step);
    sweep += step;
  }
  if (!direction || Math.abs(sweep) > FIT_MAX_SWEEP) return null;
  return { r, sweep: sweep > 0 ? 1 : 0, to: c };
}

function flattenCurves(segments) {
  const out = [];
  for (const s of segments) {
    if (reach(s) < 0.004) continue;
    if (!isLine(s)) {
      const a = s.points[0];
      const b = end(s);
      if (s.points.every((p) => offLine(p, a, b) < 0.004) && reach(s) - distance(a, b) < 0.004) {
        out.push({ points: [a, b], w: 1 });
        continue;
      }
    }
    out.push(s);
  }
  return out;
}

function commands(contour) {
  const segments = flattenCurves(contour.segments);
  const out = [];
  let i = 0;
  while (i < segments.length) {
    const first = segments[i];
    if (isLine(first)) {
      let j = i;
      const a = first.points[0];
      while (j + 1 < segments.length && isLine(segments[j + 1])) {
        const b = end(segments[j + 1]);
        const bends = segments.slice(i, j + 1).some((s) => offLine(end(s), a, b) > 0.006 || distance(a, end(s)) > distance(a, b));
        if (bends) break;
        j++;
      }
      out.push({ op: 'L', values: end(segments[j]) });
      i = j + 1;
      continue;
    }
    let best = null;
    let last = i;
    for (let j = i; j < segments.length && !isLine(segments[j]); j++) {
      const arc = fitArc(segments.slice(i, j + 1));
      if (!arc) break;
      best = arc;
      last = j;
    }
    if (best) {
      out.push({ op: 'A', values: [best.r, best.r, 0, 0, best.sweep, ...best.to] });
      i = last + 1;
      continue;
    }
    if (first.points.length === 4) out.push({ op: 'C', values: first.points.slice(1).flat() });
    else if (Math.abs(first.w - 1) < 1e-4) out.push({ op: 'Q', values: first.points.slice(1).flat() });
    else {
      for (let k = 0; k < 4; k++) {
        const [from, mid, to] = [k / 4, (k + 0.5) / 4, (k + 1) / 4].map((t) => evaluate(first, t));
        out.push({ op: 'Q', values: [2 * mid[0] - (from[0] + to[0]) / 2, 2 * mid[1] - (from[1] + to[1]) / 2, ...to] });
      }
    }
    i++;
  }
  return out;
}

function area(contour) {
  const points = contour.segments.flatMap((s) => [0, 0.25, 0.5, 0.75].map((t) => evaluate(s, t)));
  return Math.abs(points.reduce((sum, p, i) => {
    const q = points[(i + 1) % points.length];
    return sum + p[0] * q[1] - q[0] * p[1];
  }, 0)) / 2;
}

const format = (v) => {
  const rounded = Math.round(v * 100) / 100;
  return Object.is(rounded, -0) ? '0' : String(rounded);
};

function compact(list) {
  let d = '';
  for (const contour of list) {
    if (area(contour) < MIN_CONTOUR_AREA) continue;
    const body = commands(contour);
    const closing = body[body.length - 1];
    if (closing?.op === 'L' && distance(closing.values, contour.start) < 0.006) body.pop();
    d += `M${contour.start.map(format).join(' ')}`;
    d += body.map((c) => c.op + c.values.map(format).join(' ')).join('');
    d += 'Z';
  }
  if (!d) throw new Error('a filled glyph has no area');
  return d;
}
