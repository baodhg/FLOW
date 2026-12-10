import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';

const CLI = path.resolve(import.meta.dirname, '..', 'bin', 'flow.mjs');
const flow = (dir, ...args) => spawnSync(process.execPath, [CLI, ...args], { cwd: dir, encoding: 'utf8' });
const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};

function repo(t) {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'flow-mem-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = () => 0;\n');
  spawnSync('git', ['init', '-q', '-b', 'main'], { cwd: dir });
  assert.equal(flow(dir, 'init').status, 0);
  return dir;
}

test('a memory that says what an existing one says is refused with the file to merge into', (t) => {
  const dir = repo(t);
  assert.equal(flow(dir, 'memory', 'new', '--type', 'feedback', '--name', 'gia hạn tính từ hạn cũ', '--desc', 'Gia hạn khoản mượn tính từ hạn cũ, không tính từ hôm nay').status, 0);
  const again = flow(dir, 'memory', 'new', '--type', 'feedback', '--name', 'gia hạn từ hạn cũ', '--desc', 'Khi gia hạn khoản mượn thì tính từ hạn cũ');
  assert.equal(again.status, 1, again.stdout + again.stderr);
  assert.match(again.stdout + again.stderr, /feedback--gia-han-tinh-tu-han-cu\.md/);
  assert.match(again.stdout + again.stderr, /--force/);
  assert.equal(fs.readdirSync(path.join(dir, '.flow', 'memory')).filter((f) => f.includes('gia-han')).length, 1);
  assert.equal(flow(dir, 'memory', 'new', '--type', 'feedback', '--name', 'gia hạn từ hạn cũ', '--desc', 'Khi gia hạn khoản mượn thì tính từ hạn cũ', '--force').status, 0);
  assert.equal(flow(dir, 'memory', 'new', '--type', 'project', '--name', 'cổng thanh toán sandbox', '--desc', 'Môi trường thử dùng cổng thanh toán sandbox').status, 0);
});

test('doctor flags a memory pointing at a file that is gone and one nobody has used in 90 days', (t) => {
  const dir = repo(t);
  const mem = path.join(dir, '.flow', 'memory');
  write(path.join(mem, 'project--file-cu.md'), `---\nname: file-cu\ndescription: Định dạng ngày nằm ở tệp cũ\ntype: project\ncreated: ${new Date().toISOString().slice(0, 10)}\n---\nXem \`src/khong-co.ts\` và \`src/loans/renew.mjs\`.\n`);
  write(path.join(mem, 'project--ghi-chu-cu.md'), '---\nname: ghi-chu-cu\ndescription: Máy chủ sao lưu chạy lúc hai giờ sáng\ntype: project\ncreated: 2025-01-01\n---\nChi tiết.\n');
  assert.equal(flow(dir, 'reindex').status, 0);
  assert.doesNotMatch(flow(dir, 'doctor').stdout, /ghi-chu-cu.*90 ngày/, 'no memory is idle before usage has been counted for 90 days');
  const stateFile = path.join(dir, '.flow', 'state.json');
  fs.writeFileSync(stateFile, JSON.stringify({ ...JSON.parse(fs.readFileSync(stateFile, 'utf8')), memoryUseSince: '2025-01-01' }));
  write(path.join(mem, 'project--duong-tuong-doi.md'), '---\nname: duong-tuong-doi\ndescription: Hàm gia hạn\ntype: project\n---\nXem `loans/renew.mjs` và `scratchpad/tam.json`.\n');
  const before = flow(dir, 'doctor').stdout;
  assert.match(before, /file-cu.*src\/khong-co\.ts/);
  assert.doesNotMatch(before, /renew\.mjs|duong-tuong-doi/);
  assert.match(before, /90 ngày: ghi-chu-cu/);
  assert.equal(flow(dir, 'brief', '--path', 'src/loans/renew.mjs', '--task', 'máy chủ sao lưu hai giờ sáng').status, 0);
  const state = JSON.parse(fs.readFileSync(path.join(dir, '.flow', 'state.json'), 'utf8'));
  assert.ok(state.memoryUse?.['ghi-chu-cu'], JSON.stringify(state));
  assert.doesNotMatch(flow(dir, 'doctor').stdout, /90 ngày/);
  const listed = flow(dir, 'memory', '--stale').stdout;
  assert.match(listed, /file-cu — trỏ tới tệp không còn: src\/khong-co\.ts/);
});
