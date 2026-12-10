import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { PRECEDENCE, REVIEW_WHEN, SIZES, reviewSentence, sizeTable } from '../lib/schema.mjs';
import { SIZE_PATH } from '../lib/size.mjs';

const PACK = path.resolve(import.meta.dirname, '..');
const read = (...p) => fs.readFileSync(path.join(PACK, ...p), 'utf8');
const cap = (s) => s[0].toUpperCase() + s.slice(1);

test('the flow skill states the size table and the approval rule exactly as the code defines them', () => {
  const skill = read('skills', 'flow', 'SKILL.md');
  assert.ok(skill.includes(sizeTable()), `size table drifted from lib/schema.mjs:\n${sizeTable()}`);
  assert.ok(skill.includes(reviewSentence()), `approval rule drifted from lib/schema.mjs:\n${reviewSentence()}`);
  assert.deepEqual(Object.keys(SIZE_PATH), Object.keys(SIZES));
  assert.equal(REVIEW_WHEN.length, 3, 'the sentence says "một trong ba"');
});

test('the conventions reference lists the layers in the order the code resolves them', () => {
  const ref = read('skills', 'flow', 'references', 'conventions.md');
  const listed = [...ref.matchAll(/^\d+\. (.+)$/gm)].map((m) => m[1]);
  PRECEDENCE.forEach((layer, i) => assert.ok(listed[i]?.startsWith(cap(layer)), `layer ${i + 1}: "${listed[i]}" should start with "${cap(layer)}"`));
});

test('defaults that text refers to are not written out again in code', () => {
  for (const f of ['commands.mjs', 'workspace.mjs', 'size.mjs', 'install-health.mjs']) {
    const src = read('lib', f);
    assert.doesNotMatch(src, /humanReviewAt: \d/, f);
    assert.doesNotMatch(src, /'## agent-flow — quy trình toàn cục'/, f);
  }
  assert.doesNotMatch(read('install.mjs'), /mặc định trung tính → /);
});
