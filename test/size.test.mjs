import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { assessSize } from '../lib/size.mjs';

const CLI = path.resolve(import.meta.dirname, '..', 'bin', 'flow.mjs');
const flow = (dir, ...args) => spawnSync(process.execPath, [CLI, ...args], { cwd: dir, encoding: 'utf8' });
const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};
const f = (file, repo = 'app') => ({ repo, file });

test('one module and a couple of files is S', () => {
  const r = assessSize({ files: [f('src/loans/renew.mjs'), f('src/loans/renew.test.mjs')], modules: ['src/loans'] });
  assert.equal(r.size, 'S');
  assert.equal(r.score, 1);
  assert.equal(r.review, false);
});

test('several modules or many files is M, with the reason spelled out', () => {
  const r = assessSize({ files: [f('src/loans/a.mjs'), f('src/members/b.mjs')], modules: ['src/loans', 'src/members'] });
  assert.equal(r.size, 'M');
  assert.ok(r.reasons.some((x) => /2 module/.test(x)), r.reasons.join(' | '));
  const many = assessSize({ files: ['a', 'b', 'c', 'd'].map((x) => f(`src/loans/${x}.mjs`)), modules: ['src/loans'] });
  assert.equal(many.size, 'M');
});

test('schema, contracts, money or auth, a critical rule, or a second repo make it L', () => {
  const cases = {
    schema: [f('db/migrations/0004_add_member.sql')],
    contract: [f('api/openapi.yaml')],
    money: [f('src/payments/charge.ts')],
    auth: [f('src/auth/session.ts')],
  };
  for (const [name, files] of Object.entries(cases)) {
    const r = assessSize({ files, modules: ['x'] });
    assert.equal(r.size, 'L', `${name}: ${r.reasons.join(' | ')}`);
    assert.equal(r.review, true, name);
  }
  const critical = assessSize({ files: [f('data/loans.json')], modules: [], criticalRules: ['R-001'] });
  assert.equal(critical.size, 'L');
  assert.ok(critical.reasons.some((x) => x.includes('R-001')));
  const repos = assessSize({ files: [f('src/a.ts', 'api'), f('src/b.ts', 'web')], modules: ['api/src', 'web/src'] });
  assert.equal(repos.size, 'L');
  assert.ok(repos.reasons.some((x) => /2 repo/.test(x)));
});

test('a contract read by another repo doubles the impact score', () => {
  const one = assessSize({ files: [f('api/openapi.yaml', 'api')], modules: ['api'] });
  const two = assessSize({ files: [f('api/openapi.yaml', 'api'), f('src/client.ts', 'web')], modules: ['api', 'web/src'] });
  assert.equal(two.score, one.score * 2 * 2);
});

test('the review threshold comes from the profile', () => {
  const files = [f('src/loans/a.mjs'), f('src/members/b.mjs'), f('src/books/c.mjs')];
  const mods = ['src/loans', 'src/members', 'src/books'];
  assert.equal(assessSize({ files, modules: mods, humanReviewAt: 6 }).review, false);
  assert.equal(assessSize({ files, modules: mods, humanReviewAt: 5 }).review, true);
});

test('flow size reads the changed files and prints the size with its reasons', (t) => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'flow-size-')));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = () => {};\n');
  spawnSync('git', ['init', '-q', '-b', 'main'], { cwd: dir });
  assert.equal(flow(dir, 'init').status, 0);
  spawnSync('git', ['add', '-A'], { cwd: dir });
  spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.com', 'commit', '-qm', 'init'], { cwd: dir });
  write(path.join(dir, 'src', 'loans', 'renew.mjs'), 'export const renew = () => 1;\n');
  const small = flow(dir, 'size');
  assert.equal(small.status, 0, small.stderr);
  assert.match(small.stdout, /^Cỡ: S\b/m);
  write(path.join(dir, 'db', 'migrations', '0002_due.sql'), 'alter table loans add due date;\n');
  const big = JSON.parse(flow(dir, 'size', '--changed', '--json').stdout);
  assert.equal(big.size, 'L');
  assert.ok(big.reasons.some((x) => /schema/.test(x)), big.reasons.join(' | '));
  const one = JSON.parse(flow(dir, 'size', '--path', 'src/loans/renew.mjs', '--json').stdout);
  assert.equal(one.size, 'S');
});
