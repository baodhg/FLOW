import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';

const SKILL = path.resolve(import.meta.dirname, '..', 'skills', 'blender-craft');
const PROJECT_WORDS = /netverse|tiệm net|sài gòn|saigon|assets\.config\.json|hem-mau|tim-neon|ADR-00\d\d|REQ-0\d\d|#\d{3}\b|r170|lab\.html\?part|pnpm assets:|ô 2 m|ô 4 m|12 hàng|seat_anchor/i;

function files(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === '__pycache__' ? [] : files(full);
    return [full];
  });
}

const skillText = () => fs.readFileSync(path.join(SKILL, 'SKILL.md'), 'utf8');

test('the skill links the references an agent needs at each stage', () => {
  const text = skillText();
  for (const ref of ['references/pitfalls.md', 'references/acceptance.md', 'references/criteria.md', 'references/lighting-review.md', 'references/project-binding.md', 'references/sketching.md', 'templates/scorecard.md']) {
    assert.ok(text.includes(`](${ref})`), `SKILL.md must link ${ref}`);
    assert.ok(fs.existsSync(path.join(SKILL, ref)), `${ref} must exist`);
  }
});

test('every script the skill tells an agent to run exists', () => {
  const mentioned = [...skillText().matchAll(/scripts\/[\w./-]+\.(?:mjs|py)/g)].map((m) => m[0]);
  assert.ok(mentioned.length >= 4, 'the skill should name its scripts');
  for (const rel of new Set(mentioned)) assert.ok(fs.existsSync(path.join(SKILL, rel)), `${rel} is named in SKILL.md but missing`);
});

test('nothing specific to one project leaks into the shared skill', () => {
  for (const file of files(SKILL)) {
    const text = fs.readFileSync(file, 'utf8');
    const hit = text.match(PROJECT_WORDS);
    assert.equal(hit, null, `${path.relative(SKILL, file)} mentions "${hit?.[0]}"; project facts belong in the project's binding file`);
  }
});
