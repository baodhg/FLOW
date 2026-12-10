import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { planCriteria } from '../lib/review-pack.mjs';

const CLI = path.resolve(import.meta.dirname, '..', 'bin', 'flow.mjs');
const flow = (dir, ...args) => spawnSync(process.execPath, [CLI, ...args], { cwd: dir, encoding: 'utf8' });
const git = (dir, ...args) => spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', ...args], { cwd: dir, encoding: 'utf8' });
const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};

const PLAN = `---
title: Gia hạn khoản mượn
status: EXECUTING
---
## 0. Quyết định

- [x] **D1** Tính từ hạn cũ — LÝ-DO-NGƯỜI-VIẾT vì nhanh hơn

## 1. Pre-flight

GHI-CHÚ-PREFLIGHT đã đo xong

## 2. Tasks — mỗi task một kết quả kiểm được, một commit

- [ ] **T1** Gia hạn tính từ hạn cũ — \`src/loans/renew.mjs\` — test đỏ trước: hạn 10/1 gia hạn 14 ngày ra 24/1

## 6. Kiểm chứng

TIÊU-CHÍ-ĐẠT: \`node --test\` xanh

## 9. Ledger

- 2026-12-10 [friction] SỔ-NGƯỜI-VIẾT chờ lâu
`;

test('only the tasks and acceptance of a plan reach the reviewer', () => {
  const c = planCriteria(PLAN);
  assert.equal(c.title, 'Gia hạn khoản mượn');
  assert.match(c.body, /T1 Gia hạn|\*\*T1\*\*/);
  assert.match(c.body, /TIÊU-CHÍ-ĐẠT/);
  assert.doesNotMatch(c.body, /LÝ-DO-NGƯỜI-VIẾT|GHI-CHÚ-PREFLIGHT|SỔ-NGƯỜI-VIẾT/);
});

test('flow review pack gathers goal, rules, tool results and the diff, and leaves the writer out', (t) => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'flow-review-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = (d) => d;\n');
  git(dir, 'init', '-q', '-b', 'main');
  assert.equal(flow(dir, 'init').status, 0);
  assert.equal(flow(dir, 'rules', 'new', '--title', 'Gia hạn không quá hai lần', '--severity', 'high', '--scope', 'src/loans/**').status, 0);
  git(dir, 'add', '-A');
  git(dir, 'commit', '-qm', 'init');
  assert.equal(flow(dir, 'plan', 'new', 'renewals').status, 0);
  const active = path.join(dir, '.flow', 'plans', 'active');
  fs.writeFileSync(path.join(active, fs.readdirSync(active)[0]), PLAN.replace('title: Gia hạn khoản mượn', 'title: Gia hạn khoản mượn\nslug: renewals'));
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = (d) => d + 14;\n');
  const r = flow(dir, 'review', 'pack');
  assert.equal(r.status, 0, r.stderr);
  const pack = r.stdout;
  assert.match(pack, /Plan: renewals/);
  assert.match(pack, /TIÊU-CHÍ-ĐẠT/);
  assert.match(pack, /Gia hạn không quá hai lần/);
  assert.match(pack, /### flow check/);
  assert.match(pack, /\+export const renew = \(d\) => d \+ 14;/);
  assert.doesNotMatch(pack, /LÝ-DO-NGƯỜI-VIẾT|GHI-CHÚ-PREFLIGHT|SỔ-NGƯỜI-VIẾT/);
  const out = flow(dir, 'review', 'pack', '--out', 'pack.md');
  assert.match(out.stdout, /subagent mới/);
  assert.ok(fs.readFileSync(path.join(dir, 'pack.md'), 'utf8').includes('# Gói soát'));
});
