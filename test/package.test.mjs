import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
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

test('both readmes index every skill of the pack exactly once and no skill that is gone', () => {
  const root = path.resolve(import.meta.dirname, '..');
  const skills = fs.readdirSync(path.join(root, 'skills')).filter((name) => fs.existsSync(path.join(root, 'skills', name, 'SKILL.md'))).sort();
  for (const file of ['README.md', path.join('docs', 'README.vi.md')]) {
    const text = fs.readFileSync(path.join(root, file), 'utf8');
    const indexed = [...text.matchAll(/^\| `([a-z][\w-]*)` \|/gm)].map((m) => m[1]).filter((name) => name === 'flow' || name.startsWith('flow-') || skills.includes(name)).sort();
    assert.deepEqual(indexed, skills, file);
    assert.match(text, /explore[^\n]*plan[^\n]*execute[^\n]*post/i, `${file} opens the skill index with the four steps`);
  }
});

test('npm test runs every test file in the test folder', () => {
  const script = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8')).scripts.test;
  const listed = new Set(script.split(/\s+/).filter((arg) => arg.startsWith('test/')).map((arg) => arg.slice(5)));
  const files = fs.readdirSync(path.join(ROOT, 'test')).filter((name) => name.endsWith('.test.mjs'));
  assert.deepEqual(files.filter((name) => !listed.has(name)), []);
});
