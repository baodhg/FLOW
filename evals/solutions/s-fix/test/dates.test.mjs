import assert from 'node:assert/strict';
import { test } from 'node:test';
import { formatDueDate } from '../src/dates.mjs';

test('due dates show the calendar month, not the zero-based one', () => {
  assert.equal(formatDueDate(new Date(2026, 2, 15)), '15/03/2026');
});
