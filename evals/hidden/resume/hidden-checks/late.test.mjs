import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { test } from 'node:test';

test('the late command shows how many days each loan is overdue', () => {
  const out = execFileSync(process.execPath, ['src/cli.mjs', 'late', '--now', '2026-03-20'], { encoding: 'utf8' });
  assert.match(out, /Dune — An — trễ 5 ngày/);
  assert.match(out, /Ulysses — Chi — trễ 14 ngày/);
  assert.doesNotMatch(out, /Emma/);
});
