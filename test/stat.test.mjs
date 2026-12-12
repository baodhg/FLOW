import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import {
  bar,
  cmdStat,
  blockedBy,
  buildPayload,
  claudeEvents,
  codexEvents,
  collectUsage,
  agentColumns,
  maybeSendInBackground,
  parseSince,
  readMarks,
  recordMark,
  renderTable,
  pendingRange,
  shouldAsk,
  summarize,
} from '../lib/stat.mjs';
import { agentSlug, detectAgent } from '../lib/agent.mjs';
import worker, { shapeSummary, validateUsage } from '../telemetry/worker.js';

const HOME = path.resolve(import.meta.dirname, '..');
const CLI = path.join(HOME, 'bin', 'flow.mjs');
const SKILLS = new Set(['flow', 'flow-plan', 'flow-post', 'flow-report']);
const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, text);
};
const jsonl = (...rows) => `${rows.map((r) => JSON.stringify(r)).join('\n')}\n`;
const ts = '2026-12-10T09:00:00.000Z';
const day = (iso) => {
  const d = new Date(iso);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

function sandbox() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'flow-stat-'));
  const env = {
    ...process.env,
    HOME: root,
    USERPROFILE: root,
    CLAUDE_CONFIG_DIR: path.join(root, '.claude'),
    CODEX_HOME: path.join(root, '.codex'),
    AGENT_FLOW_USER: path.join(root, '.agent-flow', 'user.json'),
    FLOW_STAT_CACHE: path.join(root, '.agent-flow', 'stat-cache.json'),
    FLOW_MARKS_DIR: path.join(root, '.agent-flow', 'marks'),
    FLOW_STAT_URL: '',
    NO_COLOR: '1',
  };
  delete env.CI;
  delete env.DO_NOT_TRACK;
  delete env.FLOW_TELEMETRY;
  return { root, env, run: (...args) => spawnSync(process.execPath, [CLI, ...args], { cwd: root, env, encoding: 'utf8' }) };
}

const claudeSkill = (skill, sessionId = 's1', timestamp = ts) => ({
  type: 'assistant',
  sessionId,
  timestamp,
  cwd: '/work/app',
  message: { content: [{ type: 'tool_use', name: 'Skill', input: { skill } }] },
});

test('Claude: a Skill call and a slash command count; skills outside the pack do not', () => {
  const raw = jsonl(
    claudeSkill('flow-plan'),
    claudeSkill('flow-harness:flow-post'),
    claudeSkill('anthropic-skills:pdf'),
    { type: 'user', sessionId: 's1', timestamp: ts, message: { content: '<command-name>/flow-report</command-name>' } },
  );
  const got = claudeEvents(raw, SKILLS).map((e) => e.s);
  assert.deepEqual(got, ['flow-plan', 'flow-post', 'flow-report']);
});

test('Codex: reading SKILL.md counts, editing it or the session preamble does not', () => {
  const meta = { timestamp: ts, type: 'session_meta', payload: { id: 'c1', cwd: '/work/app', base_instructions: 'skills/flow-plan/SKILL.md skills/flow/SKILL.md' } };
  const call = (cmd) => ({ timestamp: ts, type: 'response_item', payload: { type: 'function_call', name: 'shell', arguments: JSON.stringify({ command: cmd }) } });
  const raw = jsonl(meta, call('cat ~/.agents/skills/flow-plan/SKILL.md'), call('apply_patch skills/flow-post/SKILL.md'), call('Get-Content C:\\\\Users\\\\a\\\\skills\\\\flow\\\\SKILL.md'));
  const got = codexEvents(raw, SKILLS);
  assert.deepEqual(got.map((e) => e.s), ['flow-plan', 'flow']);
  assert.ok(got.every((e) => e.session === 'c1'));
});

test('Codex: sessions inside a flow-harness checkout are skill development, not use', () => {
  const dev = fs.mkdtempSync(path.join(os.tmpdir(), 'flow-dev-'));
  write(path.join(dev, 'package.json'), '{"name":"flow-harness"}');
  const raw = jsonl(
    { timestamp: ts, type: 'session_meta', payload: { id: 'c2', cwd: dev } },
    { timestamp: ts, type: 'response_item', payload: { type: 'function_call', arguments: '{"command":"cat skills/flow-plan/SKILL.md"}' } },
  );
  assert.deepEqual(codexEvents(raw, SKILLS), []);
});

test('summary counts distinct sessions, splits by agent and lists unused skills', () => {
  const d = day(ts);
  const events = [
    { d, s: 'flow-plan', agent: 'claude', session: 'a' },
    { d, s: 'flow-plan', agent: 'claude', session: 'a' },
    { d, s: 'flow-plan', agent: 'codex', session: 'b' },
    { d, s: 'flow', agent: 'codex', session: 'b' },
  ];
  const rows = summarize(events, SKILLS, { since: d, until: d });
  assert.deepEqual(rows[0], { skill: 'flow-plan', sessions: 2, agents: { claude: 1, codex: 1 }, last: d });
  assert.equal(rows.find((r) => r.skill === 'flow-report').sessions, 0);
});

test('bars scale to the largest value and never vanish for a nonzero count', () => {
  assert.equal(bar(10, 10), '████████████');
  assert.equal(bar(1, 1000), '▏');
  assert.equal(bar(0, 10), '');
});

test('since accepts Nd or a date', () => {
  assert.equal(parseSince('7d', '2026-12-11'), '2026-12-05');
  assert.equal(parseSince('2026-12-01', '2026-12-11'), '2026-12-01');
  assert.equal(parseSince(undefined, '2026-12-11'), '2026-11-12');
});

test('payload carries only counts per day and agent, and the server accepts it', () => {
  const events = [
    { d: '2026-12-09', s: 'flow-plan', agent: 'claude', session: '/Users/someone/.claude/projects/secret-repo/x.jsonl' },
    { d: '2026-12-09', s: 'flow-plan', agent: 'claude', session: 'other' },
    { d: '2026-12-10', s: 'flow', agent: 'codex', session: 'c' },
    { d: '2026-12-11', s: 'flow', agent: 'codex', session: 'today, not complete' },
  ];
  const id = '0f8fad5b-d9cb-469f-a165-70867728950e';
  const p = buildPayload(events, { id, version: '1.4.0', from: '2026-12-09', through: '2026-12-10', platform: 'darwin' });
  assert.deepEqual(p, {
    schema: 1,
    id,
    v: '1.4.0',
    os: 'darwin',
    days: [
      { d: '2026-12-09', agent: 'claude', counts: { 'flow-plan': 2 } },
      { d: '2026-12-10', agent: 'codex', counts: { flow: 1 } },
    ],
  });
  assert.doesNotMatch(JSON.stringify(p), /secret-repo|Users/);
  assert.equal(validateUsage(p, new Date('2026-12-11T00:00:00Z').getTime()), '');
});

test('server rejects extra fields, foreign skill names and bad ids', () => {
  const now = new Date('2026-12-11T00:00:00Z').getTime();
  const ok = { schema: 1, id: '0f8fad5b-d9cb-469f-a165-70867728950e', v: '1.4.0', os: 'linux', days: [{ d: '2026-12-10', agent: 'codex', counts: { flow: 1 } }] };
  assert.equal(validateUsage({ ...ok, repo: 'x' }, now), 'keys');
  assert.equal(validateUsage({ ...ok, id: 'me@example.com' }, now), 'id');
  assert.equal(validateUsage({ ...ok, days: [{ d: '2026-12-10', agent: 'codex', counts: { 'my-private-skill': 1 } }] }, now), 'skill');
  assert.equal(validateUsage({ ...ok, days: [{ d: '2026-12-10', agent: 'codex', counts: { flow: 1 }, cwd: '/x' }] }, now), 'day');
  assert.equal(validateUsage({ ...ok, days: [{ d: '2030-01-01', agent: 'codex', counts: { flow: 1 } }] }, now), 'd');
});

test('server summary folds agents into one row per skill', () => {
  const s = shapeSummary(
    [
      { skill: 'flow', agent: 'claude', n: 2, last: '2026-12-09' },
      { skill: 'flow', agent: 'codex', n: 5, last: '2026-12-10' },
    ],
    { since: '2026-11-11', until: '2026-12-10', installs: 3 },
  );
  assert.deepEqual(s.skills, [{ skill: 'flow', sessions: 7, claude: 2, codex: 5, agents: { codex: 5, claude: 2 }, last: '2026-12-10' }]);
  assert.deepEqual(s.agents, { codex: 5, claude: 2 });
});

test('CI, DO_NOT_TRACK and FLOW_TELEMETRY=0 always turn sharing off', () => {
  assert.equal(blockedBy({ CI: 'true' }), 'CI');
  assert.equal(blockedBy({ DO_NOT_TRACK: '1' }), 'DO_NOT_TRACK');
  assert.equal(blockedBy({ FLOW_TELEMETRY: 'off' }), 'FLOW_TELEMETRY');
  assert.equal(blockedBy({ DO_NOT_TRACK: '0' }), '');
});

test('consent is asked only in a terminal, only once, and only when a server exists', () => {
  const env = { FLOW_STAT_URL: 'https://stat.example' };
  const fresh = { telemetry: {} };
  assert.equal(shouldAsk({ cmd: 'where', env, isTTY: true, prefs: fresh }), true);
  assert.equal(shouldAsk({ cmd: 'where', env, isTTY: false, prefs: fresh }), false);
  assert.equal(shouldAsk({ cmd: 'where', env: { ...env, CI: '1' }, isTTY: true, prefs: fresh }), false);
  assert.equal(shouldAsk({ cmd: 'where', env: { FLOW_STAT_URL: '' }, isTTY: true, prefs: fresh }), false);
  assert.equal(shouldAsk({ cmd: 'where', env, isTTY: true, prefs: { telemetry: { askedAt: '2026-12-01' } } }), false);
  assert.equal(shouldAsk({ cmd: 'hook', env, isTTY: true, prefs: fresh }), false);
});

test('flow stat reads Claude and Codex history and caches it', () => {
  const { root, env, run } = sandbox();
  const now = new Date().toISOString();
  write(path.join(root, '.claude', 'projects', 'app', 'a.jsonl'), jsonl(claudeSkill('flow-plan', 'a', now), claudeSkill('flow', 'a', now)));
  write(
    path.join(root, '.codex', 'sessions', '2026', '12', 'b.jsonl'),
    jsonl({ timestamp: now, type: 'session_meta', payload: { id: 'b', cwd: root } }, { timestamp: now, type: 'response_item', payload: { type: 'function_call', arguments: '{"command":"cat skills/flow-plan/SKILL.md"}' } }),
  );
  const r = run('stat', '--json');
  assert.equal(r.status, 0, r.stderr);
  const data = JSON.parse(r.stdout);
  const plan = data.skills.find((s) => s.skill === 'flow-plan');
  assert.deepEqual([plan.sessions, plan.agents.claude, plan.agents.codex], [2, 1, 1]);
  assert.ok(fs.existsSync(env.FLOW_STAT_CACHE));
  const table = run('stat');
  assert.match(table.stdout, /flow-plan\s+█+\s+2\s+1\s+1\s+hôm nay/);
  assert.match(table.stdout, /Chia sẻ ẩn danh: TẮT/);
});

test('share on/off round-trips, keeps the id, and preview prints only the payload fields', () => {
  const { env, run } = sandbox();
  assert.match(run('stat', 'share', 'on').stdout, /Đã bật/);
  const prefs = JSON.parse(fs.readFileSync(env.AGENT_FLOW_USER, 'utf8'));
  assert.match(prefs.telemetry.id, /^[0-9a-f-]{36}$/);
  assert.equal(prefs.telemetry.enabled, true);
  const preview = run('stat', 'share', 'preview').stdout;
  assert.deepEqual(Object.keys(JSON.parse(preview.slice(0, preview.lastIndexOf('}') + 1))).sort(), ['days', 'id', 'os', 'schema', 'v']);
  assert.match(run('stat', 'share', 'off').stdout, /Đã tắt/);
  const after = JSON.parse(fs.readFileSync(env.AGENT_FLOW_USER, 'utf8'));
  assert.deepEqual(Object.keys(after), ['telemetry']);
  assert.equal(after.telemetry.enabled, false);
  assert.equal(after.telemetry.id, prefs.telemetry.id);
});

test('background send fires at most once a day and never without a server', () => {
  const { env } = sandbox();
  const prev = process.env.AGENT_FLOW_USER;
  process.env.AGENT_FLOW_USER = env.AGENT_FLOW_USER;
  try {
    write(env.AGENT_FLOW_USER, JSON.stringify({ telemetry: { enabled: true, id: 'x', sentThrough: '2026-12-01' } }));
    const calls = [];
    const spawnFn = (...a) => {
      calls.push(a);
      return { unref() {} };
    };
    const base = { home: HOME, spawnFn, now: new Date('2026-12-11T10:00:00').getTime() };
    assert.equal(maybeSendInBackground({ ...base, env: { FLOW_STAT_URL: '' } }), false);
    assert.equal(maybeSendInBackground({ ...base, env: { FLOW_STAT_URL: 'https://stat.example', CI: '1' } }), false);
    assert.equal(maybeSendInBackground({ ...base, env: { FLOW_STAT_URL: 'https://stat.example' } }), true);
    assert.equal(maybeSendInBackground({ ...base, env: { FLOW_STAT_URL: 'https://stat.example' } }), false);
    assert.equal(calls.length, 1);
    assert.deepEqual(calls[0][1].slice(-3), ['stat', 'share', 'send']);
  } finally {
    if (prev === undefined) delete process.env.AGENT_FLOW_USER;
    else process.env.AGENT_FLOW_USER = prev;
  }
});

test('collectUsage ignores files older than the window', () => {
  const { root } = sandbox();
  const file = path.join(root, '.claude', 'projects', 'app', 'old.jsonl');
  write(file, jsonl(claudeSkill('flow', 'old', '2020-01-01T00:00:00Z')));
  fs.utimesSync(file, new Date('2020-01-01'), new Date('2020-01-01'));
  const r = collectUsage({ home: HOME, since: '2026-01-01', roots: { claude: [path.join(root, '.claude', 'projects')], codex: [] }, cacheFile: path.join(root, 'c.json') });
  assert.equal(r.events.length, 0);
});

test('a long gap sends at most the last 30 days, so an old backlog never gets rejected forever', () => {
  assert.deepEqual(pendingRange({ sentThrough: '2026-01-01' }, '2026-12-11'), { from: '2026-11-11', through: '2026-12-10' });
  assert.deepEqual(pendingRange({ sentThrough: '2026-12-08' }, '2026-12-11'), { from: '2026-12-09', through: '2026-12-10' });
  assert.deepEqual(pendingRange({ sentThrough: '2026-12-10' }, '2026-12-11'), { from: '2026-12-11', through: '2026-12-10' });
});

test('server turns away a flood from one address before touching the database', async () => {
  const env = { PER_IP: { limit: async () => ({ success: false }) }, DB: { prepare() { throw new Error('database touched'); } } };
  const res = await worker.fetch(new Request('https://x/v1/usage', { method: 'POST', body: '{}', headers: { 'cf-connecting-ip': '203.0.113.9' } }), env);
  assert.equal(res.status, 429);
});

test('agent names fold to one short id; unknown agents keep their own slug', () => {
  assert.equal(agentSlug('claude-code_2-1-337_agent'), 'claude');
  assert.equal(agentSlug('codex-cli-0.5.1'), 'codex');
  assert.equal(agentSlug('Antigravity'), 'agy');
  assert.equal(agentSlug('grok'), 'grok');
  assert.equal(agentSlug('zed-agent_1_2'), 'zed-agent');
  assert.equal(agentSlug('../../etc'), '');
});

test('the agent comes from AI_AGENT, then agent env vars, then the parent processes', () => {
  assert.deepEqual(detectAgent({ AI_AGENT: 'claude-code_2_agent', CLAUDE_CODE_SESSION_ID: 'abc' }, []), { agent: 'claude', session: 'abc' });
  assert.equal(detectAgent({ CODEX_SANDBOX: 'seatbelt' }, []).agent, 'codex');
  assert.equal(detectAgent({ GEMINI_CLI: '1' }, []).agent, 'gemini');
  const chain = [{ pid: 40, name: '/bin/zsh' }, { pid: 30, name: '/opt/grok/bin/grok' }, { pid: 1, name: 'launchd' }];
  assert.deepEqual(detectAgent({}, chain), { agent: 'grok', session: 'pid-30' });
  assert.deepEqual(detectAgent({}, [{ pid: 40, name: 'bash' }]), { agent: 'unknown', session: 'pid-40' });
});

test('marks count any agent once per session; Claude and Codex marks are left to their history', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'flow-marks-'));
  const now = new Date('2026-12-10T09:00:00');
  const mark = (skill, env, chain = []) => recordMark(skill, { home: HOME, env, chain, now, dir });
  assert.equal(mark('flow-plan', { AI_AGENT: 'grok' }, [{ pid: 7, name: 'grok' }]), true);
  assert.equal(mark('flow-plan', { AI_AGENT: 'grok' }, [{ pid: 7, name: 'grok' }]), true);
  assert.equal(mark('flow-plan', { AI_AGENT: 'antigravity', AGY_SESSION_ID: 's9' }), true);
  assert.equal(mark('flow-plan', { CLAUDECODE: '1', CLAUDE_CODE_SESSION_ID: 'c1' }), true);
  assert.equal(mark('not-a-pack-skill', { AI_AGENT: 'grok' }), false);
  const events = readMarks(dir, '2026-12-01', new Set(['flow-plan']));
  assert.deepEqual(events.map((e) => e.agent).sort(), ['agy', 'grok', 'grok']);
  const [row] = summarize(events, new Set(['flow-plan']), { since: '2026-12-01', until: '2026-12-10' });
  assert.deepEqual(row.agents, { agy: 1, grok: 1 });
  assert.doesNotMatch(fs.readFileSync(path.join(dir, '2026-12.jsonl'), 'utf8'), /Users|home/);
});

test('flow mark is silent, exits 0 even for nonsense, and flow stat shows the new agent', () => {
  const { root, env, run } = sandbox();
  const marked = spawnSync(process.execPath, [CLI, 'mark', 'flow-review'], { cwd: root, env: { ...env, AI_AGENT: 'grok' }, encoding: 'utf8' });
  assert.equal(marked.status, 0);
  assert.equal(marked.stdout + marked.stderr, '');
  assert.equal(run('mark', 'no such skill; rm -rf /').status, 0);
  assert.equal(run('mark').status, 0);
  const data = JSON.parse(run('stat', '--json').stdout);
  assert.deepEqual(data.skills.find((s) => s.skill === 'flow-review').agents, { grok: 1 });
  assert.match(run('stat').stdout, /Grok/);
});

test('the table gives the busiest agents a column each and folds the rest into khác', () => {
  const rows = [
    { skill: 'flow', sessions: 15, agents: { codex: 6, claude: 4, gemini: 2, agy: 2, grok: 1 }, last: '2026-12-10' },
  ];
  assert.deepEqual(agentColumns(rows), { shown: ['codex', 'claude', 'agy'], folded: ['gemini', 'grok'] });
  const table = renderTable(rows, { since: '2026-12-01', until: '2026-12-10' });
  assert.match(table, /Codex\s+Claude\s+Antigravity\s+khác/);
  assert.match(table, /flow\s+█+\s+15\s+6\s+4\s+2\s+3\s/);
});

test('the server takes any agent name, but not junk or a flood of agents', () => {
  const now = new Date('2026-12-11T00:00:00Z').getTime();
  const base = { schema: 1, id: '0f8fad5b-d9cb-469f-a165-70867728950e', v: '1.6.0', os: 'linux' };
  const day = (agent) => ({ d: '2026-12-10', agent, counts: { flow: 1 } });
  assert.equal(validateUsage({ ...base, days: [day('grok'), day('agy'), day('zed-agent')] }, now), '');
  assert.equal(validateUsage({ ...base, days: [day('Grok Agent')] }, now), 'agent');
  assert.equal(validateUsage({ ...base, days: Array.from({ length: 13 }, (_, i) => day(`agent${i}`)) }, now), 'agent');
});

test('share forget deletes what was sent, then turns sharing off with a fresh id next time', async () => {
  const { env } = sandbox();
  const prev = process.env.AGENT_FLOW_USER;
  const realFetch = globalThis.fetch;
  process.env.AGENT_FLOW_USER = env.AGENT_FLOW_USER;
  const id = '00000000-0000-4000-8000-000000000001';
  const calls = [];
  const lines = [];
  try {
    write(env.AGENT_FLOW_USER, JSON.stringify({ telemetry: { enabled: true, id, sentThrough: '2026-12-01' } }));
    const run = () => cmdStat({ _: ['share', 'forget'] }, { home: HOME, version: '1.6.0', env: { FLOW_STAT_URL: 'https://stat.example' }, log: (line) => lines.push(line) });
    globalThis.fetch = async () => new Response('{}', { status: 503 });
    assert.equal(await run(), 1);
    assert.equal(JSON.parse(fs.readFileSync(env.AGENT_FLOW_USER, 'utf8')).telemetry.enabled, true);
    globalThis.fetch = async (url, init) => {
      calls.push({ url, method: init.method, body: JSON.parse(init.body) });
      return new Response('{"ok":true,"removed":3}');
    };
    assert.equal(await run(), 0);
    assert.deepEqual(calls, [{ url: 'https://stat.example/v1/usage', method: 'DELETE', body: { id } }]);
    const after = JSON.parse(fs.readFileSync(env.AGENT_FLOW_USER, 'utf8')).telemetry;
    assert.equal(after.enabled, false);
    assert.equal(after.id, null);
    assert.match(lines.at(-1), /Đã xoá/);
  } finally {
    globalThis.fetch = realFetch;
    if (prev === undefined) delete process.env.AGENT_FLOW_USER;
    else process.env.AGENT_FLOW_USER = prev;
  }
});
