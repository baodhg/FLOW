#!/usr/bin/env node
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';

const GLB_MAGIC = 0x46546c67;
const JSON_CHUNK = 0x4e4f534a;
const TRIANGLES = 4;
const WELD = 1e-5;
const AXIS_ALIGNMENT = 1 - 1e-4;
const PLANE_TOLERANCE = 1.5e-3;
const MIN_OVERLAP_AREA = 1e-5;
const BURIED_FRACTION = 0.98;
const UV_TOLERANCE = 1e-4;
const FLAT_SHELL = 1e-3;
const AXIS_NAMES = ['x', 'y', 'z'];
export const DEFAULT_IGNORE = /(^|[_.-])(collision|col|ucx)([_.-]|$)/i;
const READERS = {
  5120: (b, o) => b.readInt8(o),
  5121: (b, o) => b.readUInt8(o),
  5122: (b, o) => b.readInt16LE(o),
  5123: (b, o) => b.readUInt16LE(o),
  5125: (b, o) => b.readUInt32LE(o),
  5126: (b, o) => b.readFloatLE(o),
};
const SIZES = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
const NORMALIZE = { 5120: (v) => Math.max(v / 127, -1), 5121: (v) => v / 255, 5122: (v) => Math.max(v / 32767, -1), 5123: (v) => v / 65535 };
const WIDTHS = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };

export function readGlb(buffer) {
  if (buffer.length < 20 || buffer.readUInt32LE(0) !== GLB_MAGIC) throw new Error('not a GLB file');
  const jsonLength = buffer.readUInt32LE(12);
  if (buffer.readUInt32LE(16) !== JSON_CHUNK) throw new Error('not a GLB file: no JSON chunk');
  const gltf = JSON.parse(buffer.subarray(20, 20 + jsonLength).toString('utf8'));
  const binStart = 20 + jsonLength;
  const bin = buffer.length >= binStart + 8 ? buffer.subarray(binStart + 8, binStart + 8 + buffer.readUInt32LE(binStart)) : Buffer.alloc(0);
  return { gltf, bin };
}

function readAccessor(gltf, bin, index) {
  const accessor = gltf.accessors[index];
  const width = WIDTHS[accessor.type];
  const raw = READERS[accessor.componentType];
  if (accessor.bufferView === undefined || !raw) return null;
  const scale = accessor.normalized ? NORMALIZE[accessor.componentType] : null;
  const read = scale ? (b, o) => scale(raw(b, o)) : raw;
  const view = gltf.bufferViews[accessor.bufferView];
  const size = SIZES[accessor.componentType];
  const stride = view.byteStride ?? size * width;
  const start = (view.byteOffset ?? 0) + (accessor.byteOffset ?? 0);
  const out = new Array(accessor.count);
  for (let item = 0; item < accessor.count; item += 1) {
    const base = start + item * stride;
    if (width === 1) out[item] = read(bin, base);
    else {
      const value = new Array(width);
      for (let c = 0; c < width; c += 1) value[c] = read(bin, base + c * size);
      out[item] = value;
    }
  }
  return out;
}

const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];

function multiply(a, b) {
  const out = new Array(16).fill(0);
  for (let col = 0; col < 4; col += 1) {
    for (let row = 0; row < 4; row += 1) {
      let sum = 0;
      for (let k = 0; k < 4; k += 1) sum += a[k * 4 + row] * b[col * 4 + k];
      out[col * 4 + row] = sum;
    }
  }
  return out;
}

function localMatrix(node) {
  if (node.matrix) return node.matrix;
  const [tx, ty, tz] = node.translation ?? [0, 0, 0];
  const [x, y, z, w] = node.rotation ?? [0, 0, 0, 1];
  const [sx, sy, sz] = node.scale ?? [1, 1, 1];
  return [
    (1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * w) * sx, 2 * (x * z - y * w) * sx, 0,
    2 * (x * y - z * w) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * w) * sy, 0,
    2 * (x * z + y * w) * sz, 2 * (y * z - x * w) * sz, (1 - 2 * (x * x + y * y)) * sz, 0,
    tx, ty, tz, 1,
  ];
}

function determinant(m) {
  return m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9]) + m[8] * (m[1] * m[6] - m[2] * m[5]);
}

function transform(m, [x, y, z]) {
  return [m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]];
}

function meshNodes(gltf) {
  const nodes = gltf.nodes ?? [];
  const children = new Set(nodes.flatMap((node) => node.children ?? []));
  const scene = gltf.scenes?.[gltf.scene ?? 0];
  const roots = scene?.nodes ?? nodes.map((_, i) => i).filter((i) => !children.has(i));
  const found = [];
  const visit = (index, parent, root) => {
    const node = nodes[index];
    if (!node) return;
    const world = multiply(parent, localMatrix(node));
    if (node.mesh !== undefined) found.push({ index, node, world, root });
    for (const child of node.children ?? []) visit(child, world, root);
  };
  for (const root of roots) visit(root, IDENTITY, root);
  return found;
}

function partGeometry(gltf, bin, mesh) {
  const triangles = [];
  const uvSets = [];
  for (const primitive of mesh.primitives) {
    if ((primitive.mode ?? TRIANGLES) !== TRIANGLES || primitive.attributes.POSITION === undefined) continue;
    const positions = readAccessor(gltf, bin, primitive.attributes.POSITION);
    if (!positions) continue;
    const indices = primitive.indices === undefined ? positions.map((_, i) => i) : readAccessor(gltf, bin, primitive.indices);
    if (!indices) continue;
    for (let i = 0; i + 2 < indices.length; i += 3) triangles.push([positions[indices[i]], positions[indices[i + 1]], positions[indices[i + 2]]]);
    for (const [name, accessor] of Object.entries(primitive.attributes)) {
      if (!name.startsWith('TEXCOORD_')) continue;
      const uvs = readAccessor(gltf, bin, accessor);
      if (uvs) uvSets.push({ name, uvs });
    }
  }
  return { triangles, uvSets };
}

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

export function shellReport(triangles) {
  const ids = new Map();
  const vertexId = (p) => {
    const key = `${Math.round(p[0] / WELD)},${Math.round(p[1] / WELD)},${Math.round(p[2] / WELD)}`;
    if (!ids.has(key)) ids.set(key, ids.size);
    return ids.get(key);
  };
  const edges = new Map();
  const faces = [];
  let degenerate = 0;
  triangles.forEach((triangle) => {
    const [a, b, c] = triangle.map(vertexId);
    const area = Math.hypot(...cross(sub(triangle[1], triangle[0]), sub(triangle[2], triangle[0])));
    if (a === b || b === c || a === c || area < 1e-12) {
      degenerate += 1;
      return;
    }
    const face = faces.length;
    faces.push(triangle);
    for (const [from, to] of [[a, b], [b, c], [c, a]]) {
      const key = from < to ? `${from}:${to}` : `${to}:${from}`;
      if (!edges.has(key)) edges.set(key, []);
      edges.get(key).push({ face, forward: from < to });
    }
  });
  const parent = faces.map((_, i) => i);
  const find = (i) => {
    while (parent[i] !== i) {
      parent[i] = parent[parent[i]];
      i = parent[i];
    }
    return i;
  };
  let flipped = 0;
  let nonManifold = 0;
  const openFaces = new Set();
  for (const uses of edges.values()) {
    if (uses.length > 2) nonManifold += 1;
    if (uses.length !== 2) {
      for (const use of uses) openFaces.add(use.face);
      continue;
    }
    parent[find(uses[1].face)] = find(uses[0].face);
    if (uses[0].forward === uses[1].forward) {
      flipped += 1;
      openFaces.add(uses[0].face);
      openFaces.add(uses[1].face);
    }
  }
  const shells = new Map();
  faces.forEach((_, i) => {
    const root = find(i);
    if (!shells.has(root)) shells.set(root, { faces: [], closed: true });
    const shell = shells.get(root);
    shell.faces.push(i);
    if (openFaces.has(i)) shell.closed = false;
  });
  const measured = [];
  for (const shell of shells.values()) {
    if (!shell.closed) continue;
    let volume = 0;
    let area = 0;
    const lo = [Infinity, Infinity, Infinity];
    const hi = [-Infinity, -Infinity, -Infinity];
    for (const i of shell.faces) {
      const [a, b, c] = faces[i];
      volume += dot(a, cross(b, c)) / 6;
      area += Math.hypot(...cross(sub(b, a), sub(c, a))) / 2;
      for (const p of faces[i]) for (let k = 0; k < 3; k += 1) {
        lo[k] = Math.min(lo[k], p[k]);
        hi[k] = Math.max(hi[k], p[k]);
      }
    }
    measured.push({ volume, area, lo, hi, triangles: shell.faces.length });
  }
  const encloses = (outer, inner) => outer.volume > -inner.volume && [0, 1, 2].every((k) => outer.lo[k] <= inner.lo[k] && outer.hi[k] >= inner.hi[k]);
  const insideOut = measured.filter(
    (shell) => shell.volume < 0 && -shell.volume >= FLAT_SHELL * shell.area ** 1.5 && !measured.some((other) => other !== shell && other.volume > 0 && encloses(other, shell)),
  );
  const closed = measured.length;
  return { flipped, nonManifold, degenerate, shells: shells.size, closed, insideOut };
}

function signedArea(polygon) {
  let total = 0;
  for (let i = 0; i < polygon.length; i += 1) {
    const [x0, y0] = polygon[i];
    const [x1, y1] = polygon[(i + 1) % polygon.length];
    total += x0 * y1 - x1 * y0;
  }
  return total / 2;
}

function axisFace(triangle) {
  const normal = cross(sub(triangle[1], triangle[0]), sub(triangle[2], triangle[0]));
  const length = Math.hypot(...normal);
  if (length < 1e-12) return null;
  const axis = normal.findIndex((component) => Math.abs(component) / length >= AXIS_ALIGNMENT);
  if (axis < 0) return null;
  const [p, q] = [(axis + 1) % 3, (axis + 2) % 3];
  const polygon = triangle.map((point) => [point[p], point[q]]);
  if (signedArea(polygon) < 0) polygon.reverse();
  return { axis, sign: Math.sign(normal[axis]), coord: (triangle[0][axis] + triangle[1][axis] + triangle[2][axis]) / 3, polygon, p, q };
}

function clipByEdge(polygon, [ax, ay], [bx, by]) {
  const side = ([x, y]) => (bx - ax) * (y - ay) - (by - ay) * (x - ax);
  const output = [];
  for (let i = 0; i < polygon.length; i += 1) {
    const current = polygon[i];
    const previous = polygon[(i + polygon.length - 1) % polygon.length];
    const cs = side(current);
    const ps = side(previous);
    if (cs >= 0 !== ps >= 0) {
      const t = ps / (ps - cs);
      output.push([previous[0] + (current[0] - previous[0]) * t, previous[1] + (current[1] - previous[1]) * t]);
    }
    if (cs >= 0) output.push(current);
  }
  return output;
}

function clipPolygon(subject, convex) {
  let polygon = subject;
  for (let i = 0; i < convex.length && polygon.length > 0; i += 1) polygon = clipByEdge(polygon, convex[i], convex[(i + 1) % convex.length]);
  return polygon.length < 3 ? [] : polygon;
}

function components(triangles) {
  const ids = new Map();
  const parent = [];
  const find = (i) => {
    while (parent[i] !== i) {
      parent[i] = parent[parent[i]];
      i = parent[i];
    }
    return i;
  };
  const vertexId = (p) => {
    const key = `${Math.round(p[0] / WELD)},${Math.round(p[1] / WELD)},${Math.round(p[2] / WELD)}`;
    if (!ids.has(key)) {
      ids.set(key, parent.length);
      parent.push(parent.length);
    }
    return ids.get(key);
  };
  const firsts = triangles.map(([a, b, c]) => {
    const [ia, ib, ic] = [vertexId(a), vertexId(b), vertexId(c)];
    parent[find(ib)] = find(ia);
    parent[find(ic)] = find(ia);
    return ia;
  });
  return firsts.map((first) => find(first));
}

export function coplanarOverlaps(placements) {
  const faces = [];
  placements.forEach(({ label, triangles }, owner) => {
    const ids = components(triangles);
    triangles.forEach((triangle, i) => {
      const face = axisFace(triangle);
      if (face) faces.push({ ...face, label, component: `${owner}:${ids[i]}` });
    });
  });
  faces.sort((a, b) => a.axis - b.axis || a.sign - b.sign || a.coord - b.coord);
  const planes = new Map();
  for (const face of faces) {
    const key = `${face.axis}:${face.sign}:${Math.round(face.coord / PLANE_TOLERANCE)}`;
    if (!planes.has(key)) planes.set(key, []);
    planes.get(key).push(face);
  }
  const opposite = (face) => {
    const bucket = Math.round(face.coord / PLANE_TOLERANCE);
    return [-1, 0, 1]
      .flatMap((step) => planes.get(`${face.axis}:${-face.sign}:${bucket + step}`) ?? [])
      .filter((other) => Math.abs(other.coord - face.coord) <= PLANE_TOLERANCE);
  };
  const overlaps = [];
  for (let i = 0; i < faces.length; i += 1) {
    const face = faces[i];
    for (let j = i + 1; j < faces.length; j += 1) {
      const other = faces[j];
      if (other.axis !== face.axis || other.sign !== face.sign || other.coord - face.coord > PLANE_TOLERANCE) break;
      const polygon = clipPolygon(face.polygon, other.polygon);
      const area = Math.abs(signedArea(polygon));
      if (area < MIN_OVERLAP_AREA) continue;
      let covered = 0;
      for (const cover of opposite(face)) {
        if (cover.component === face.component || cover.component === other.component) continue;
        covered += Math.abs(signedArea(clipPolygon(polygon, cover.polygon)));
        if (covered >= area * BURIED_FRACTION) break;
      }
      if (covered >= area * BURIED_FRACTION) continue;
      overlaps.push({ axis: AXIS_NAMES[face.axis], sign: face.sign > 0 ? '+' : '-', coord: face.coord, area, labels: [face.label, other.label] });
    }
  }
  return overlaps;
}

export function auditGlb(buffer, { maxTriangles, strictUv = false, assembled = false, ignore = DEFAULT_IGNORE } = {}) {
  const { gltf, bin } = readGlb(buffer);
  const errors = [];
  const warnings = [];
  const byPart = new Map();
  meshNodes(gltf).forEach(({ index, node, world, root }) => {
    const mesh = gltf.meshes[node.mesh];
    const meshName = node.name ?? mesh.name ?? `node${index}`;
    if (ignore && ignore.test(meshName)) return;
    const rootNode = gltf.nodes[root];
    const name = rootNode.name ?? meshName;
    const { triangles, uvSets } = partGeometry(gltf, bin, mesh);
    if (!byPart.has(name)) byPart.set(name, { name, triangles: [] });
    const mirrored = determinant(world) < 0;
    byPart.get(name).triangles.push(...triangles.map((t) => (mirrored ? [t[0], t[2], t[1]] : t).map((p) => transform(world, p))));
    const shells = shellReport(triangles);
    const where = meshName === name ? name : `${name}/${meshName}`;
    if (shells.flipped) errors.push({ kind: 'flipped-winding', part: where, edges: shells.flipped, message: `${shells.flipped} edges shared by faces wound the same way; a face points the wrong way and renders black or vanishes` });
    for (const shell of shells.insideOut) errors.push({ kind: 'inside-out', part: where, volume: shell.volume, message: `closed shell of ${shell.triangles} triangles has negative volume ${shell.volume.toFixed(4)} m³; every face points inward` });
    if (shells.nonManifold) warnings.push({ kind: 'non-manifold', part: where, edges: shells.nonManifold, message: `${shells.nonManifold} edges shared by more than two faces; shells touching them are not checked for inside-out` });
    if (shells.degenerate) warnings.push({ kind: 'degenerate', part: where, triangles: shells.degenerate, message: `${shells.degenerate} zero-area triangles` });
    for (const { name: set, uvs } of uvSets) {
      const outside = uvs.filter(([u, v]) => u < -UV_TOLERANCE || v < -UV_TOLERANCE || u > 1 + UV_TOLERANCE || v > 1 + UV_TOLERANCE).length;
      if (outside) (strictUv ? errors : warnings).push({ kind: 'uv-range', part: where, set, vertices: outside, message: `${outside} ${set} coordinates fall outside 0..1` });
    }
  });
  const parts = [...byPart.values()].map(({ name, triangles }) => ({ name, triangles: triangles.length }));
  const placements = [...byPart.values()].map(({ name, triangles }) => ({ label: name, triangles }));
  const groups = assembled ? [placements] : placements.map((placement) => [placement]);
  const overlaps = groups.flatMap((group) => coplanarOverlaps(group));
  const pairs = new Map();
  for (const overlap of overlaps) {
    const labels = [...new Set(overlap.labels)].sort();
    const key = labels.join('|');
    const entry = pairs.get(key) ?? { kind: 'coplanar', parts: labels, count: 0, largest: overlap };
    entry.count += 1;
    if (overlap.area > entry.largest.area) entry.largest = overlap;
    pairs.set(key, entry);
  }
  for (const entry of pairs.values()) {
    const { largest } = entry;
    errors.push({
      kind: 'coplanar',
      parts: entry.parts,
      overlaps: entry.count,
      message: `${entry.count} overlapping faces in one plane (z-fighting), largest ${(largest.area * 1e4).toFixed(1)} cm² on ${largest.sign}${largest.axis} at ${largest.coord.toFixed(4)} in ${entry.parts.join(' and ')}`,
    });
  }
  const total = parts.reduce((sum, part) => sum + part.triangles, 0);
  if (maxTriangles !== undefined && total > maxTriangles) errors.push({ kind: 'budget', triangles: total, limit: maxTriangles, message: `${total} triangles over the budget of ${maxTriangles}` });
  return { triangles: total, parts, errors, warnings };
}

function parseArgs(argv) {
  const options = { files: [], json: false, strictUv: false, assembled: false, ignore: DEFAULT_IGNORE };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--json') options.json = true;
    else if (arg === '--strict-uv') options.strictUv = true;
    else if (arg === '--assembled') options.assembled = true;
    else if (arg === '--ignore') options.ignore = argv[++i] ? new RegExp(argv[i], 'i') : null;
    else if (arg === '--max-tris') {
      const value = argv[++i];
      if (!/^\d+$/.test(value ?? '') || Number(value) <= 0) throw new Error(`--max-tris needs a positive whole number, got ${value ?? 'nothing'}`);
      options.maxTriangles = Number(value);
    }
    else options.files.push(arg);
  }
  return options;
}

function main(argv) {
  let options;
  try {
    options = parseArgs(argv);
  } catch (error) {
    process.stderr.write(`${error.message}\n`);
    return 2;
  }
  if (!options.files.length) {
    process.stderr.write('usage: glb_audit.mjs <model.glb>... [--max-tris N] [--strict-uv] [--assembled] [--ignore REGEX] [--json]\n');
    return 2;
  }
  const reports = [];
  for (const file of options.files) {
    try {
      reports.push({ file, ...auditGlb(fs.readFileSync(file), options) });
    } catch (error) {
      process.stderr.write(`${file}: ${error.message}\n`);
      return 2;
    }
  }
  if (options.json) process.stdout.write(`${JSON.stringify(reports.length === 1 ? reports[0] : reports, null, 2)}\n`);
  else {
    for (const report of reports) {
      process.stdout.write(`${report.file}: ${report.triangles} triangles in ${report.parts.length} parts\n`);
      for (const issue of report.errors) process.stdout.write(`  error ${issue.kind} ${issue.part ?? issue.parts?.join(', ') ?? ''}: ${issue.message}\n`);
      for (const issue of report.warnings) process.stdout.write(`  warn  ${issue.kind} ${issue.part ?? ''}: ${issue.message}\n`);
      if (!report.errors.length) process.stdout.write('  ok\n');
    }
  }
  return reports.some((report) => report.errors.length) ? 1 : 0;
}

if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
