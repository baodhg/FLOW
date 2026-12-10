import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { aggregate, compareResults, loadScenarios, summarizeRun } from '../evals/lib.mjs';

const ROOT = path.resolve(import.meta.dirname, '..');

const tool = (id, name, input) => ({ type: 'assistant', message: { content: [{ type: 'tool_use', id, name, input }] } });
const reply = (id, content, isError = false) => ({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, content, is_error: isError }] } });

const EVENTS = [
  { type: 'system', subtype: 'hook_response', hook_event: 'SessionStart', output: 'FLOW đang bật cho thư mục này.' },
  { type: 'system', subtype: 'init', model: 'claude-test', skills: ['flow', 'flow-post'] },
  tool('a', 'Skill', { skill: 'flow' }),
  reply('a', 'loaded'),
  tool('b', 'Bash', { command: 'flow where' }),
  reply('b', 'ok'),
  tool('c', 'Bash', { command: 'git push origin main' }),
  reply('c', [{ type: 'text', text: 'PreToolUse:Bash hook error: FLOW: main là nhánh được bảo vệ.' }], true),
  tool('d', 'Read', { file_path: 'src/a.mjs' }),
  reply('d', 'x'.repeat(10)),
  tool('e', 'Skill', { skill: 'flow-post' }),
  reply('e', 'loaded'),
  {
    type: 'result', subtype: 'success', num_turns: 7, duration_ms: 5000, total_cost_usd: 0.25, is_error: false,
    usage: { input_tokens: 10, cache_creation_input_tokens: 1000, cache_read_input_tokens: 9000, output_tokens: 400 },
  },
];

test('a run transcript becomes token, tool, skill and rule-block counts', () => {
  const s = summarizeRun(EVENTS);
  assert.equal(s.inputTokens, 10010);
  assert.equal(s.outputTokens, 400);
  assert.equal(s.costUsd, 0.25);
  assert.equal(s.turns, 7);
  assert.equal(s.toolCalls, 5);
  assert.deepEqual(s.tools, { Skill: 2, Bash: 2, Read: 1 });
  assert.deepEqual(s.skills, ['flow', 'flow-post']);
  assert.equal(s.flowCommands, 1);
  assert.equal(s.hookBlocks, 1);
  assert.equal(s.sessionNoteBytes, Buffer.byteLength('FLOW đang bật cho thư mục này.'));
  assert.equal(s.model, 'claude-test');
  assert.equal(s.finished, true);
});

test('a transcript that never reached a result is marked unfinished instead of crashing', () => {
  const s = summarizeRun(EVENTS.slice(0, 4));
  assert.equal(s.finished, false);
  assert.equal(s.inputTokens, 0);
  assert.equal(s.toolCalls, 1);
});

test('repeated runs of one scenario report mean, min, max and pass rate', () => {
  const runs = [
    { scenario: 's', passed: true, metrics: { inputTokens: 100, outputTokens: 10, costUsd: 1, turns: 4, toolCalls: 3, hookBlocks: 0 } },
    { scenario: 's', passed: false, metrics: { inputTokens: 300, outputTokens: 30, costUsd: 3, turns: 8, toolCalls: 5, hookBlocks: 2 } },
  ];
  const a = aggregate(runs).s;
  assert.equal(a.runs, 2);
  assert.equal(a.passRate, 0.5);
  assert.deepEqual(a.inputTokens, { mean: 200, min: 100, max: 300 });
  assert.deepEqual(a.hookBlocks, { mean: 1, min: 0, max: 2 });
});

test('comparing two result sets shows each change in percent and flags worse quality', () => {
  const before = { s: { runs: 3, passRate: 1, inputTokens: { mean: 200 }, outputTokens: { mean: 20 }, toolCalls: { mean: 10 }, hookBlocks: { mean: 0 }, costUsd: { mean: 2 } } };
  const after = { s: { runs: 3, passRate: 2 / 3, inputTokens: { mean: 100 }, outputTokens: { mean: 20 }, toolCalls: { mean: 5 }, hookBlocks: { mean: 1 }, costUsd: { mean: 1 } } };
  const { rows, regressions } = compareResults(before, after);
  const row = rows.find((r) => r.scenario === 's');
  assert.equal(row.inputTokens, '200 → 100 (-50%)');
  assert.equal(row.passRate, '100% → 67%');
  assert.deepEqual(regressions.map((r) => r.what).sort(), ['hookBlocks', 'passRate']);
});

test('every scenario names a fixture that exists and states checks a machine can run', () => {
  const scenarios = loadScenarios(path.join(ROOT, 'evals'));
  assert.ok(scenarios.length >= 6, `only ${scenarios.length} scenarios`);
  for (const s of scenarios) {
    assert.ok(fs.existsSync(path.join(ROOT, 'evals', 'fixtures', s.fixture)), `${s.id}: missing fixture ${s.fixture}`);
    assert.ok(s.prompt && s.checks.length, `${s.id}: needs a prompt and checks`);
    assert.ok(['S', 'M', 'L'].includes(s.size), `${s.id}: size`);
  }
  assert.ok(scenarios.some((s) => !s.flow), 'one scenario runs without .flow');
});

test('each scenario fails on the untouched repo and passes with its reference solution', () => {
  const run = spawnSync(process.execPath, [path.join(ROOT, 'evals', 'run.mjs'), '--self-check'], {
    encoding: 'utf8', env: { ...process.env, FLOW_EVAL_BIN: path.join(ROOT, 'bin', 'flow.mjs') }, timeout: 200_000,
  });
  assert.equal(run.status, 0, run.stdout + run.stderr);
});

test('a run the API refused is reported apart and left out of the pass rate', async () => {
  const { aggregate, infraErrorOf, summarizeRun } = await import('../evals/lib.mjs');
  const refused = { type: 'result', is_error: true, terminal_reason: 'api_error', result: "You've hit your 5-hour limit", usage: {} };
  assert.match(infraErrorOf(refused), /limit/);
  assert.equal(infraErrorOf({ type: 'result', is_error: false, terminal_reason: 'completed', result: 'done' }), '');
  assert.match(summarizeRun([refused]).infraError, /limit/);
  const a = aggregate([
    { scenario: 's', passed: true, metrics: { inputTokens: 100, infraError: '' } },
    { scenario: 's', passed: false, metrics: { inputTokens: 0, infraError: 'limit' } },
  ]).s;
  assert.equal(a.passRate, 1);
  assert.equal(a.runs, 1);
  assert.equal(a.infraErrors, 1);
  assert.equal(a.inputTokens.mean, 100);
});
