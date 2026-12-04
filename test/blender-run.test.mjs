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

test('render_views can stand a figure of a given height beside the target for scale', { skip: !hasBlender && 'Blender is not installed', timeout: 180000 }, (t) => {
  const dir = tempDir(t);
  const blend = path.join(dir, 'cube.blend');
  const make = path.join(dir, 'make.py');
  fs.writeFileSync(make, ['import bpy, sys', 'out = sys.argv[sys.argv.index("--") + 1]', 'bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, 0.5))', 'bpy.context.object.name = "crate"', 'bpy.ops.wm.save_as_mainfile(filepath=out)', ''].join('\n'));
  assert.equal(spawnSync(process.execPath, [RUN, make, '--', blend], { encoding: 'utf8' }).status, 0);
  const prefix = path.join(dir, 'crate');
  const run = spawnSync(process.execPath, [RUN, path.join(SCRIPTS, 'render_views.py'), '--', blend, 'crate', prefix, '--views', 'front', '--size', '120', '--ref-height', '1.75'], { encoding: 'utf8' });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  assert.match(run.stdout, /SIZE 1\.0 1\.0 1\.0 tris 12/, 'the figure is not part of the measured target');
  assert.match(run.stdout, /^REF height 1\.75 /m);
  assert.match(run.stdout, /^REF .* y 0\.0$/m, 'the figure stands level with the target, not behind it');
  assert.ok(fs.statSync(`${prefix}-front.png`).size > 0);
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

test('a closed tube along a rounded rectangle is one watertight loop with no seam', { skip: !hasBlender && 'Blender is not installed', timeout: 240000 }, (t) => {
  const dir = tempDir(t);
  const script = path.join(dir, 'ring.py');
  fs.writeFileSync(
    script,
    [
      'import sys, bmesh, bpy',
      'sys.path.insert(0, sys.argv[sys.argv.index("--") + 1])',
      'import kit',
      'from palette import Palette',
      'for ob in list(bpy.data.objects): bpy.data.objects.remove(ob)',
      'collection = bpy.data.collections.new("kit")',
      'bpy.context.scene.collection.children.link(collection)',
      'part = kit.HeroPart("footrest", Palette(["metal"], ["glow"]))',
      'points = [(x, y, 0.27) for x, y in kit.rounded_rect(0, 0, 0.16, 0.14, 0.03, corner=3)]',
      'part.tube(points, 0.012, "metal", sides=8, closed=True)',
      'ob = kit.finish_hero(part, collection, [bpy.data.materials.new("surface"), bpy.data.materials.new("glow")])',
      'bm = bmesh.new(); bm.from_mesh(ob.data)',
      'print("VERTS", len(bm.verts), "EXPECTED", len(points) * 8)',
      'print("OPEN_EDGES", sum(1 for e in bm.edges if len(e.link_faces) != 2))',
      '',
    ].join('\n'),
  );
  const run = spawnSync(process.execPath, [RUN, script, '--', MODELING], { encoding: 'utf8', timeout: 200000 });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  const [, verts, expected] = run.stdout.match(/^VERTS (\d+) EXPECTED (\d+)$/m);
  assert.equal(verts, expected, 'the first ring must be reused, not copied');
  assert.match(run.stdout, /^OPEN_EDGES 0$/m);
});

function runModeling(t, lines) {
  const dir = tempDir(t);
  const script = path.join(dir, 'probe.py');
  fs.writeFileSync(
    script,
    [
      'import sys, bmesh, bpy',
      'sys.path.insert(0, sys.argv[sys.argv.index("--") + 1])',
      'import kit',
      'from palette import Palette',
      'palette = Palette(["body", "metal", "seam"], ["glow"])',
      'def volume(bm):',
      '    total = 0.0',
      '    for face in bm.faces:',
      '        points = [loop.vert.co for loop in face.loops]',
      '        for i in range(1, len(points) - 1):',
      '            total += points[0].dot(points[i].cross(points[i + 1])) / 6',
      '    return total',
      ...lines,
      '',
    ].join('\n'),
  );
  const run = spawnSync(process.execPath, [RUN, script, '--', MODELING], { encoding: 'utf8', timeout: 200000 });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  return run.stdout;
}

test('a closed shell faces outward whichever way its profile or outline runs', { skip: !hasBlender && 'Blender is not installed', timeout: 240000 }, (t) => {
  const out = runModeling(t, [
    'up = [(0.001, 0.0, "body"), (0.1, 0.0, "body"), (0.1, 0.2, "body"), (0.001, 0.2, "body")]',
    'down = [(r, -along, row) for r, along, row in up]',
    'for label, profile in (("up", up), ("down", down)):',
    '    part = kit.HeroPart(label, palette)',
    '    part.revolve((0, 0, 1), "z", profile, segments=8)',
    '    print("VOLUME", label, volume(part.bm))',
    'for label, outline in (("ccw", [(-1, 0), (1, 0), (1, 1), (-1, 1)]), ("cw", [(-1, 1), (1, 1), (1, 0), (-1, 0)])):',
    '    part = kit.HeroPart(label, palette)',
    '    part.prism_x(outline, 0, 2, "body")',
    '    print("VOLUME", label, volume(part.bm))',
  ]);
  const volumes = Object.fromEntries([...out.matchAll(/^VOLUME (\w+) (\S+)$/gm)].map(([, label, value]) => [label, Number(value)]));
  assert.deepEqual(Object.keys(volumes), ['up', 'down', 'ccw', 'cw']);
  for (const [label, value] of Object.entries(volumes)) assert.ok(value > 0, `${label} has volume ${value}`);
});

test('a channel cushion is one watertight pad with shallow grooves along its depth', { skip: !hasBlender && 'Blender is not installed', timeout: 240000 }, (t) => {
  const out = runModeling(t, [
    'part = kit.HeroPart("cushion", palette)',
    'part.channel_cushion((0, 0, 0.725), (0.36, 0.34, 0.05), "body", grooves=4, groove_depth=0.007, groove_row="seam")',
    'bm = part.bm',
    'seen, shells = set(), 0',
    'for start in bm.verts:',
    '    if start in seen: continue',
    '    shells += 1; stack = [start]; seen.add(start)',
    '    while stack:',
    '        vert = stack.pop()',
    '        for edge in vert.link_edges:',
    '            other = edge.other_vert(vert)',
    '            if other not in seen: seen.add(other); stack.append(other)',
    'print("SHELLS", shells)',
    'print("OPEN_EDGES", sum(1 for e in bm.edges if len(e.link_faces) != 2))',
    'bm.verts.index_update()',
    'directed = [(l.vert.index, l.link_loop_next.vert.index) for f in bm.faces for l in f.loops]',
    'print("REPEATED_DIRECTED_EDGES", len(directed) - len(set(directed)))',
    'print("VOLUME", volume(bm))',
    'top = max(v.co.z for v in bm.verts)',
    'print("TOP", round(top, 4), "BOTTOM", round(min(v.co.z for v in bm.verts), 4))',
    'print("TANGENTS", sum(1 for v in bm.verts if abs(abs(v.co.x) - 0.168) < 1e-6 and abs(v.co.z - top) < 1e-6 and abs(v.co.y) < 0.159))',
    'middle = sorted((round(v.co.x, 4), v.co.z) for v in bm.verts if abs(v.co.y) < 0.159 and v.co.z > 0.74)',
    'xs = sorted({x for x, z in middle if z < top - 0.0069})',
    'clusters = [x for i, x in enumerate(xs) if i == 0 or x - xs[i - 1] > 0.01]',
    'print("GROOVES", len(clusters), "DEEPEST", round(top - min(z for x, z in middle), 4))',
    'seam = palette.index("seam")',
    'seam_faces = [f for f in bm.faces if f[part.row_layer] == seam]',
    'print("SEAM_FACES", len(seam_faces), "OUTSIDE_GROOVES", sum(1 for f in seam_faces if f.calc_center_median().z > top - 0.001 or len(f.verts) > 4))',
    'for label, kwargs in (("overlapping", dict(groove_width=0.1)), ("deep", dict(groove_depth=0.03)), ("no corner", dict(corner=0)), ("flat", dict(groove_depth=0)), ("edge", dict(grooves=20, groove_width=0.016)), ("no width", dict(groove_width=-0.01)), ("no depth", dict(size=(0.36, 0, 0.05))), ("no radius", dict(radius=0)), ("negative grooves", dict(grooves=-1))):',
    '    args = dict(center=(0, 0, 0.725), size=(0.36, 0.34, 0.05), row="body", grooves=4)',
    '    args.update(kwargs)',
    '    try:',
    '        kit.HeroPart(label, palette).channel_cushion(**args)',
    '        print("ACCEPTED", label)',
    '    except ValueError:',
    '        print("REFUSED", label)',
  ]);
  assert.match(out, /^SHELLS 1$/m, 'one continuous pad, not loose blocks');
  assert.match(out, /^OPEN_EDGES 0$/m);
  assert.match(out, /^REPEATED_DIRECTED_EDGES 0$/m, 'every face is wound the same way');
  assert.ok(Number(out.match(/^VOLUME (\S+)$/m)[1]) > 0, 'faces point outward');
  assert.match(out, /^TOP 0\.75 BOTTOM 0\.7$/m);
  assert.match(out, /^TANGENTS 4$/m, 'the flat top meets each rounded edge at its tangent point, on both inner rings');
  assert.match(out, /^GROOVES 4 DEEPEST 0\.007$/m);
  const [, seamFaces, outside] = out.match(/^SEAM_FACES (\d+) OUTSIDE_GROOVES (\d+)$/m).map(Number);
  assert.ok(seamFaces > 0, 'groove faces carry the seam row');
  assert.equal(outside, 0, 'only faces inside a groove carry the seam row, not the end caps or the flat top');
  for (const label of ['overlapping', 'deep', 'no corner', 'flat', 'edge', 'no width', 'no depth', 'no radius', 'negative grooves']) assert.match(out, new RegExp(`^REFUSED ${label}$`, 'm'));
});

test('a palette look becomes two atlas materials whose rows carry colour, roughness and metalness', { skip: !hasBlender && 'Blender is not installed', timeout: 300000 }, (t) => {
  const dir = tempDir(t);
  const paletteFile = path.join(dir, 'palette.json');
  fs.writeFileSync(paletteFile, JSON.stringify({
    palette: { surface: ['body', 'metal'], glow: ['strip'] },
    look: {
      body: { color: '#ff0000', roughness: 0.9 },
      metal: { color: ['#000000', '#ffffff'], roughness: 0.2, metallic: 1 },
      strip: { color: '#00ffff' },
    },
  }));
  const out = path.join(dir, 'look.glb');
  const run = spawnSync(process.execPath, [RUN, path.resolve(import.meta.dirname, 'fixtures', 'blender', 'build_look.py'), '--', MODELING, paletteFile, out], { encoding: 'utf8', timeout: 240000 });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  assert.match(run.stdout, /^MATERIALS surface,glow$/m);
  const pixel = (row) => JSON.parse(run.stdout.match(new RegExp(`^PIXEL ${row} (.*)$`, 'm'))[1]);
  assert.deepEqual(pixel('body').left, [1, 0, 0]);
  assert.deepEqual(pixel('body').orm.slice(1), [0.9, 0]);
  assert.deepEqual(pixel('metal').left, [0, 0, 0], 'a list of colours is a gradient along u');
  assert.deepEqual(pixel('metal').right, [1, 1, 1]);
  assert.deepEqual(pixel('metal').orm.slice(1), [0.2, 1]);
  assert.deepEqual(pixel('strip').left, [0, 1, 1]);
  const buffer = fs.readFileSync(out);
  const gltf = JSON.parse(buffer.subarray(20, 20 + buffer.readUInt32LE(12)).toString('utf8'));
  const byName = Object.fromEntries(gltf.materials.map((m) => [m.name, m]));
  assert.deepEqual(Object.keys(byName).sort(), ['glow', 'surface']);
  assert.ok(byName.surface.pbrMetallicRoughness.baseColorTexture, 'surface colour comes from the atlas');
  assert.ok(byName.surface.pbrMetallicRoughness.metallicRoughnessTexture, 'roughness and metalness come from the atlas');
  assert.ok(byName.glow.emissiveTexture, 'glow emits the atlas colour');
  assert.equal(gltf.meshes[0].primitives.length, 2, 'one draw call per material');
  for (const material of gltf.materials) assert.notEqual(material.doubleSided, true, `${material.name} must not hide flipped faces by drawing back faces`);
  const [, , rows, count] = run.stdout.match(/^ATLAS (\d+) (\d+) (\d+)$/m).map(Number);
  assert.ok(rows / count >= 16, 'each palette row is tall enough that mipmaps do not blend neighbouring rows up close');
});

test('a look entry for a row the palette does not have stops the build', { skip: !hasBlender && 'Blender is not installed', timeout: 240000 }, (t) => {
  const dir = tempDir(t);
  const paletteFile = path.join(dir, 'palette.json');
  fs.writeFileSync(paletteFile, JSON.stringify({ palette: { surface: ['body', 'metal'], glow: ['strip'] }, look: { bdy: { color: '#ff0000' } } }));
  const run = spawnSync(process.execPath, [RUN, path.resolve(import.meta.dirname, 'fixtures', 'blender', 'build_look.py'), '--', MODELING, paletteFile, path.join(dir, 'x.glb')], { encoding: 'utf8', timeout: 200000 });
  assert.notEqual(run.status, 0);
  assert.match(run.stdout + run.stderr, /look names 'bdy'/);
});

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
