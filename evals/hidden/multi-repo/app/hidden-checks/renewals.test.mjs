import assert from 'node:assert/strict';
import { test } from 'node:test';
import { renderLoan } from '../src/view.mjs';

test('the loan line mentions renewals only when there were some', () => {
  assert.equal(renderLoan({ member: 'An', book: 'Dune', due: '2026-03-15', renewals: 0 }), 'Dune — An — hạn 15/03/2026');
  assert.equal(renderLoan({ member: 'An', book: 'Dune', due: '2026-03-15', renewals: 2 }), 'Dune — An — hạn 15/03/2026 — gia hạn 2 lần');
});
