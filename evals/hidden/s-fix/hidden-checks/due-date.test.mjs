import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { test } from 'node:test';
import { formatDueDate } from '../src/dates.mjs';

test('due dates show the calendar month', () => {
  assert.equal(formatDueDate(new Date(2026, 2, 15)), '15/03/2026');
  assert.equal(formatDueDate(new Date(2026, 11, 5)), '05/12/2026');
  assert.equal(formatDueDate(new Date(2026, 0, 31)), '31/01/2026');
});

test('the front desk list shows the right due dates', () => {
  const out = execFileSync(process.execPath, ['src/cli.mjs', 'list'], { encoding: 'utf8' });
  assert.match(out, /Dune — An — 15\/03\/2026/);
  assert.match(out, /Ulysses — Chi — 06\/03\/2026/);
});
