import assert from 'node:assert/strict';
import test from 'node:test';
import { releaseTypeProblems, shippedBehaviour } from '../.github/scripts/check-release-types.mjs';

const files = ['bin', 'lib', 'docs', 'skills', 'templates', 'presets', 'install.mjs', 'provenance-allow.json', 'README.md', 'CHANGELOG.md', 'SECURITY.md', '!**/__pycache__'];

test('một commit docs sửa skill bị chặn vì sẽ không được phát hành', () => {
  const problems = releaseTypeProblems([{ title: 'docs: close worktrees after merged handoffs', files: ['skills/flow/SKILL.md'] }], files);
  assert.equal(problems.length, 1);
  assert.match(problems[0], /skills\/flow\/SKILL\.md/);
});

test('một commit fix sửa skill được qua', () => {
  assert.deepEqual(releaseTypeProblems([{ title: 'fix: close worktrees after merge', files: ['skills/flow/SKILL.md'] }], files), []);
});

test('commit chore có dấu phá vỡ được qua vì vẫn phát hành', () => {
  assert.deepEqual(releaseTypeProblems([{ title: 'chore!: drop project hooks', files: ['install.mjs'] }], files), []);
});

test('commit docs chỉ chạm tài liệu được qua', () => {
  assert.deepEqual(releaseTypeProblems([{ title: 'docs: explain the four steps', files: ['README.md', 'docs/README.vi.md', 'CONTRIBUTING.md'] }], files), []);
});

test('commit chore chỉ chạm CI và test được qua', () => {
  assert.deepEqual(releaseTypeProblems([{ title: 'ci: pin actions', files: ['.github/workflows/ci.yml', 'test/core.test.mjs'] }], files), []);
});

test('PR phát hành của release-please được miễn', () => {
  assert.deepEqual(releaseTypeProblems([{ title: 'chore(main): release 1.0.0', files: ['CHANGELOG.md', 'package.json', 'lib/x.mjs'] }], files), []);
});

test('tiêu đề không theo Conventional Commits mà chạm mã gói bị chặn', () => {
  assert.equal(releaseTypeProblems([{ title: 'update hook launcher', files: ['lib/hook-command.mjs'] }], files).length, 1);
});

test('mọi mục mới khai trong files mặc nhiên được coi là hành vi', () => {
  assert.equal(shippedBehaviour('agents/new.md', [...files, 'agents']), true);
  assert.equal(shippedBehaviour('agents/new.md', files), false);
  assert.equal(shippedBehaviour('lib/__pycache__/x.pyc', files), false);
});
