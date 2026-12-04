import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { blenderArgs, findBlender } from '../skills/blender-craft/scripts/run_blender.mjs';

const SCRIPTS = path.resolve(import.meta.dirname, '..', 'skills', 'blender-craft', 'scripts');
const RUN = path.join(SCRIPTS, 'run_blender.mjs');

function tempDir(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'blender-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

function touch(file) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, '');
}

test('BLENDER_PATH wins over every installed copy', () => {
  assert.equal(findBlender({ env: { BLENDER_PATH: '/opt/b/blender' }, platform: 'darwin', roots: ['/nowhere'] }), '/opt/b/blender');
});

test('on macOS the newest Blender app bundle is chosen', (t) => {
  const apps = tempDir(t);
  for (const name of ['Blender-4.2.1.app', 'Blender-5.2.3.app', 'Blender-5.10.0.app']) touch(path.join(apps, name, 'Contents', 'MacOS', 'Blender'));
  assert.equal(findBlender({ env: {}, platform: 'darwin', roots: [apps] }), path.join(apps, 'Blender-5.10.0.app', 'Contents', 'MacOS', 'Blender'));
});

test('on Windows the newest Blender Foundation folder is chosen', (t) => {
  const root = tempDir(t);
  for (const name of ['Blender 4.2', 'Blender 5.2']) touch(path.join(root, name, 'blender.exe'));
  assert.equal(findBlender({ env: {}, platform: 'win32', roots: [root] }), path.join(root, 'Blender 5.2', 'blender.exe'));
});

test('with nothing installed the plain command name is left for PATH', () => {
  assert.equal(findBlender({ env: {}, platform: 'linux', roots: ['/nowhere'] }), 'blender');
});

test('Blender runs headless, without user add-ons, and fails on a Python error', () => {
  const args = blenderArgs('make.py', ['out.blend'], { open: 'kit.blend' });
  const quiet = ['--python-expr', 'import sys; sys.dont_write_bytecode = True'];
  assert.deepEqual(args, ['-b', 'kit.blend', '--factory-startup', '--python-exit-code', '3', ...quiet, '-P', 'make.py', '--', 'out.blend']);
  assert.deepEqual(blenderArgs('make.py', []), ['-b', '--factory-startup', '--python-exit-code', '3', ...quiet, '-P', 'make.py', '--']);
});

test('a missing Blender is reported with how to point at it', () => {
  const run = spawnSync(process.execPath, [RUN, 'x.py'], { encoding: 'utf8', env: { ...process.env, BLENDER_PATH: path.join(os.tmpdir(), 'no-such-blender') } });
  assert.equal(run.status, 127);
  assert.match(run.stderr, /BLENDER_PATH/);
});

const blender = findBlender();
const hasBlender = spawnSync(blender, ['--version'], { encoding: 'utf8' }).status === 0;

test('a Python error inside Blender makes the run fail', { skip: !hasBlender && 'Blender is not installed' }, (t) => {
  const dir = tempDir(t);
  const script = path.join(dir, 'boom.py');
  fs.writeFileSync(script, 'raise RuntimeError("boom")\n');
  const run = spawnSync(process.execPath, [RUN, script], { encoding: 'utf8' });
  assert.equal(run.status, 3, run.stdout + run.stderr);
});

test('render_views writes one picture per view of the chosen object', { skip: !hasBlender && 'Blender is not installed', timeout: 180000 }, (t) => {
  const dir = tempDir(t);
  const blend = path.join(dir, 'cube.blend');
  const make = path.join(dir, 'make.py');
  fs.writeFileSync(
    make,
    ['import bpy, sys', 'out = sys.argv[sys.argv.index("--") + 1]', 'bpy.ops.mesh.primitive_cube_add(size=1)', 'bpy.context.object.name = "crate"', 'bpy.ops.wm.save_as_mainfile(filepath=out)', ''].join('\n'),
  );
  assert.equal(spawnSync(process.execPath, [RUN, make, '--', blend], { encoding: 'utf8' }).status, 0);
  const prefix = path.join(dir, 'crate');
  const run = spawnSync(process.execPath, [RUN, path.join(SCRIPTS, 'render_views.py'), '--', blend, 'crate', prefix, '--size', '160'], { encoding: 'utf8' });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  assert.match(run.stdout, /SIZE 1\.0 1\.0 1\.0 tris 12/);
  for (const view of ['front', 'back', 'side', 'top', 'iso']) assert.ok(fs.statSync(`${prefix}-${view}.png`).size > 0, view);
});

test('an eevee review keeps the scene lights and adds a key light only when there is none', { skip: !hasBlender && 'Blender is not installed', timeout: 300000 }, (t) => {
  const dir = tempDir(t);
  const make = path.join(dir, 'make.py');
  fs.writeFileSync(
    make,
    [
      'import bpy, sys',
      'out, lit = sys.argv[sys.argv.index("--") + 1:][:2]',
      'bpy.ops.wm.read_factory_settings(use_empty=True)',
      'bpy.ops.mesh.primitive_cube_add(size=1)',
      'bpy.context.object.name = "crate"',
      'bpy.ops.mesh.primitive_cube_add(size=1, location=(3, 0, 0))',
      'bpy.context.object.name = "other"',
      'if lit == "lit":',
      '    bpy.ops.object.light_add(type="AREA", location=(2, -2, 3))',
      '    bpy.context.object.name = "shop_key"',
      'bpy.ops.wm.save_as_mainfile(filepath=out)',
      '',
    ].join('\n'),
  );
  const lights = (mode) => {
    const blend = path.join(dir, `${mode}.blend`);
    assert.equal(spawnSync(process.execPath, [RUN, make, '--', blend, mode], { encoding: 'utf8' }).status, 0);
    const run = spawnSync(process.execPath, [RUN, path.join(SCRIPTS, 'render_views.py'), '--', blend, 'crate', path.join(dir, mode), '--views', 'iso', '--size', '64', '--engine', 'eevee'], { encoding: 'utf8', timeout: 240000 });
    assert.equal(run.status, 0, run.stdout + run.stderr);
    assert.match(run.stdout, /SIZE 1\.0 1\.0 1\.0 tris 12/, 'the other mesh must stay out of the picture');
    return run.stdout.match(/^LIGHTS (.*)$/m)?.[1];
  };
  assert.equal(lights('lit'), 'shop_key');
  assert.equal(lights('dark'), 'render_views_key (added)');
});

const MODELING = path.join(SCRIPTS, 'modeling');
const BUILD = path.resolve(import.meta.dirname, 'fixtures', 'blender', 'build_kit.py');

function buildKit(t, mode, env = {}) {
  const dir = tempDir(t);
  const out = path.join(dir, 'kit.glb');
  const run = spawnSync(process.execPath, [RUN, BUILD, '--', MODELING, out, mode], { encoding: 'utf8', timeout: 240000, env: { ...process.env, ...env } });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  return { out, log: run.stdout, value: (key) => run.stdout.match(new RegExp(`^${key} (.*)$`, 'm'))?.[1] };
}

test('a boolean cut keeps every palette row and marks the cut faces with the chosen row', { skip: !hasBlender && 'Blender is not installed', timeout: 300000 }, async (t) => {
  const { out, value } = buildKit(t, 'isolated');
  assert.deepEqual(value('ROWS').split(','), ['body', 'glow', 'metal', 'trim']);
  const { auditGlb } = await import('../skills/blender-craft/scripts/glb_audit.mjs');
  const report = auditGlb(fs.readFileSync(out));
  assert.deepEqual(report.errors, []);
  assert.deepEqual(report.parts.map((part) => part.name).sort(), ['crate', 'road']);
  assert.equal(fs.existsSync(path.join(MODELING, '__pycache__')), false, 'Blender must not write bytecode into the installed skill');
});

test('a part whose top sits on the ground plane bakes dark unless ground_for leaves the ground out', { skip: !hasBlender && 'Blender is not installed', timeout: 300000 }, (t) => {
  const dark = Number(buildKit(t, 'ground').value('ROAD_TOP'));
  const lit = Number(buildKit(t, 'isolated').value('ROAD_TOP'));
  assert.ok(dark < 0.35, `with the ground plane the road top should be dark, got ${dark}`);
  assert.ok(lit > 0.7, `without the ground plane the road top should be lit, got ${lit}`);
});

test('ASSET_PREVIEW skips the bake and attaches a 16x16 preview image', { skip: !hasBlender && 'Blender is not installed', timeout: 300000 }, (t) => {
  const { value } = buildKit(t, 'preview', { ASSET_PREVIEW: '1' });
  assert.equal(value('PREVIEW'), '16 16 False');
});
