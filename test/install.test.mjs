import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { test } from 'node:test';

const PACK = path.resolve(import.meta.dirname, '..');
const CLI = path.join(PACK, 'bin', 'flow.mjs');
const SKILL = path.join(PACK, 'skills', 'flow');

function fakeHome(t) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'home-'));
  t.after(() => fs.rmSync(home, { recursive: true, force: true }));
  for (const d of ['.claude', '.codex', '.gemini']) fs.mkdirSync(path.join(home, d));
  return home;
}

function flow(home, ...args) {
  return spawnSync(process.execPath, [CLI, ...args], { encoding: 'utf8', env: { ...process.env, HOME: home, USERPROFILE: home } });
}

test('upgrading from the old command name replaces its shims and hooks and keeps foreign files', (t) => {
  const home = fakeHome(t);
  const binDir = path.join(home, '.local', 'bin');
  fs.mkdirSync(binDir, { recursive: true });
  fs.writeFileSync(path.join(binDir, 'flowctl'), '#!/bin/sh\nexec node "/old/bin/flowctl.mjs" "$@"\n');
  fs.writeFileSync(path.join(binDir, 'flowctl.cmd'), 'someone else\n');
  fs.writeFileSync(path.join(home, '.claude', 'settings.json'), JSON.stringify({ hooks: { PreToolUse: [{ matcher: 'Bash', hooks: [{ type: 'command', command: 'node "/old/bin/flowctl.mjs" hook pretool' }] }] } }));
  assert.equal(flow(home, 'install', '--hooks').status, 0);
  assert.equal(fs.existsSync(path.join(binDir, 'flowctl')), false);
  assert.equal(fs.readFileSync(path.join(binDir, 'flowctl.cmd'), 'utf8'), 'someone else\n');
  assert.ok(fs.existsSync(path.join(binDir, 'flow')));
  const settings = fs.readFileSync(path.join(home, '.claude', 'settings.json'), 'utf8');
  assert.equal(settings.includes('flowctl.mjs'), false);
  assert.match(settings, / -- flow-harness-hook pretool /);
});

test('install links skills and uninstall removes everything it added', (t) => {
  const home = fakeHome(t);
  fs.writeFileSync(path.join(home, '.claude', 'CLAUDE.md'), '# mine\n');
  assert.equal(flow(home, 'install').status, 0);
  const link = path.join(home, '.claude', 'skills', 'flow');
  assert.ok(fs.existsSync(path.join(link, 'SKILL.md')));
  assert.ok(fs.existsSync(path.join(home, '.agents', 'skills', 'flow-post', 'SKILL.md')));
  assert.match(fs.readFileSync(path.join(home, '.claude', 'CLAUDE.md'), 'utf8'), /flow install/);
  assert.equal(flow(home, 'uninstall').status, 0);
  assert.equal(fs.existsSync(link), false);
  assert.equal(fs.readFileSync(path.join(home, '.claude', 'CLAUDE.md'), 'utf8').trim(), '# mine');
  assert.ok(fs.existsSync(SKILL), 'the pack itself is untouched');
});

test('a previous install location is replaced and an unrelated skill is left alone', (t) => {
  const home = fakeHome(t);
  const oldPack = path.join(home, 'old-pack');
  fs.mkdirSync(path.join(oldPack, 'bin'), { recursive: true });
  fs.writeFileSync(path.join(oldPack, 'bin', 'flow.mjs'), '');
  fs.mkdirSync(path.join(oldPack, 'skills', 'flow'), { recursive: true });
  const skillsDir = path.join(home, '.claude', 'skills');
  fs.mkdirSync(skillsDir);
  fs.symlinkSync(path.join(oldPack, 'skills', 'flow'), path.join(skillsDir, 'flow'), 'junction');
  fs.mkdirSync(path.join(skillsDir, 'flow-plan'));
  fs.writeFileSync(path.join(skillsDir, 'flow-plan', 'mine.md'), 'keep');
  assert.equal(flow(home, 'install').status, 0);
  assert.equal(path.resolve(fs.readlinkSync(path.join(skillsDir, 'flow'))).toLowerCase(), SKILL.toLowerCase());
  assert.equal(fs.readFileSync(path.join(skillsDir, 'flow-plan', 'mine.md'), 'utf8'), 'keep');
});

test('a link left dangling by removing the package is repaired', (t) => {
  const home = fakeHome(t);
  const gone = path.join(home, 'gone', 'skills', 'flow');
  fs.mkdirSync(gone, { recursive: true });
  const skillsDir = path.join(home, '.claude', 'skills');
  fs.mkdirSync(skillsDir);
  fs.symlinkSync(gone, path.join(skillsDir, 'flow'), 'junction');
  fs.rmSync(path.join(home, 'gone'), { recursive: true, force: true });
  assert.equal(flow(home, 'install').status, 0);
  assert.ok(fs.existsSync(path.join(skillsDir, 'flow', 'SKILL.md')));
});

test('a dangling link to a skill of the pack that is not named flow is repaired', (t) => {
  const home = fakeHome(t);
  const gone = path.join(home, 'gone', 'skills', 'blender-craft');
  fs.mkdirSync(gone, { recursive: true });
  const skillsDir = path.join(home, '.claude', 'skills');
  fs.mkdirSync(skillsDir);
  fs.symlinkSync(gone, path.join(skillsDir, 'blender-craft'), 'junction');
  fs.rmSync(path.join(home, 'gone'), { recursive: true, force: true });
  assert.equal(flow(home, 'install').status, 0);
  assert.ok(fs.existsSync(path.join(skillsDir, 'blender-craft', 'SKILL.md')));
});

test('a foreign skill that happens to share no name with the pack is never touched', (t) => {
  const home = fakeHome(t);
  const theirs = path.join(home, 'theirs');
  fs.mkdirSync(theirs, { recursive: true });
  const skillsDir = path.join(home, '.claude', 'skills');
  fs.mkdirSync(skillsDir);
  fs.symlinkSync(theirs, path.join(skillsDir, 'my-skill'), 'junction');
  fs.rmSync(theirs, { recursive: true, force: true });
  assert.equal(flow(home, 'install').status, 0);
  assert.equal(path.resolve(fs.readlinkSync(path.join(skillsDir, 'my-skill'))).toLowerCase(), theirs.toLowerCase());
});

test('a real folder of the user named like a pack skill survives install and uninstall', (t) => {
  const home = fakeHome(t);
  const mine = path.join(home, '.claude', 'skills', 'blender-craft');
  fs.mkdirSync(mine, { recursive: true });
  fs.writeFileSync(path.join(mine, 'SKILL.md'), 'mine');
  assert.equal(flow(home, 'install').status, 0);
  assert.equal(fs.readFileSync(path.join(mine, 'SKILL.md'), 'utf8'), 'mine');
  assert.equal(flow(home, 'uninstall').status, 0);
  assert.equal(fs.readFileSync(path.join(mine, 'SKILL.md'), 'utf8'), 'mine');
});

test('an old copied pack skill is reported, and --adopt backs it up and links the pack', (t) => {
  const home = fakeHome(t);
  const copy = path.join(home, '.claude', 'skills', 'flow-plan');
  fs.mkdirSync(copy, { recursive: true });
  fs.writeFileSync(path.join(copy, 'SKILL.md'), 'old copy');
  const plain = flow(home, 'install');
  assert.equal(plain.status, 0);
  assert.equal(fs.readFileSync(path.join(copy, 'SKILL.md'), 'utf8'), 'old copy');
  assert.match(plain.stdout, /flow-plan[^\n]*--adopt/);
  const adopt = flow(home, 'install', '--adopt');
  assert.equal(adopt.status, 0, adopt.stderr);
  assert.ok(fs.lstatSync(copy).isSymbolicLink());
  assert.equal(fs.readFileSync(path.join(copy, 'SKILL.md'), 'utf8'), fs.readFileSync(path.join(PACK, 'skills', 'flow-plan', 'SKILL.md'), 'utf8'));
  const trash = path.join(home, '.claude', 'skills', '.trash');
  const kept = fs.readdirSync(trash).filter((n) => n.endsWith('-flow-plan'));
  assert.equal(kept.length, 1);
  assert.equal(fs.readFileSync(path.join(trash, kept[0], 'SKILL.md'), 'utf8'), 'old copy');
  assert.equal(flow(home, 'install', '--adopt').status, 0);
  assert.equal(fs.readdirSync(trash).filter((n) => n.endsWith('-flow-plan')).length, 1, 'adopting twice keeps one backup');
});

test('init works when the repo is reached through a linked or aliased path', (t) => {
  const home = fakeHome(t);
  const repo = path.join(home, 'real-repo');
  fs.mkdirSync(repo);
  spawnSync('git', ['init', '-q'], { cwd: repo });
  const alias = path.join(home, 'alias-repo');
  fs.symlinkSync(repo, alias, 'junction');
  const run = spawnSync(process.execPath, [CLI, 'init', '--name', 'demo'], { cwd: alias, encoding: 'utf8', env: { ...process.env, HOME: home, USERPROFILE: home } });
  assert.equal(run.status, 0, run.stdout + run.stderr);
  assert.ok(fs.existsSync(path.join(repo, '.flow', 'profile.json')));
});

test('the instruction block names every pack skill and ranks conventions in the order the flow conventions reference does', (t) => {
  const home = fakeHome(t);
  assert.equal(flow(home, 'install').status, 0);
  const bridge = fs.readFileSync(path.join(home, '.claude', 'CLAUDE.md'), 'utf8');
  for (const name of fs.readdirSync(path.join(PACK, 'skills'))) assert.match(bridge, new RegExp(`\`${name}\``), name);
  const skill = fs.readFileSync(path.join(PACK, 'skills', 'flow', 'references', 'conventions.md'), 'utf8');
  const layers = [/Mặc định trung tính/, /~\/\.agent-flow\/user\.json/, /tệp chỉ dẫn của dự án/, /Điều người dùng chốt/];
  const at = (text) => layers.map((re) => text.search(new RegExp(re.source, 'i')));
  const inSkill = at(skill.slice(skill.indexOf('Thứ tự phân giải')));
  const inBridge = at(bridge);
  assert.ok(inSkill.every((x) => x >= 0) && inBridge.every((x) => x >= 0), `${inSkill} ${inBridge}`);
  assert.deepEqual([...inBridge].sort((a, b) => a - b), inBridge, 'the block lists the layers from weakest to strongest');
  assert.deepEqual([...inSkill].sort((a, b) => a - b), inSkill);
});

test('the bridge block from an older header is replaced, not duplicated', (t) => {
  const home = fakeHome(t);
  const file = path.join(home, '.claude', 'CLAUDE.md');
  fs.writeFileSync(file, '# mine\n\n## agent-flow — quy trình toàn cục (do một đường dẫn cũ quản lý)\n\nnội dung cũ\n\n_(hết khối agent-flow)_\n');
  assert.equal(flow(home, 'install').status, 0);
  const text = fs.readFileSync(file, 'utf8');
  assert.equal(text.match(/quy trình toàn cục/g).length, 1);
  assert.equal(text.includes('nội dung cũ'), false);
});
