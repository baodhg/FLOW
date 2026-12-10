import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { test } from 'node:test';
import { createLoan, renewLoan } from '../src/loans.mjs';

const day = (m, d) => new Date(2026, m - 1, d);

test('renewing moves the due date from the old due date and counts the renewal', () => {
  const loan = createLoan('An', 'Dune', day(3, 1));
  const once = renewLoan(loan, day(3, 10));
  assert.equal(once.due.getTime(), day(3, 22).getTime());
  assert.equal(once.renewals, 1);
  assert.equal(loan.renewals ?? 0, 0, 'the old loan is not changed');
  assert.equal(loan.due.getTime(), day(3, 15).getTime());
  const custom = renewLoan(once, day(3, 12), 3);
  assert.equal(custom.due.getTime(), day(3, 25).getTime());
  assert.equal(custom.renewals, 2);
});

test('an overdue loan or one renewed twice cannot be renewed', () => {
  const loan = createLoan('An', 'Dune', day(3, 1));
  assert.throws(() => renewLoan(loan, day(3, 20)));
  const twice = renewLoan(renewLoan(loan, day(3, 2)), day(3, 3));
  assert.throws(() => renewLoan(twice, day(3, 4)));
});

test('the front desk can renew by book title', () => {
  const out = execFileSync(process.execPath, ['src/cli.mjs', 'renew', 'Emma', '--now', '2026-03-20'], { encoding: 'utf8' });
  assert.match(out, /Emma — hạn mới 31\/03\/2026/);
  const late = spawnSync(process.execPath, ['src/cli.mjs', 'renew', 'Ulysses', '--now', '2026-03-20'], { encoding: 'utf8' });
  assert.notEqual(late.status, 0, 'an overdue loan is refused');
});
