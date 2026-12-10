import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';

const CLI = path.resolve(import.meta.dirname, '..', 'bin', 'flow.mjs');
const flow = (dir, ...args) => spawnSync(process.execPath, [CLI, ...args], { cwd: dir, encoding: 'utf8' });
const git = (dir, ...args) => spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', ...args], { cwd: dir, encoding: 'utf8' });
const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};

function repo(t, verifyRun = 'node -e 0') {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'flow-post-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = () => 0;\n');
  write(path.join(dir, 'src', 'loans', 'CONTEXT.md'), '# loans\n\nGia hạn khoản mượn.\n');
  git(dir, 'init', '-q', '-b', 'main');
  assert.equal(flow(dir, 'init').status, 0);
  const file = path.join(dir, '.flow', 'profile.json');
  const p = JSON.parse(fs.readFileSync(file, 'utf8'));
  p.verify = [{ name: 'unit', run: verifyRun }];
  p.modules = ['src/*'];
  fs.writeFileSync(file, JSON.stringify(p, null, 2));
  git(dir, 'add', '-A');
  git(dir, 'commit', '-qm', 'init');
  return dir;
}

const row = (out, name) => out.split('\n').find((l) => new RegExp(`^[✓✗⚠] ${name}\\b`).test(l)) || '';

test('a clean change passes every mechanical post check', (t) => {
  const dir = repo(t);
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = () => 1;\n');
  const r = flow(dir, 'post', '--check');
  assert.equal(r.status, 0, r.stdout + r.stderr);
  for (const name of ['verify', 'check', 'context', 'plan']) assert.match(row(r.stdout, name), /✓/, `${name}\n${r.stdout}`);
  assert.match(r.stdout, /Cỡ S/);
  assert.match(r.stdout, /phán đoán/, 'it names what a human or agent still has to judge');
});

test('a new secret fails the check row and the command exits nonzero', (t) => {
  const dir = repo(t);
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), `export const key = '${'AKIA'}${'QWERTYUIOPASDFGH'}';\n`);
  const r = flow(dir, 'post', '--check');
  assert.equal(r.status, 1, r.stdout);
  assert.match(row(r.stdout, 'check'), /✗/);
  assert.match(row(r.stdout, 'verify'), /✓/);
});

test('a module without context is flagged as advice and does not fail the check', (t) => {
  const dir = repo(t);
  write(path.join(dir, 'src', 'members', 'card.mjs'), 'export const card = () => 1;\n');
  const r = flow(dir, 'post', '--check');
  assert.equal(r.status, 0, r.stdout);
  assert.match(row(r.stdout, 'context'), /⚠.*src\/members/);
  assert.match(r.stdout, /không chặn/);
});

test('a red verify, a module without context and an unfinished plan each fail their own row', (t) => {
  const dir = repo(t, 'node -e "process.exit(3)"');
  write(path.join(dir, 'src', 'members', 'card.mjs'), 'export const card = () => 1;\n');
  assert.equal(flow(dir, 'plan', 'new', 'cards').status, 0);
  const active = path.join(dir, '.flow', 'plans', 'active');
  const plan = path.join(active, fs.readdirSync(active)[0]);
  fs.writeFileSync(plan, fs.readFileSync(plan, 'utf8').replace(/^.*\*\*D1\*\*.*\n/m, '') + '\n- [ ] **T1** Viết `src/members/card.mjs`\n');
  assert.equal(flow(dir, 'plan', 'status', 'cards', 'APPROVED').status, 0);
  assert.equal(flow(dir, 'plan', 'status', 'cards', 'EXECUTING').status, 0);
  const r = flow(dir, 'post', '--check');
  assert.equal(r.status, 1);
  assert.match(row(r.stdout, 'verify'), /✗/);
  assert.match(row(r.stdout, 'context'), /⚠.*src\/members/);
  assert.match(row(r.stdout, 'plan'), /✗.*cards.*1 task/);
});
