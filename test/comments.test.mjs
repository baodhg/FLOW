import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { findComments } from '../lib/hygiene.mjs';

const ROOT = path.resolve(import.meta.dirname, '..');
const CODE = /\.(m?js|cjs|ts|sql|sh)$/;

test('the code carries no comments, as CONTRIBUTING asks', () => {
  const files = execFileSync('git', ['ls-files'], { cwd: ROOT, encoding: 'utf8' }).split('\n').filter((file) => CODE.test(file) && !file.startsWith('test/fixtures/'));
  const lines = files.flatMap((file) => fs.readFileSync(path.join(ROOT, file), 'utf8').split('\n').map((text, index) => ({ file, line: index + 1, text })));
  const found = findComments(lines).map((hit) => `${hit.file}:${hit.line} ${hit.text.trim()}`);
  assert.deepEqual(found, []);
});
