import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fold, rank, tokens } from '../lib/search.mjs';

const CLI = path.resolve(import.meta.dirname, '..', 'bin', 'flow.mjs');

const DOCS = [
  { id: 'xoa-worktree-sau-khi-pr-merge', fields: { name: 'xoa-worktree-sau-khi-pr-merge', description: 'Dọn worktree, nhánh và sidebar Orca sau khi PR đã merge', body: 'Chạy orca worktree list --json, gỡ worktree, xoá nhánh.' } },
  { id: 'ngan-sach-test-tren-may', fields: { name: 'ngan-sach-test-tren-may', description: 'Ngân sách test trên máy: không chạy cả bộ e2e khi sửa một module', body: 'Dùng pnpm test --filter. Worktree khác có thể đang chạy test.' } },
  { id: 'khong-co-author', fields: { name: 'khong-co-author-claude-trong-commit', description: 'Không thêm Co-Authored-By vào commit của repo này', body: 'Commit sạch trailer.' } },
  { id: 'docker', fields: { name: 'tu-don-docker-khi-o-ao-phinh', description: 'Tự dọn image Docker khi ổ ảo phình quá 25 GB', body: 'docker system prune theo nhãn.' } },
];

test('folding drops Vietnamese marks so typed and untyped queries meet', () => {
  assert.equal(fold('Dọn Worktree sau khi PR đã merge'), 'don worktree sau khi pr da merge');
  assert.deepEqual(tokens('xoa-worktree-sau-khi-pr-merge'), ['xoa', 'worktree', 'sau', 'khi', 'pr', 'merge']);
});

test('the memory that matches the intent ranks first even when worded differently', () => {
  const hits = rank(DOCS, 'dọn worktree sau merge');
  assert.equal(hits[0].id, 'xoa-worktree-sau-khi-pr-merge');
  assert.ok(hits[0].score > hits[1]?.score || hits.length === 1);
  assert.equal(rank(DOCS, 'don worktree sau merge')[0].id, 'xoa-worktree-sau-khi-pr-merge', 'no marks typed');
  assert.equal(rank(DOCS, 'co-authored trailer')[0].id, 'khong-co-author');
});

test('a word that matches only the body ranks below one that matches the name', () => {
  const hits = rank(DOCS, 'worktree');
  assert.equal(hits[0].id, 'xoa-worktree-sau-khi-pr-merge');
  assert.ok(hits.some((h) => h.id === 'ngan-sach-test-tren-may'));
});

test('ranking returns at most k results and nothing for words that appear nowhere', () => {
  assert.equal(rank(DOCS, 'worktree test docker commit', { k: 2 }).length, 2);
  assert.deepEqual(rank(DOCS, 'kubernetes'), []);
  assert.equal(rank(DOCS, 'worktrees')[0].id, 'xoa-worktree-sau-khi-pr-merge', 'plural still finds it');
});

test('flow memory --text lists the best matches first and caps the list', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'flow-search-'));
  spawnSync('git', ['init', '-q', '-b', 'main'], { cwd: dir });
  assert.equal(spawnSync(process.execPath, [CLI, 'init'], { cwd: dir }).status, 0);
  const mem = path.join(dir, '.flow', 'memory');
  for (const d of DOCS) {
    fs.writeFileSync(path.join(mem, `feedback--${d.fields.name}.md`), `---\nname: ${d.fields.name}\ndescription: ${d.fields.description}\ntype: feedback\n---\n${d.fields.body}\n`);
  }
  for (let i = 0; i < 20; i++) fs.writeFileSync(path.join(mem, `project--filler-${i}.md`), `---\nname: filler-${i}\ndescription: ghi chú worktree số ${i}\ntype: project\n---\nworktree\n`);
  const out = spawnSync(process.execPath, [CLI, 'memory', '--text', 'dọn worktree sau merge'], { cwd: dir, encoding: 'utf8' }).stdout.trim().split('\n');
  assert.match(out[0], /xoa-worktree-sau-khi-pr-merge/);
  assert.ok(out.filter((l) => /^(feedback|project)/.test(l)).length <= 8, out.join('\n'));
  assert.match(out.at(-1), /--all/);
  const all = spawnSync(process.execPath, [CLI, 'memory', '--text', 'worktree', '--all'], { cwd: dir, encoding: 'utf8' }).stdout;
  assert.ok(all.split('\n').filter((l) => /^(feedback|project)/.test(l)).length >= 22, all);
  fs.rmSync(dir, { recursive: true, force: true });
});
