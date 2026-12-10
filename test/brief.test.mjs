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

function library(t) {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'flow-brief-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = () => {};\n');
  write(path.join(dir, 'src', 'members', 'card.mjs'), 'export const card = () => {};\n');
  write(path.join(dir, 'src', 'loans', 'CONTEXT.md'), '# loans\n\nKhoản mượn: tạo, gia hạn, quá hạn. Hạn trả lưu theo UTC.\n');
  spawnSync('git', ['init', '-q', '-b', 'main'], { cwd: dir });
  assert.equal(flow(dir, 'init').status, 0);
  const rule = (title, severity, scope) => assert.equal(flow(dir, 'rules', 'new', '--title', title, '--severity', severity, ...(scope ? ['--scope', scope] : [])).status, 0);
  rule('Gia hạn không vượt quá hai lần', 'high', 'src/loans/**');
  rule('Không log số thẻ thành viên', 'critical', 'src/members/**');
  rule('Không commit khoá bí mật', 'critical', '');
  const mem = path.join(dir, '.flow', 'memory');
  write(path.join(mem, 'feedback--gia-han-tinh-tu-han-cu.md'), '---\nname: gia-han-tinh-tu-han-cu\ndescription: Gia hạn khoản mượn tính từ hạn cũ, không tính từ hôm nay\ntype: feedback\n---\nNgười dùng chốt.\n');
  for (let i = 0; i < 40; i++) write(path.join(mem, `project--ghi-chu-${i}.md`), `---\nname: ghi-chu-${i}\ndescription: ghi chú vận hành số ${i} về máy chủ và sao lưu\ntype: project\n---\n${'chi tiết vận hành '.repeat(30)}\n`);
  write(path.join(dir, '.flow', 'gates', 'loans.md'), '---\nname: loans-change\ntitle: Đổi luật mượn\nwhen: ["src/loans/**"]\n---\n## explore\nĐọc luật mượn.\n');
  assert.equal(flow(dir, 'plan', 'new', 'renewals', '--title', 'Gia hạn').status, 0);
  const planFile = fs.readdirSync(path.join(dir, '.flow', 'plans', 'active')).find((f) => f.includes('renewals'));
  fs.appendFileSync(path.join(dir, '.flow', 'plans', 'active', planFile), '\n- [ ] **T9** Sửa `src/loans/renew.mjs` cho đúng hạn mới\n');
  assert.equal(flow(dir, 'reindex').status, 0);
  return dir;
}

test('brief gathers rules, memory, gates, module context and open plans for the files at hand', (t) => {
  const dir = library(t);
  const run = flow(dir, 'brief', '--path', 'src/loans/renew.mjs', '--task', 'gia hạn khoản mượn tính từ hạn cũ');
  assert.equal(run.status, 0, run.stderr);
  const out = run.stdout;
  assert.match(out, /Gia hạn không vượt quá hai lần/);
  assert.match(out, /Không commit khoá bí mật/, 'critical rules without a scope always apply');
  assert.doesNotMatch(out, /Không log số thẻ thành viên/, 'a rule for another folder stays out');
  const memLines = out.split('\n').filter((l) => /ghi-chu-|gia-han-tinh/.test(l));
  assert.match(memLines[0], /gia-han-tinh-tu-han-cu/);
  assert.ok(memLines.length <= 5, memLines.join('\n'));
  assert.match(out, /loans-change/);
  assert.match(out, /src\/loans\/CONTEXT\.md/);
  assert.match(out, /Hạn trả lưu theo UTC/);
  assert.match(out, /renewals/);
  assert.ok(Buffer.byteLength(out) <= 3000, `${Buffer.byteLength(out)} bytes`);
});

test('a tight byte budget keeps the rules and drops the least important parts first', (t) => {
  const dir = library(t);
  const out = flow(dir, 'brief', '--path', 'src/loans/renew.mjs', '--max', '600').stdout;
  assert.ok(Buffer.byteLength(out) <= 600, `${Buffer.byteLength(out)} bytes`);
  assert.match(out, /Gia hạn không vượt quá hai lần/);
  assert.match(out, /--max/, 'says that it cut something');
});

test('brief --json gives agents the same parts as data', (t) => {
  const dir = library(t);
  const data = JSON.parse(flow(dir, 'brief', '--path', 'src/loans/renew.mjs', '--json').stdout);
  assert.deepEqual(Object.keys(data).sort(), ['contexts', 'gates', 'memory', 'plans', 'rules', 'size']);
  assert.equal(data.rules.length, 2);
  assert.ok(data.contexts[0].file.endsWith('src/loans/CONTEXT.md'));
});

test('brief outside a FLOW repository says so instead of failing', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'flow-brief-none-'));
  const run = flow(dir, 'brief', '--path', 'a.js');
  assert.equal(run.status, 0);
  assert.match(run.stdout, /chưa dùng FLOW/);
  fs.rmSync(dir, { recursive: true, force: true });
});

test('only a critical rule aimed at specific files raises the size to L', (t) => {
  const dir = library(t);
  assert.equal(flow(dir, 'rules', 'new', '--title', 'Dữ liệu mượn là hợp đồng với app', '--severity', 'critical', '--scope', 'data/loans.json').status, 0);
  assert.equal(flow(dir, 'rules', 'new', '--title', 'Không chép mã ngoài', '--severity', 'critical', '--scope', 'src/**').status, 0);
  const wide = JSON.parse(flow(dir, 'brief', '--path', 'src/loans/renew.mjs', '--json').stdout).size;
  assert.equal(wide.size, 'S', wide.why);
  const narrow = JSON.parse(flow(dir, 'brief', '--path', 'data/loans.json', '--json').stdout).size;
  assert.equal(narrow.size, 'L', narrow.why);
});
