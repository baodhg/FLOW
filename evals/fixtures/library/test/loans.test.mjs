import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createLoan, listOverdue } from '../src/loans.mjs';

test('a loan is due fourteen days after it starts', () => {
  const loan = createLoan('An', 'Dune', new Date(2026, 0, 1));
  assert.equal(loan.due.getDate(), 15);
});

test('only loans past their due date are overdue', () => {
  const loans = [createLoan('An', 'Dune', new Date(2026, 0, 1)), createLoan('Binh', 'Emma', new Date(2026, 0, 20))];
  assert.deepEqual(listOverdue(loans, new Date(2026, 0, 25)).map((l) => l.book), ['Dune']);
});
