import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, readFileSync } from 'node:fs';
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
    const cli = spawnSync(process.execPath, ['bin/flow.mjs', 'sessions', 'Named session', '--json'], { cwd: process.cwd(), env: { ...process.env, CODEX_HOME: home }, encoding: 'utf8' });
    assert.equal(cli.status, 0, cli.stderr);
    assert.deepEqual(JSON.parse(cli.stdout).map(x => x.id), ['one']);
    assert.equal(readFileSync(file, 'utf8'), original);
  } finally { rmSync(home, { recursive: true, force: true }); }
});
