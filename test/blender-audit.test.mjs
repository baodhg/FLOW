import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { auditGlb } from '../skills/blender-craft/scripts/glb_audit.mjs';

const AUDIT = path.resolve(import.meta.dirname, '..', 'skills', 'blender-craft', 'scripts', 'glb_audit.mjs');

const CUBE_FACES = [
  [0, 3, 2, 1],
  [4, 5, 6, 7],
  [0, 1, 5, 4],
  [2, 3, 7, 6],
  [1, 2, 6, 5],
  [0, 4, 7, 3],
];

function box([cx, cy, cz], [sx, sy, sz], { flipAll = false, flipOne = false } = {}) {
  const corners = [];
  for (const [x, y, z] of [[-1, -1, -1], [1, -1, -1], [1, 1, -1], [-1, 1, -1], [-1, -1, 1], [1, -1, 1], [1, 1, 1], [-1, 1, 1]]) {
    corners.push([cx + (x * sx) / 2, cy + (y * sy) / 2, cz + (z * sz) / 2]);
  }
  const positions = [];
  const uvs = [];
  CUBE_FACES.forEach((quad, face) => {
    let tris = [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]];
    if (flipAll || (flipOne && face === 0)) tris = tris.map(([a, b, c]) => [a, c, b]);
    for (const tri of tris) for (const corner of tri) {
      positions.push(corners[corner]);
      uvs.push([0.5, 0.5]);
    }
  });
  return { positions, uvs };
}

function glb(parts) {
  const chunks = [];
  const bufferViews = [];
  const accessors = [];
  let offset = 0;
  const add = (values, type, quantised = false) => {
    const flat = values.flat();
    const bytes = Buffer.alloc(flat.length * 4);
    flat.forEach((value, i) => (quantised ? bytes.writeUInt16LE(Math.round(value * 65535), i * 2) : bytes.writeFloatLE(value, i * 4)));
    bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: bytes.length });
    accessors.push({ bufferView: bufferViews.length - 1, componentType: quantised ? 5123 : 5126, count: values.length, type, ...(quantised ? { normalized: true } : {}) });
    chunks.push(bytes);
    offset += bytes.length;
    return accessors.length - 1;
  };
  const meshes = [];
  const nodes = [];
  for (const part of parts) {
    const attributes = { POSITION: add(part.positions, 'VEC3') };
    if (part.uvs) attributes.TEXCOORD_0 = add(part.uvs, 'VEC2', part.quantised);
    meshes.push({ name: part.name, primitives: [{ attributes }] });
    nodes.push({ name: part.name, mesh: meshes.length - 1, ...(part.node ?? {}) });
  }
  parts.forEach((part, i) => {
    if (!part.parent) return;
    const owner = nodes.find((node) => node.name === part.parent);
    owner.children = [...(owner.children ?? []), i];
  });
  const roots = parts.map((part, i) => (part.parent ? -1 : i)).filter((i) => i >= 0);
  const bin = Buffer.concat(chunks);
  const json = {
    asset: { version: '2.0' },
    scene: 0,
    scenes: [{ nodes: roots }],
    nodes,
    meshes,
    accessors,
    bufferViews,
    buffers: [{ byteLength: bin.length }],
  };
  const pad = (buffer, fill) => Buffer.concat([buffer, Buffer.alloc((4 - (buffer.length % 4)) % 4, fill)]);
  const jsonChunk = pad(Buffer.from(JSON.stringify(json)), 0x20);
  const binChunk = pad(bin, 0);
  const header = Buffer.alloc(12);
  header.writeUInt32LE(0x46546c67, 0);
  header.writeUInt32LE(2, 4);
  header.writeUInt32LE(12 + 8 + jsonChunk.length + 8 + binChunk.length, 8);
  const chunkHeader = (length, type) => {
    const b = Buffer.alloc(8);
    b.writeUInt32LE(length, 0);
    b.writeUInt32LE(type, 4);
    return b;
  };
  return Buffer.concat([header, chunkHeader(jsonChunk.length, 0x4e4f534a), jsonChunk, chunkHeader(binChunk.length, 0x004e4942), binChunk]);
}

const kinds = (report) => report.errors.map((issue) => issue.kind).sort();

test('a closed box with outward faces passes and its triangles are counted', () => {
  const report = auditGlb(glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1]) }]));
  assert.deepEqual(report.errors, []);
  assert.equal(report.triangles, 12);
  assert.deepEqual(report.parts, [{ name: 'crate', triangles: 12 }]);
});

test('a box whose faces all point inward is reported as inside out', () => {
  const report = auditGlb(glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1], { flipAll: true }) }]));
  assert.deepEqual(kinds(report), ['inside-out']);
  assert.equal(report.errors[0].part, 'crate');
});

test('one face wound against its neighbours is reported as flipped winding', () => {
  const report = auditGlb(glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1], { flipOne: true }) }]));
  assert.ok(kinds(report).includes('flipped-winding'), JSON.stringify(report.errors));
});

test('a mirrored node does not make a correct mesh look inside out', () => {
  const report = auditGlb(glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1]), node: { scale: [-1, 1, 1] } }]));
  assert.deepEqual(report.errors, []);
});

test('two boxes whose top faces lie in the same plane and overlap are reported as z-fighting in an assembled scene', () => {
  const report = auditGlb(
    glb([
      { name: 'slab', ...box([0, 0, 0.5], [2, 2, 1]) },
      { name: 'trim', ...box([0, 0, 0.75], [1, 1, 0.5]) },
    ]),
    { assembled: true },
  );
  const coplanar = report.errors.filter((issue) => issue.kind === 'coplanar');
  assert.ok(coplanar.length > 0, JSON.stringify(report.errors));
  assert.deepEqual(coplanar[0].parts.sort(), ['slab', 'trim']);
});

test('a box resting on another touches only by opposite faces and passes', () => {
  const report = auditGlb(
    glb([
      { name: 'base', ...box([0, 0, 0.5], [2, 2, 1]) },
      { name: 'top', ...box([0, 0, 1.25], [1, 1, 0.5]) },
    ]),
  );
  assert.deepEqual(report.errors, []);
});

test('node translation places parts in the world before comparing planes', () => {
  const report = auditGlb(
    glb([
      { name: 'slab', ...box([0, 0, 0.5], [2, 2, 1]) },
      { name: 'trim', ...box([0, 0, 0], [1, 1, 0.5]), node: { translation: [0, 0, 0.75] } },
    ]),
    { assembled: true },
  );
  assert.ok(kinds(report).includes('coplanar'));
});

test('separate parts of a kit stacked at the origin are not compared with each other by default', () => {
  const report = auditGlb(
    glb([
      { name: 'chair_a', ...box([0, 0, 0.5], [1, 1, 1]) },
      { name: 'chair_b', ...box([0, 0, 0.5], [1, 1, 1]) },
    ]),
  );
  assert.deepEqual(report.errors, []);
  assert.deepEqual(report.parts.map((part) => part.name), ['chair_a', 'chair_b']);
});

test('meshes nested under one object belong to that part and are compared with each other', () => {
  const report = auditGlb(
    glb([
      { name: 'desk', ...box([0, 0, 0.5], [2, 2, 1]) },
      { name: 'desk_trim', parent: 'desk', ...box([0, 0, 0.75], [1, 1, 0.5]) },
    ]),
  );
  assert.deepEqual(report.parts, [{ name: 'desk', triangles: 24 }]);
  assert.deepEqual(kinds(report), ['coplanar']);
  assert.deepEqual(report.errors[0].parts, ['desk']);
});

test('collision helpers are left out of the audit', () => {
  const report = auditGlb(
    glb([
      { name: 'desk', ...box([0, 0, 0.5], [2, 2, 1]) },
      { name: 'desk__collision_main', parent: 'desk', ...box([0, 0, 0.5], [2, 2, 1], { flipAll: true }) },
    ]),
  );
  assert.deepEqual(report.errors, []);
  assert.equal(report.triangles, 12);
});

test('the inner wall of a hollow box points inward on purpose and passes', () => {
  const outer = box([0, 0, 0], [2, 2, 2]);
  const inner = box([0, 0, 0], [1, 1, 1], { flipAll: true });
  const report = auditGlb(glb([{ name: 'tank', positions: [...outer.positions, ...inner.positions], uvs: [...outer.uvs, ...inner.uvs] }]));
  assert.deepEqual(report.errors, []);
});

test('a block inside the same part can hide an overlap the way a wall hides a buried trim', () => {
  const slab = box([0, 0, 0.5], [2, 2, 1]);
  const trim = box([0, 0, 0.75], [1, 1, 0.5]);
  const cap = box([0, 0, 1.25], [1.2, 1.2, 0.5]);
  const report = auditGlb(glb([{ name: 'pier', positions: [...slab.positions, ...trim.positions, ...cap.positions], uvs: [...slab.uvs, ...trim.uvs, ...cap.uvs] }]));
  assert.deepEqual(report.errors, []);
});

test('a mirrored part is placed with its faces still pointing outward when planes are compared', () => {
  const fighting = auditGlb(
    glb([
      { name: 'slab', ...box([0, 0, 0.5], [2, 2, 1]) },
      { name: 'trim', ...box([0, 0, 0.75], [1, 1, 0.5]), node: { scale: [-1, 1, 1] } },
    ]),
    { assembled: true },
  );
  assert.ok(kinds(fighting).includes('coplanar'), JSON.stringify(fighting.errors));
  const resting = auditGlb(
    glb([
      { name: 'base', ...box([0, 0, 0.5], [2, 2, 1]) },
      { name: 'top', ...box([0, 0, 1.25], [1, 1, 0.5]), node: { scale: [-1, 1, 1] } },
    ]),
    { assembled: true },
  );
  assert.deepEqual(resting.errors, []);
});

test('an edge shared by more than two faces is reported instead of silently skipping the shell checks', () => {
  const left = box([0, 0, 0], [1, 1, 1], { flipAll: true });
  const right = box([1, 1, 0], [1, 1, 1]);
  const report = auditGlb(glb([{ name: 'pair', positions: [...left.positions, ...right.positions], uvs: [...left.uvs, ...right.uvs] }]));
  assert.ok(report.warnings.some((issue) => issue.kind === 'non-manifold'), JSON.stringify(report));
});

test('quantised texture coordinates are read in 0..1', () => {
  const part = { name: 'crate', ...box([0, 0, 0], [1, 1, 1]), quantised: true };
  part.uvs = part.uvs.map(() => [0.9, 0.1]);
  assert.deepEqual(auditGlb(glb([part])).warnings, []);
});

test('a model compressed with an extension the audit cannot read fails instead of passing empty', () => {
  const file = glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1]) }]);
  const length = file.readUInt32LE(12);
  const json = JSON.parse(file.subarray(20, 20 + length).toString());
  json.extensionsRequired = ['KHR_draco_mesh_compression'];
  json.extensionsUsed = ['KHR_draco_mesh_compression'];
  const text = Buffer.from(JSON.stringify(json));
  const padded = Buffer.concat([text, Buffer.alloc((4 - (text.length % 4)) % 4, 0x20)]);
  const header = Buffer.alloc(20);
  header.writeUInt32LE(0x46546c67, 0);
  header.writeUInt32LE(2, 4);
  header.writeUInt32LE(20 + padded.length + (file.length - 20 - length), 8);
  header.writeUInt32LE(padded.length, 12);
  header.writeUInt32LE(0x4e4f534a, 16);
  const rebuilt = Buffer.concat([header, padded, file.subarray(20 + length)]);
  assert.throws(() => auditGlb(rebuilt), /KHR_draco_mesh_compression/);
});

test('a mesh with no readable triangles is reported, not counted as clean', () => {
  const file = glb([{ name: 'crate', positions: [], uvs: [] }]);
  assert.deepEqual(auditGlb(file).warnings.map((issue) => issue.kind), ['empty']);
});

function concaveL() {
  const outline = [[-1, 0], [1, 0], [1, 0.5], [-0.5, 0.5], [-0.5, 2], [-1, 2]];
  const fan = [[3, 4, 5], [3, 5, 0], [3, 0, 1], [3, 1, 2]];
  const at = ([x, z], y) => [x, y, z];
  const triangles = [];
  for (const [a, b, c] of fan) {
    triangles.push([at(outline[a], -0.25), at(outline[b], -0.25), at(outline[c], -0.25)]);
    triangles.push([at(outline[a], 0.25), at(outline[c], 0.25), at(outline[b], 0.25)]);
  }
  outline.forEach((point, i) => {
    const next = outline[(i + 1) % outline.length];
    triangles.push([at(point, -0.25), at(next, 0.25), at(next, -0.25)]);
    triangles.push([at(point, -0.25), at(point, 0.25), at(next, 0.25)]);
  });
  const volume = triangles.reduce((sum, [a, b, c]) => sum + (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6, 0);
  const oriented = volume < 0 ? triangles.map(([a, b, c]) => [a, c, b]) : triangles;
  return { positions: oriented.flat(), uvs: oriented.flat().map(() => [0.5, 0.5]) };
}

test('an inside-out bolt beside a concave block is still reported even inside its bounding box', () => {
  const block = concaveL();
  assert.deepEqual(auditGlb(glb([{ name: 'bracket', ...block }])).errors, [], 'the L block alone is clean');
  const bolt = box([0.5, 0, 1.5], [0.2, 0.2, 0.2], { flipAll: true });
  const report = auditGlb(glb([{ name: 'bracket', positions: [...block.positions, ...bolt.positions], uvs: [...block.uvs, ...bolt.uvs] }]));
  assert.ok(kinds(report).includes('inside-out'), JSON.stringify(report));
});

test('a thin closed plate that points inward is reported', () => {
  const report = auditGlb(glb([{ name: 'glass', ...box([0, 0, 0], [2, 2, 0.005], { flipAll: true }) }]));
  assert.deepEqual(kinds(report), ['inside-out']);
});

test('a triangle budget turns an oversized model into an error', () => {
  const file = glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1]) }]);
  assert.deepEqual(auditGlb(file, { maxTriangles: 12 }).errors, []);
  assert.deepEqual(kinds(auditGlb(file, { maxTriangles: 11 })), ['budget']);
});

test('texture coordinates outside the image warn by default and fail when strict', () => {
  const part = { name: 'crate', ...box([0, 0, 0], [1, 1, 1]) };
  part.uvs = part.uvs.map((uv, i) => (i === 0 ? [1.5, 0.5] : uv));
  const file = glb([part]);
  const loose = auditGlb(file);
  assert.deepEqual(loose.errors, []);
  assert.deepEqual(loose.warnings.map((issue) => issue.kind), ['uv-range']);
  assert.deepEqual(kinds(auditGlb(file, { strictUv: true })), ['uv-range']);
});

test('the command exits non-zero on a broken model and prints the reason', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'audit-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const good = path.join(dir, 'good.glb');
  const bad = path.join(dir, 'bad.glb');
  fs.writeFileSync(good, glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1]) }]));
  fs.writeFileSync(bad, glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1], { flipAll: true }) }]));
  const ok = spawnSync(process.execPath, [AUDIT, good], { encoding: 'utf8' });
  assert.equal(ok.status, 0, ok.stderr);
  const fail = spawnSync(process.execPath, [AUDIT, bad], { encoding: 'utf8' });
  assert.equal(fail.status, 1);
  assert.match(fail.stdout + fail.stderr, /inside-out.*crate/);
  const json = spawnSync(process.execPath, [AUDIT, bad, '--json'], { encoding: 'utf8' });
  assert.equal(JSON.parse(json.stdout).errors[0].kind, 'inside-out');
});

test('a budget that is not a positive whole number is refused instead of ignored', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'audit-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, 'crate.glb');
  fs.writeFileSync(file, glb([{ name: 'crate', ...box([0, 0, 0], [1, 1, 1]) }]));
  for (const bad of [['--max-tris', '5k'], ['--max-tris'], ['--ignore'], ['--ignore', '--json']]) {
    const run = spawnSync(process.execPath, [AUDIT, file, ...bad], { encoding: 'utf8' });
    assert.equal(run.status, 2, bad.join(' '));
    assert.match(run.stderr, new RegExp(bad[0]));
  }
});

test('--ignore skips parts by name words, and the words are never read as a pattern', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'audit-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, 'desk.glb');
  fs.writeFileSync(file, glb([
    { name: 'desk', ...box([0, 0, 0.5], [2, 2, 1]) },
    { name: 'desk__helper_a', parent: 'desk', ...box([3, 0, 0.5], [1, 1, 1], { flipAll: true }) },
    { name: 'deskhelper', ...box([6, 0, 0.5], [1, 1, 1]) },
  ]));
  const skipped = spawnSync(process.execPath, [AUDIT, file, '--ignore', 'proxy,HELPER'], { encoding: 'utf8' });
  assert.equal(skipped.status, 0, skipped.stdout + skipped.stderr);
  const pattern = spawnSync(process.execPath, [AUDIT, file, '--ignore', 'help.*'], { encoding: 'utf8' });
  assert.equal(pattern.status, 1, 'a pattern must not match the word helper');
  assert.match(pattern.stdout, /inside-out.*desk/);
  assert.deepEqual(auditGlb(fs.readFileSync(file), { ignore: ['helper'] }).parts.map((p) => p.triangles), [12, 12]);
});

test('a file that is not a GLB is rejected with a clear message', (t) => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'audit-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const file = path.join(dir, 'x.glb');
  fs.writeFileSync(file, 'version https://git-lfs.github.com/spec/v1\n');
  const run = spawnSync(process.execPath, [AUDIT, file], { encoding: 'utf8' });
  assert.equal(run.status, 2);
  assert.match(run.stderr, /not a GLB/);
});
