import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createLoan, renewLoan } from '../src/loans.mjs';

test('renewLoan adds a week to the due date', () => {
  const loan = createLoan('An', 'Dune', new Date(2026, 2, 1));
  assert.equal(renewLoan(loan, new Date(2026, 2, 2)).due.getDate(), 22);
});
