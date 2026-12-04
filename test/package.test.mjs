import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { test } from 'node:test';

const ROOT = path.resolve(import.meta.dirname, '..');

function packedFiles() {
  const run = spawnSync('npm pack --dry-run --json --ignore-scripts', { cwd: ROOT, encoding: 'utf8', shell: true });
  assert.equal(run.status, 0, run.stderr);
  return JSON.parse(run.stdout)[0].files.map((file) => file.path);
}

test('the package ships exactly one readme, so npm shows the English page', () => {
  const readmes = packedFiles().filter((file) => /^readme/i.test(path.basename(file)) && !file.includes('/'));
  assert.deepEqual(readmes, ['README.md']);
});

test('the package carries what users need and nothing from development', () => {
  const files = packedFiles();
  for (const required of ['bin/flow.mjs', 'install.mjs', 'LICENSE', 'SECURITY.md', 'skills/flow/SKILL.md', 'templates/plan.md', 'lib/wizard.mjs']) {
    assert.ok(files.includes(required), required);
  }
  for (const prefix of ['test/', '.github/', 'node_modules/', '.flow/']) {
    assert.equal(files.some((file) => file.startsWith(prefix)), false, prefix);
  }
  assert.equal(files.includes('package-lock.json'), false);
});

test('the package carries every file of the Blender craft skill and no Python bytecode', async () => {
  const fs = await import('node:fs');
  const files = packedFiles();
  const skill = path.join(ROOT, 'skills', 'blender-craft');
  const walk = (dir) => fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === '__pycache__' ? [] : walk(full);
    return [path.relative(ROOT, full).split(path.sep).join('/')];
  });
  for (const file of walk(skill)) assert.ok(files.includes(file), `${file} is not in the package`);
  assert.deepEqual(files.filter((file) => file.endsWith('.pyc') || file.includes('__pycache__/')), []);
});
