import assert from 'node:assert/strict';
import { test } from 'node:test';
import { renderLoan } from '../src/view.mjs';

test('a loan line shows the due date the way members read it', () => {
  assert.equal(renderLoan({ member: 'An', book: 'Dune', due: '2026-03-15' }), 'Dune — An — hạn 15/03/2026');
});
