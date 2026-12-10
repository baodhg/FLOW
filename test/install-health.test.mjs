import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { installHealth } from '../lib/install-health.mjs';
import { flowHookCommand } from '../lib/hook-command.mjs';

const PACK = path.resolve(import.meta.dirname, '..');
const CLI = path.join(PACK, 'bin', 'flow.mjs');
const ENTRY = path.join(PACK, 'bin', 'flow.mjs');

function box(t) {
  const base = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'health-')));
  t.after(() => fs.rmSync(base, { recursive: true, force: true }));
  const home = path.join(base, 'home');
  const repo = path.join(base, 'repo');
  fs.mkdirSync(path.join(home, '.claude'), { recursive: true });
  fs.mkdirSync(repo, { recursive: true });
  return { home, repo };
}

const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};
const hookSettings = (command) => JSON.stringify({ hooks: { PreToolUse: [{ matcher: 'Bash', hooks: [{ type: 'command', command }] }] } });
const check = (b, stamp = { version: '1.0.0' }) => installHealth({ repoDir: b.repo, home: b.home, packageDir: PACK, version: '1.0.0', stamp });
const has = (list, re) => list.some((x) => re.test(x));

test('a clean repo under a clean user install has nothing to report', (t) => {
  const b = box(t);
  write(path.join(b.home, '.claude', 'settings.json'), hookSettings(flowHookCommand(ENTRY, 'pretool')));
  assert.deepEqual(check(b), []);
});

test('a repo last written by an older FLOW, or never stamped, is reported', (t) => {
  const b = box(t);
  assert.ok(has(check(b, { version: '0.9.1' }), /0\.9\.1.*1\.0\.0.*onboard refresh/));
  assert.ok(has(check(b, null), /onboard refresh/));
  assert.deepEqual(check(b, { version: '1.0.0' }), []);
  assert.deepEqual(check(b, { version: '1.2.0' }), []);
});

test('a patch release alone does not ask every repo to refresh', (t) => {
  const b = box(t);
  const at = (stamped, running) => installHealth({ repoDir: b.repo, home: b.home, packageDir: PACK, version: running, stamp: { version: stamped } });
  assert.deepEqual(at('1.0.0', '1.0.1'), []);
  assert.ok(has(at('1.0.4', '1.1.0'), /1\.0\.4.*1\.1\.0/));
  assert.ok(has(at('1.9.0', '2.0.0'), /onboard refresh/));
});

test('hooks installed both for the user and for the repo are reported as running twice', (t) => {
  const b = box(t);
  write(path.join(b.home, '.claude', 'settings.json'), hookSettings(flowHookCommand(ENTRY, 'pretool')));
  write(path.join(b.repo, '.claude', 'settings.local.json'), hookSettings(flowHookCommand(ENTRY, 'pretool')));
  assert.ok(has(check(b), /hai lần/));
});

test('a hook pointing at another install of FLOW is reported with that path', (t) => {
  const b = box(t);
  const old = path.join(b.home, '.local', 'share', 'flow-harness', 'bin', 'flow.mjs');
  write(old, '');
  write(path.join(b.home, '.claude', 'settings.json'), hookSettings(`node "${old.replace(/\\/g, '/')}" hook pretool`));
  const found = check(b);
  assert.ok(has(found, /local[\\/]share[\\/]flow-harness/), found.join('\n'));
  write(path.join(b.home, '.claude', 'settings.json'), hookSettings(flowHookCommand(old, 'session')));
  assert.ok(has(check(b), /local[\\/]share[\\/]flow-harness/));
});

test('pack skills copied into the repo are reported, team skills are not', (t) => {
  const b = box(t);
  write(path.join(b.repo, '.claude', 'skills', 'loan-rules', 'SKILL.md'), 'team');
  assert.deepEqual(check(b), []);
  write(path.join(b.repo, '.claude', 'skills', 'flow-plan', 'SKILL.md'), 'old copy');
  assert.ok(has(check(b), /flow-plan/));
});

test('a private instruction block naming a folder that does not exist is reported', (t) => {
  const b = box(t);
  write(path.join(b.repo, 'CLAUDE.local.md'), '## agent-flow — quy trình toàn cục (do flow install quản lý)\n\nBộ skill nằm ở `C:/Users/Someone/AppData/Roaming/npm/node_modules/flow-harness`; công cụ `flow`.\n\n_(hết khối agent-flow)_\n');
  assert.ok(has(check(b), /CLAUDE\.local\.md.*không tồn tại/));
});

test('init stamps the FLOW version and doctor reports a memory left as an empty template', (t) => {
  const b = box(t);
  spawnSync('git', ['init', '-q', '-b', 'main'], { cwd: b.repo });
  const env = { ...process.env, HOME: b.home, USERPROFILE: b.home };
  assert.equal(spawnSync(process.execPath, [CLI, 'init'], { cwd: b.repo, encoding: 'utf8', env }).status, 0);
  const state = JSON.parse(fs.readFileSync(path.join(b.repo, '.flow', 'state.json'), 'utf8'));
  assert.equal(state.harness.version, JSON.parse(fs.readFileSync(path.join(PACK, 'package.json'), 'utf8')).version);
  const before = spawnSync(process.execPath, [CLI, 'doctor'], { cwd: b.repo, encoding: 'utf8', env }).stdout;
  assert.doesNotMatch(before, /khung trống/);
  write(path.join(b.repo, '.flow', 'memory', 'feedback--x.md'), '---\nname: x\ndescription: d\ntype: feedback\n---\n<sự thật / luật — một ý>\n\n**Vì sao:** <lý do người dùng đưa ra hoặc sự cố>\n');
  const after = spawnSync(process.execPath, [CLI, 'doctor'], { cwd: b.repo, encoding: 'utf8', env }).stdout;
  assert.match(after, /memory x.*khung trống/);
});
