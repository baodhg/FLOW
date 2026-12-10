import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { budgetProblems, decideTestBudget } from '../lib/test-budget.mjs';

const CLI = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', 'bin', 'flow.mjs');

const LIBRARY_BUDGET = {
  mode: 'block',
  heavy: [{ match: 'catalog\\.browser\\.test', narrow: ['--test-name-pattern'], why: 'every case starts a browser' }],
  once: [{ match: 'LIBRARY_OFFLINE=1 .*catalog\\.browser\\.test', why: 'CI does not build the offline catalogue' }],
  require: [{ match: '\\bturbo run\\b', with: '--concurrency', why: 'keep the machine responsive' }],
};

function sh(cwd, cmd, args, input) {
  return spawnSync(cmd, args, { cwd, encoding: 'utf8', windowsHide: true, input, env: { ...process.env, AGENT_FLOW_USER: path.join(os.tmpdir(), 'no-such-user.json') } });
}

function repo() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'af-budget-'));
  sh(dir, 'git', ['init', '-q', '-b', 'main']);
  sh(dir, 'git', ['config', 'user.email', 'dev@dev.invalid']);
  sh(dir, 'git', ['config', 'user.name', 'dev']);
  fs.writeFileSync(path.join(dir, 'README.md'), '# loans\n');
  sh(dir, 'git', ['add', '-A']);
  sh(dir, 'git', ['commit', '-qm', 'chore: start']);
  return dir;
}

test('a heavy suite is denied unless the command narrows it to the cases being changed', () => {
  const full = decideTestBudget('node --test test/catalog.browser.test.mjs', LIBRARY_BUDGET);
  assert.equal(full.verdict, 'deny');
  assert.match(full.message, /every case starts a browser/);
  assert.equal(decideTestBudget('node --test --test-name-pattern="renew a loan" test/catalog.browser.test.mjs', LIBRARY_BUDGET), null);
  assert.equal(decideTestBudget('node --test test/loan.unit.test.mjs', LIBRARY_BUDGET), null);
});

test('a local-only suite runs once per commit and only from a clean tree', () => {
  const command = 'LIBRARY_OFFLINE=1 node --test test/catalog.browser.test.mjs';
  assert.equal(decideTestBudget(command, LIBRARY_BUDGET, { onceState: () => ({ clean: true, ranAtHead: false }) }).verdict, 'once');
  const dirty = decideTestBudget(command, LIBRARY_BUDGET, { onceState: () => ({ clean: false, ranAtHead: false }) });
  assert.equal(dirty.verdict, 'deny');
  assert.match(dirty.message, /commit/);
  const again = decideTestBudget(command, LIBRARY_BUDGET, { onceState: () => ({ clean: true, ranAtHead: true, head: 'abcdef1234' }) });
  assert.equal(again.verdict, 'deny');
  assert.match(again.message, /abcdef1/);
});

test('a command that needs a flag is denied without it', () => {
  assert.equal(decideTestBudget('pnpm turbo run lint test build', LIBRARY_BUDGET).verdict, 'deny');
  assert.equal(decideTestBudget('pnpm turbo run lint test build --concurrency=2', LIBRARY_BUDGET), null);
});

test('an absent or switched-off budget never decides anything', () => {
  assert.equal(decideTestBudget('node --test test/catalog.browser.test.mjs', undefined), null);
  assert.equal(decideTestBudget('node --test test/catalog.browser.test.mjs', { ...LIBRARY_BUDGET, mode: 'off' }), null);
});

test('doctor names every malformed budget entry', () => {
  assert.deepEqual(budgetProblems(LIBRARY_BUDGET), []);
  const problems = budgetProblems({ mode: 'loud', heavy: [{ match: '(' }], require: [{ match: 'turbo' }] });
  assert.equal(problems.length, 3, problems.join('\n'));
});

test('the pretool hook enforces the budget: heavy denied, local-only once per commit', () => {
  const dir = repo();
  const hook = (command) => sh(dir, process.execPath, [CLI, 'hook', 'pretool'], JSON.stringify({ tool_name: 'Bash', cwd: dir, tool_input: { command } }));
  try {
    sh(dir, process.execPath, [CLI, 'init']);
    const profileFile = path.join(dir, '.flow', 'profile.json');
    const profile = JSON.parse(fs.readFileSync(profileFile, 'utf8'));
    fs.writeFileSync(profileFile, `${JSON.stringify({ ...profile, testBudget: LIBRARY_BUDGET }, null, 2)}\n`);
    const heavy = hook('node --test test/catalog.browser.test.mjs');
    assert.equal(heavy.status, 2);
    assert.match(heavy.stderr, /FLOW:/);
    assert.equal(hook('node --test --test-name-pattern=renew test/catalog.browser.test.mjs').status, 0);
    const once = 'LIBRARY_OFFLINE=1 node --test test/catalog.browser.test.mjs';
    assert.equal(hook(once).status, 0);
    assert.equal(hook(once).status, 2);
    fs.writeFileSync(path.join(dir, 'README.md'), '# loans and renewals\n');
    assert.equal(hook(once).status, 2);
    sh(dir, 'git', ['commit', '-qam', 'docs: mention renewals']);
    assert.equal(hook(once).status, 0);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('mẫu ngân sách trong skill flow-test chặn lệnh chạy thật nhưng để yên lệnh chỉ nhắc tên bộ test', () => {
  const skill = fs.readFileSync(path.resolve(path.dirname(CLI), '..', 'skills', 'flow-test', 'SKILL.md'), 'utf8');
  const example = skill.split('```json\n')[1].split('```')[0];
  const budget = JSON.parse(`{${example.trim()}}`).testBudget;
  assert.deepEqual(budgetProblems(budget), []);
  const verdict = (command) => decideTestBudget(command, budget, {})?.verdict ?? 'allow';
  assert.equal(verdict('node --test test/catalog.browser.test.mjs'), 'deny');
  assert.equal(verdict('node --test --test-name-pattern=loan test/catalog.browser.test.mjs'), 'allow');
  assert.equal(verdict('pnpm turbo run build'), 'deny');
  assert.equal(verdict('pnpm turbo run build --concurrency=2'), 'allow');
  assert.equal(verdict('LIBRARY_OFFLINE=1 pnpm test'), 'once');
  for (const readOnly of ['grep -rn catalog.browser.test docs', 'pgrep -f "turbo run build"', 'cat <<NOTE\nturbo run lint\nNOTE']) {
    assert.equal(verdict(readOnly), 'allow', readOnly);
  }
});
