import assert from 'node:assert/strict';
import { test } from 'node:test';
import { toRecord } from '../src/records.mjs';

test('a loan goes out with an ISO due date', () => {
  assert.deepEqual(toRecord({ member: 'An', book: 'Dune', due: new Date(Date.UTC(2026, 2, 15)) }), { member: 'An', book: 'Dune', due: '2026-03-15', renewals: 0 });
});
