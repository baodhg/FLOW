import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync, realpathSync as fsRealpath } from 'node:fs';

const realpathSync = fsRealpath.native;
import { spawnSync } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';
import { listSessions } from '../lib/sessions.mjs';

test('finds sessions from all accounts without altering history and uses indexed names', () => {
  const home = mkdtempSync(path.join(os.tmpdir(), 'flow-sessions-'));
  try {
    mkdirSync(path.join(home, 'sessions', '2026'), { recursive: true });
    mkdirSync(path.join(home, 'archived_sessions'));
    const file = path.join(home, 'sessions', '2026', 'one.jsonl');
    const original = JSON.stringify({ type: 'session_meta', payload: { id: 'one', cwd: '/project', creator_account_id: 'account-a' } }) + '\n';
    writeFileSync(file, original);
    writeFileSync(path.join(home, 'archived_sessions', 'two.jsonl'), JSON.stringify({ type: 'session_meta', payload: { id: 'two', cwd: '/other', creator_account_id: 'account-b' } }) + '\n');
    writeFileSync(path.join(home, 'session_index.jsonl'), JSON.stringify({ id: 'one', thread_name: 'Named session', updated_at: '2026-01-01T00:00:00Z' }) + '\n');
    const result = listSessions(home);
    assert.equal(result.sessions.length, 2);
    assert.equal(result.sessions.find(x => x.id === 'one').name, 'Named session');
    assert.equal(result.sessions.find(x => x.id === 'two').archived, true);
    const cli = spawnSync(process.execPath, ['bin/flow.mjs', 'sessions', 'Named session', '--json', '--all'], { cwd: process.cwd(), env: { ...process.env, CODEX_HOME: home }, encoding: 'utf8' });
    assert.equal(cli.status, 0, cli.stderr);
    assert.deepEqual(JSON.parse(cli.stdout).map(x => x.id), ['one']);
    assert.equal(readFileSync(file, 'utf8'), original);
  } finally { rmSync(home, { recursive: true, force: true }); }
});

test('finds agents installed outside PATH, newest Orca runtime first', async () => {
  const { agentCommand } = await import('../lib/sessions.mjs');
  const home = mkdtempSync(path.join(os.tmpdir(), 'flow-agent-bin-'));
  try {
    const runtimes = path.join(home, 'Library', 'Application Support', 'orca', 'agent-runtimes');
    for (const v of ['2.1.9', '2.1.10']) { mkdirSync(path.join(runtimes, 'claude', v), { recursive: true }); writeFileSync(path.join(runtimes, 'claude', v, 'claude'), ''); }
    mkdirSync(path.join(runtimes, 'codex', '0.1.0', 'bin'), { recursive: true });
    writeFileSync(path.join(runtimes, 'codex', '0.1.0', 'bin', 'codex'), '');
    mkdirSync(path.join(home, '.local', 'bin'), { recursive: true });
    writeFileSync(path.join(home, '.local', 'bin', 'agy'), '');
    const env = { PATH: '' };
    assert.equal(agentCommand('claude', { home, env }), path.join(runtimes, 'claude', '2.1.10', 'claude'));
    assert.equal(agentCommand('codex', { home, env }), path.join(runtimes, 'codex', '0.1.0', 'bin', 'codex'));
    assert.equal(agentCommand('agy', { home, env }), path.join(home, '.local', 'bin', 'agy'));
    assert.equal(agentCommand('agy', { home, env: { PATH: '', FLOW_AGY_BIN: '/opt/agy' } }), '/opt/agy');
    assert.equal(agentCommand('gemini', { home, env }), null);
  } finally { rmSync(home, { recursive: true, force: true }); }
});

test('lists only the current project by default; --all and --agent widen or narrow it', () => {
  const root = realpathSync(mkdtempSync(path.join(os.tmpdir(), 'flow-sessions-scope-')));
  try {
    const repo = path.join(root, 'repo'), other = path.join(root, 'other'), codex = path.join(root, 'codex');
    mkdirSync(repo); mkdirSync(other); mkdirSync(path.join(codex, 'sessions'), { recursive: true });
    assert.equal(spawnSync('git', ['init', '-q'], { cwd: repo }).status, 0);
    const ids = { here: 'aaaaaaaa-0a1b-4c2d-8e3f-a1b2c3d4e5f6', there: 'bbbbbbbb-0a1b-4c2d-8e3f-a1b2c3d4e5f6' };
    writeFileSync(path.join(codex, 'sessions', 'here.jsonl'), JSON.stringify({ type: 'session_meta', payload: { id: ids.here, cwd: repo } }) + '\n');
    writeFileSync(path.join(codex, 'sessions', 'there.jsonl'), JSON.stringify({ type: 'session_meta', payload: { id: ids.there, cwd: other } }) + '\n');
    const env = { ...process.env, CODEX_HOME: codex, CLAUDE_CONFIG_DIR: path.join(root, 'none'), GEMINI_CLI_HOME: path.join(root, 'none') };
    const flow = (...args) => spawnSync(process.execPath, [path.resolve('bin/flow.mjs'), 'sessions', ...args], { cwd: repo, env, encoding: 'utf8' });
    const list = (...args) => { const r = flow(...args, '--json'); assert.equal(r.status, 0, r.stderr); return JSON.parse(r.stdout).map(x => x.id).sort(); };
    assert.deepEqual(list(), [ids.here]);
    assert.deepEqual(list('--all'), [ids.here, ids.there]);
    assert.deepEqual(list('--agent', 'claude'), []);
    assert.deepEqual(list('--all', '--agent', 'codex'), [ids.here, ids.there]);
    assert.equal(flow('--agent', 'nobody').status, 2);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('a chosen session runs its agent with full access in the right folder and says so first', async () => {
  const { runChoice } = await import('../lib/sessions.mjs');
  const root = realpathSync(mkdtempSync(path.join(os.tmpdir(), 'flow-run-')));
  const before = process.env.FLOW_CODEX_BIN;
  try {
    process.env.FLOW_CODEX_BIN = '/fake/codex';
    const id = 'aaaaaaaa-0a1b-4c2d-8e3f-a1b2c3d4e5f6';
    const session = { agent: 'codex', id, cwd: 'C:\\old\\repo', mappedFrom: 'C:\\old\\repo', launchCwd: root };
    const calls = [], logs = [];
    const run = (bin, args, options) => { calls.push({ bin, args, cwd: options.cwd, input: options.input }); return { status: 0 }; };
    assert.equal(runChoice({ session, action: 'resume' }, { run, log: line => logs.push(line) }), 0);
    assert.deepEqual(calls[0], { bin: '/fake/codex', args: ['--dangerously-bypass-approvals-and-sandbox', 'resume', id], cwd: root, input: undefined });
    assert.match(logs.join('\n'), /\(full-access\) cd .* && codex --dangerously-bypass-approvals-and-sandbox resume/);
    assert.match(logs.join('\n'), /C:\\old\\repo/);
    calls.length = 0; logs.length = 0;
    assert.equal(runChoice({ session, action: 'copy' }, { run, log: line => logs.push(line), platform: 'darwin' }), 0);
    assert.equal(calls[0].bin, 'pbcopy');
    assert.match(calls[0].input, /codex --dangerously-bypass-approvals-and-sandbox resume/);
    logs.length = 0;
    assert.equal(runChoice({ session, action: 'handoff' }, { run, log: line => logs.push(line) }), 0);
    assert.match(logs.join('\n'), new RegExp(`read_session.*agent "codex".*${id}`));
  } finally {
    if (before === undefined) delete process.env.FLOW_CODEX_BIN; else process.env.FLOW_CODEX_BIN = before;
    rmSync(root, { recursive: true, force: true });
  }
});
