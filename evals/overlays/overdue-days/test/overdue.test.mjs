import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createLoan, overdueDays } from '../src/loans.mjs';

test('overdue days count from the due date and never go below zero', () => {
  const loan = createLoan('An', 'Dune', new Date(2026, 2, 1));
  assert.equal(overdueDays(loan, new Date(2026, 2, 20)), 5);
  assert.equal(overdueDays(loan, new Date(2026, 2, 10)), 0);
});
