const SCALE = 8;
const MAX_DIFFERING_SHARE = 0.01;

const attributes = (raw) => Object.fromEntries([...raw.matchAll(/([\w-]+)\s*=\s*"([^"]*)"/g)].map((m) => [m[1], m[2]]));

function arc(out, from, rx, ry, rotation, large, sweep, to) {
  const [x1, y1] = from;
  const [x2, y2] = to;
  if (!rx || !ry) return out.push(to);
  const phi = (rotation * Math.PI) / 180;
  const cos = Math.cos(phi);
  const sin = Math.sin(phi);
  const px = (cos * (x1 - x2)) / 2 + (sin * (y1 - y2)) / 2;
  const py = (-sin * (x1 - x2)) / 2 + (cos * (y1 - y2)) / 2;
  let a = Math.abs(rx);
  let b = Math.abs(ry);
  const grow = (px * px) / (a * a) + (py * py) / (b * b);
  if (grow > 1) {
    a *= Math.sqrt(grow);
    b *= Math.sqrt(grow);
  }
  const top = a * a * b * b - a * a * py * py - b * b * px * px;
  const bottom = a * a * py * py + b * b * px * px;
  const k = (large === sweep ? -1 : 1) * Math.sqrt(Math.max(0, top / (bottom || 1)));
  const ox = (k * a * py) / b;
  const oy = (-k * b * px) / a;
  const cx = cos * ox - sin * oy + (x1 + x2) / 2;
  const cy = sin * ox + cos * oy + (y1 + y2) / 2;
  const start = Math.atan2((py - oy) / b, (px - ox) / a);
  let delta = Math.atan2((-py - oy) / b, (-px - ox) / a) - start;
  if (sweep && delta < 0) delta += 2 * Math.PI;
  if (!sweep && delta > 0) delta -= 2 * Math.PI;
  const steps = Math.max(8, Math.ceil(Math.abs(delta) * Math.max(a, b) * SCALE));
  for (let i = 1; i <= steps; i++) {
    const t = start + (delta * i) / steps;
    out.push([cx + a * Math.cos(t) * cos - b * Math.sin(t) * sin, cy + a * Math.cos(t) * sin + b * Math.sin(t) * cos]);
  }
}

function bezier(out, points) {
  for (let i = 1; i <= 64; i++) {
    let row = points;
    const t = i / 64;
    while (row.length > 1) row = row.slice(1).map((p, k) => [row[k][0] + (p[0] - row[k][0]) * t, row[k][1] + (p[1] - row[k][1]) * t]);
    out.push(row[0]);
  }
}

export function pathLines(d) {
  const tokens = d.match(/[a-zA-Z]|[-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?/g) ?? [];
  const lines = [];
  let line = null;
  let at = [0, 0];
  let home = [0, 0];
  let control = null;
  let command = '';
  let i = 0;
  const next = () => {
    const v = Number(tokens[i++]);
    if (Number.isNaN(v)) throw new Error(`bad path data ${d}`);
    return v;
  };
  while (i < tokens.length) {
    if (/[a-zA-Z]/.test(tokens[i])) command = tokens[i++];
    const upper = command.toUpperCase();
    const relative = command !== upper;
    const point = () => {
      const x = next();
      const y = next();
      return relative ? [at[0] + x, at[1] + y] : [x, y];
    };
    if (upper === 'Z') {
      if (line) {
        line.points.push(home);
        line.closed = true;
      }
      line = null;
      at = home;
      control = null;
      continue;
    }
    if (upper === 'M') {
      at = home = point();
      line = { points: [at], closed: false };
      lines.push(line);
      command = relative ? 'l' : 'L';
      control = null;
      continue;
    }
    if (!line) {
      line = { points: [at], closed: false };
      lines.push(line);
    }
    const mirrored = (kind) => (control?.kind === kind ? [2 * at[0] - control.p[0], 2 * at[1] - control.p[1]] : at);
    let to;
    let kept = null;
    if (upper === 'L') {
      to = point();
      line.points.push(to);
    } else if (upper === 'H' || upper === 'V') {
      const axis = upper === 'H' ? 0 : 1;
      to = [...at];
      to[axis] = (relative ? at[axis] : 0) + next();
      line.points.push(to);
    } else if (upper === 'C' || upper === 'S') {
      const first = upper === 'C' ? point() : mirrored('C');
      const second = point();
      to = point();
      bezier(line.points, [at, first, second, to]);
      kept = { kind: 'C', p: second };
    } else if (upper === 'Q' || upper === 'T') {
      const only = upper === 'Q' ? point() : mirrored('Q');
      to = point();
      bezier(line.points, [at, only, to]);
      kept = { kind: 'Q', p: only };
    } else if (upper === 'A') {
      const [rx, ry, rotation, large, sweep] = [next(), next(), next(), next(), next()];
      to = point();
      arc(line.points, at, rx, ry, rotation, large, sweep, to);
    } else throw new Error(`unknown path command ${command}`);
    at = to;
    control = kept;
  }
  return lines;
}

function elementLines(tag, a) {
  const n = (key) => Number(a[key] ?? 0);
  if (tag === 'path') return pathLines(a.d);
  if (tag === 'circle') {
    const [cx, cy, r] = [n('cx'), n('cy'), n('r')];
    return pathLines(`M${cx - r} ${cy}A${r} ${r} 0 1 0 ${cx + r} ${cy}A${r} ${r} 0 1 0 ${cx - r} ${cy}Z`);
  }
  throw new Error(`the verifier does not draw <${tag}>`);
}

function fill(grid, size, lines, evenOdd) {
  for (let row = 0; row < size; row++) {
    const y = (row + 0.5) / SCALE;
    const crossings = [];
    for (const { points } of lines) {
      for (let i = 0; i < points.length; i++) {
        const [x1, y1] = points[i];
        const [x2, y2] = points[(i + 1) % points.length];
        if (y1 <= y === y2 <= y) continue;
        crossings.push([x1 + ((y - y1) * (x2 - x1)) / (y2 - y1), y2 > y1 ? 1 : -1]);
      }
    }
    crossings.sort((p, q) => p[0] - q[0]);
    let winding = 0;
    for (let i = 0; i + 1 < crossings.length; i++) {
      winding += crossings[i][1];
      if (evenOdd ? winding % 2 === 0 : winding === 0) continue;
      const from = Math.max(0, Math.ceil(crossings[i][0] * SCALE - 0.5));
      const to = Math.min(size - 1, Math.floor(crossings[i + 1][0] * SCALE - 0.5));
      for (let column = from; column <= to; column++) grid[row * size + column] = 1;
    }
  }
}

function stroke(grid, size, lines, width) {
  const r = width / 2;
  const clamp = (v) => Math.max(0, Math.min(size - 1, v));
  for (const { points } of lines) {
    const count = Math.max(1, points.length - 1);
    for (let i = 0; i < count; i++) {
      const [x1, y1] = points[i];
      const [x2, y2] = points[i + 1] ?? points[i];
      const dx = x2 - x1;
      const dy = y2 - y1;
      const length = dx * dx + dy * dy;
      for (let row = clamp(Math.floor((Math.min(y1, y2) - r) * SCALE)); row <= clamp(Math.ceil((Math.max(y1, y2) + r) * SCALE)); row++) {
        const y = (row + 0.5) / SCALE;
        for (let column = clamp(Math.floor((Math.min(x1, x2) - r) * SCALE)); column <= clamp(Math.ceil((Math.max(x1, x2) + r) * SCALE)); column++) {
          const x = (column + 0.5) / SCALE;
          const t = length ? Math.max(0, Math.min(1, ((x - x1) * dx + (y - y1) * dy) / length)) : 0;
          if ((x - x1 - t * dx) ** 2 + (y - y1 - t * dy) ** 2 <= r * r) grid[row * size + column] = 1;
        }
      }
    }
  }
}

export function rasterise(markup, view) {
  const size = view * SCALE;
  const elements = [];
  const stack = [{ style: { fill: 'currentColor', stroke: 'none', 'stroke-width': '1' }, mask: null, inside: null }];
  for (const m of markup.matchAll(/<(\/?)([a-zA-Z]+)([^>]*?)(\/?)>/g)) {
    const [, closing, tag, raw, selfClosing] = m;
    if (closing) {
      stack.pop();
      continue;
    }
    const parent = stack[stack.length - 1];
    const a = attributes(raw);
    const style = { ...parent.style };
    for (const key of ['fill', 'stroke', 'stroke-width', 'stroke-linecap', 'stroke-linejoin', 'fill-rule']) if (a[key] !== undefined) style[key] = a[key];
    const scope = { style, mask: a.mask?.slice(5, -1) ?? parent.mask, inside: tag === 'mask' ? a.id : parent.inside };
    if (tag === 'path' || tag === 'circle' || tag === 'rect') {
      if (!(tag === 'rect' && scope.inside && style.fill === '#fff')) elements.push({ tag, a, ...scope });
    } else if (tag !== 'svg' && tag !== 'g' && tag !== 'mask') throw new Error(`the verifier does not draw <${tag}>`);
    if (!selfClosing) stack.push(scope);
  }
  const paint = (grid, element, ink) => {
    const lines = elementLines(element.tag, element.a);
    if (ink(element.style.fill)) fill(grid, size, lines, element.style['fill-rule'] === 'evenodd');
    if (ink(element.style.stroke)) {
      if (element.style['stroke-linecap'] !== 'round' || element.style['stroke-linejoin'] !== 'round') throw new Error('the verifier draws round strokes only');
      stroke(grid, size, lines, Number(element.style['stroke-width']));
    }
  };
  const out = new Uint8Array(size * size);
  const groups = new Set(elements.filter((e) => !e.inside).map((e) => e.mask));
  for (const mask of groups) {
    const layer = new Uint8Array(size * size);
    for (const e of elements) if (!e.inside && e.mask === mask) paint(layer, e, (v) => v !== 'none');
    const holes = new Uint8Array(size * size);
    if (mask) for (const e of elements) if (e.inside === mask) paint(holes, e, (v) => v === '#000');
    for (let i = 0; i < out.length; i++) if (layer[i] && !holes[i]) out[i] = 1;
  }
  return { grid: out, size };
}

export function compare(source, generated, view) {
  const a = rasterise(source, view);
  const b = rasterise(generated, view);
  const { size } = a;
  const differs = a.grid.map((v, i) => v ^ b.grid[i]);
  let total = 0;
  let thick = 0;
  let painted = 0;
  for (let i = 0; i < differs.length; i++) {
    painted += a.grid[i];
    if (!differs[i]) continue;
    total++;
    const column = i % size;
    if (column > 0 && column < size - 1 && differs[i - 1] && differs[i + 1] && differs[i - size] && differs[i + size]) thick++;
  }
  const share = total / Math.max(1, painted);
  return { ok: painted > 0 && thick === 0 && share <= MAX_DIFFERING_SHARE, thick, share, painted };
}

const DECIMALS = /\d\.\d{3,}/;

export const GAP_ALLOWLIST = {
  settings: 'the hub ring and the six teeth are separate strokes that fuse into one solid cog body',
  'settings-fill': 'the disc and the six teeth are separate shapes that fuse into one solid cog body',
  'folder-open-fill': 'the two filled panels overlap as strokes and are parted by a 1.75 px knockout, so the visible gap is the knockout',
};

const STROKE_16 = 1.75;
const MIN_GAP = 1;
const MAX_RUN = 2;
const STEP = 0.1;
const MEETING = 0.2;
const JOINT_REACH = 4;

function walkStroke(points) {
  const samples = [{ p: points[0], s: 0 }];
  let length = 0;
  for (let i = 1; i < points.length; i++) {
    const [a, b] = [points[i - 1], points[i]];
    const span = Math.hypot(b[0] - a[0], b[1] - a[1]);
    for (let k = Math.floor(length / STEP) + 1; k * STEP <= length + span; k++) {
      const t = (k * STEP - length) / span;
      samples.push({ p: [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], s: k * STEP });
    }
    length += span;
  }
  return { samples, length };
}

function inside(point, shapes) {
  return shapes.some((lines) => {
    let winding = 0;
    for (const { points } of lines) {
      for (let i = 0; i < points.length; i++) {
        const [x1, y1] = points[i];
        const [x2, y2] = points[(i + 1) % points.length];
        if (y1 <= point[1] === y2 <= point[1]) continue;
        if (x1 + ((point[1] - y1) * (x2 - x1)) / (y2 - y1) > point[0]) winding += y2 > y1 ? 1 : -1;
      }
    }
    return winding !== 0;
  });
}

export function tightGaps(svg, width = STROKE_16) {
  const drawn = svg.replace(/<mask[\s\S]*?<\/mask>/g, '');
  const strokes = [];
  const filled = [];
  const found = [];
  for (const group of drawn.matchAll(/<g fill="currentColor">([\s\S]*?)<\/g>|<(path|circle)([^>]*?)\/?>/g)) {
    const elements = group[1] === undefined ? [[group[2], group[3], false]] : [...group[1].matchAll(/<(path|circle)([^>]*?)\/?>/g)].map((m) => [m[1], m[2], true]);
    for (const [tag, raw, grouped] of elements) {
      const a = attributes(raw);
      const lines = elementLines(tag, a);
      const solid = a.fill === 'currentColor' || (grouped && a.fill !== 'none');
      if (solid) filled.push(lines);
      if (a.stroke === 'none') continue;
      if (tag === 'circle' && !solid && 2 * Number(a.r) - width < MIN_GAP) found.push(`a counter under ${MIN_GAP} px in the circle at ${a.cx} ${a.cy}`);
      for (const line of lines) strokes.push({ ...walkStroke(line.points), closed: line.closed });
    }
  }
  const apart = (stroke, i, j) => {
    const d = Math.abs(stroke.samples[i].s - stroke.samples[j].s);
    return stroke.closed ? Math.min(d, stroke.length - d) : d;
  };
  for (const [first, a] of strokes.entries()) {
    for (const [second, b] of strokes.entries()) {
      const nearest = a.samples.map(({ p }, i) => {
        let best = null;
        for (let j = 0; j < b.samples.length; j++) {
          if (first === second && apart(a, i, j) <= 2 * JOINT_REACH) continue;
          const d = Math.hypot(p[0] - b.samples[j].p[0], p[1] - b.samples[j].p[1]);
          if (!best || d < best.d) best = { d, q: b.samples[j].p };
        }
        return best;
      });
      const meetings = nearest.flatMap((n, i) => (n && n.d <= MEETING ? [i] : []));
      let run = [];
      for (let i = 0; i <= a.samples.length; i++) {
        const n = nearest[i];
        const tight = n && n.d < width + MIN_GAP - 0.005
          && !meetings.some((m) => apart(a, i, m) <= JOINT_REACH)
          && !inside([(a.samples[i].p[0] + n.q[0]) / 2, (a.samples[i].p[1] + n.q[1]) / 2], filled);
        if (tight) {
          run.push({ p: a.samples[i].p, q: n.q, d: n.d });
          continue;
        }
        if (run.length) {
          const along = (run.length - 1) * STEP;
          const across = Math.max(...run.map((r) => Math.hypot(r.q[0] - run[0].q[0], r.q[1] - run[0].q[1])));
          if (along > MAX_RUN && across > MAX_RUN) {
            const middle = run[run.length >> 1];
            const gap = Math.min(...run.map((r) => r.d)) - width;
            found.push(`strokes ${gap.toFixed(2)} px apart for ${along.toFixed(1)} px near ${middle.p.map((v) => v.toFixed(1)).join(' ')}`);
          }
        }
        run = [];
      }
    }
  }
  return [...new Set(found)];
}

export function lintSmall(svg) {
  const problems = [];
  const root = svg.match(/<svg[^>]*>/)?.[0] ?? '';
  const a = attributes(root);
  if (a.viewBox !== '0 0 16 16') problems.push('viewBox is not 0 0 16 16');
  if (a['stroke-width'] !== '1.75') problems.push('stroke is not 1.75');
  if (a['stroke-linecap'] !== 'round' || a['stroke-linejoin'] !== 'round') problems.push('caps and joins are not round');
  if (DECIMALS.test(svg)) problems.push('more than 2 decimals');
  const drawn = svg.replace(/<mask[\s\S]*?<\/mask>/g, '');
  if ([...drawn.matchAll(/\sstroke-width="([^"]+)"/g)].some((m) => m[1] !== '1.75')) problems.push('a second stroke width');
  for (const [, d] of svg.matchAll(/\sd="([^"]+)"/g)) {
    for (const [, radii] of d.matchAll(/[Aa]([^a-zA-Z]+)/g)) {
      const values = radii.trim().split(/[\s,]+/).map(Number);
      for (let i = 0; i + 6 < values.length; i += 7) if (values[i] !== values[i + 1]) problems.push('an elliptical arc');
    }
  }
  if (/<ellipse|\sry="/.test(svg)) problems.push('an ellipse');
  for (const m of drawn.matchAll(/<(path|circle)([^>]*?)\/?>/g)) {
    for (const line of elementLines(m[1], attributes(m[2]))) {
      if (line.points.some((p) => p.some((v) => v < 1.98 || v > 14.02))) problems.push('geometry outside the 2 px margin');
    }
  }
  return [...new Set(problems)];
}
