import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { ledgerRepeats, parseLedgerLine } from '../lib/ledger.mjs';

const CLI = path.resolve(import.meta.dirname, '..', 'bin', 'flow.mjs');
const flow = (dir, ...args) => spawnSync(process.execPath, [CLI, ...args], { cwd: dir, encoding: 'utf8' });

test('two friction notes about the same cause are grouped, an unrelated one is not', () => {
  const groups = ledgerRepeats([
    { plan: 'a', date: '2026-11-01', text: 'verify đỏ vì cache build trong dist cũ, phải xoá dist' },
    { plan: 'b', date: '2026-11-20', text: 'lại phải xoá dist vì cache build cũ làm verify đỏ' },
    { plan: 'b', date: '2026-11-21', text: 'người dùng muốn câu trả lời ngắn hơn' },
  ]);
  assert.equal(groups.length, 1);
  assert.equal(groups[0].count, 2);
  assert.deepEqual(groups[0].entries.map((e) => e.plan), ['a', 'b']);
  assert.equal(groups[0].fix.kind, 'gate');
  assert.ok(groups[0].common.includes('dist'));
});

test('a repeat that names a path is proposed as a scoped rule', () => {
  const [g] = ledgerRepeats([
    { plan: 'a', date: '2026-11-01', text: 'quên cập nhật src/api/schema.ts khi đổi kiểu trả về' },
    { plan: 'b', date: '2026-11-02', text: 'đổi kiểu trả về mà quên src/api/schema.ts lần nữa' },
  ]);
  assert.equal(g.fix.kind, 'luật');
});

test('ledger lines are parsed with their kind', () => {
  assert.deepEqual(parseLedgerLine('- 2026-12-10 [friction] chờ CI lâu'), { date: '2026-12-10', kind: 'friction', text: 'chờ CI lâu' });
  assert.equal(parseLedgerLine('một dòng khác'), null);
});

test('flow ledger repeats reads friction notes across active and shipped plans', (t) => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'flow-ledger-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  spawnSync('git', ['init', '-q', '-b', 'main'], { cwd: dir });
  assert.equal(flow(dir, 'init').status, 0);
  for (const s of ['one', 'two']) assert.equal(flow(dir, 'plan', 'new', s).status, 0);
  assert.equal(flow(dir, 'task', 'note', 'one', 'verify đỏ vì cache build trong dist cũ, phải xoá dist', '--kind', 'friction').status, 0);
  assert.equal(flow(dir, 'task', 'note', 'two', 'lại phải xoá dist vì cache build cũ làm verify đỏ', '--kind', 'friction').status, 0);
  assert.equal(flow(dir, 'task', 'note', 'two', 'xoá dist cache build verify', '--kind', 'helper').status, 0);
  const r = flow(dir, 'ledger', 'repeats');
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /2 lần/);
  assert.match(r.stdout, /one/);
  assert.match(r.stdout, /two/);
  assert.match(r.stdout, /gate/);
  assert.doesNotMatch(r.stdout, /\[helper\]|3 lần/);
  const none = flow(dir, 'ledger', 'repeats', '--min', '3');
  assert.match(none.stdout, /Chưa có ma sát nào lặp/);
});
