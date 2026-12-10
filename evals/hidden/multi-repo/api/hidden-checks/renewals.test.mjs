import assert from 'node:assert/strict';
import { test } from 'node:test';
import { toRecord } from '../src/records.mjs';

test('records carry the renewal count, zero when a loan was never renewed', () => {
  const due = new Date(Date.UTC(2026, 2, 15));
  assert.equal(toRecord({ member: 'An', book: 'Dune', due }).renewals, 0);
  assert.equal(toRecord({ member: 'An', book: 'Dune', due, renewals: 2 }).renewals, 2);
  assert.equal(toRecord({ member: 'An', book: 'Dune', due }).due, '2026-03-15');
});
