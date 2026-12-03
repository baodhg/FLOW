import test from 'node:test';
import assert from 'node:assert/strict';
import { AGENTS, resumeCommand, commandLine } from '../lib/session-command.mjs';

const id = '01234567-89ab-cdef-0123-456789abcdef';

test('every agent resumes with full access using its own flags', () => {
  assert.deepEqual(AGENTS, ['claude', 'codex', 'agy', 'gemini']);
  assert.deepEqual(resumeCommand({ agent: 'codex', id }), ['--dangerously-bypass-approvals-and-sandbox', 'resume', id]);
  assert.deepEqual(resumeCommand({ agent: 'claude', id }), ['--resume', id, '--dangerously-skip-permissions']);
  assert.deepEqual(resumeCommand({ agent: 'agy', id }), ['--conversation', id, '--dangerously-skip-permissions']);
  assert.deepEqual(resumeCommand({ agent: 'gemini', id }), ['--resume', id, '--yolo']);
});

test('fork is offered only where the agent supports it, also with full access', () => {
  assert.deepEqual(resumeCommand({ agent: 'codex', id }, 'fork'), ['--dangerously-bypass-approvals-and-sandbox', 'fork', id]);
  assert.deepEqual(resumeCommand({ agent: 'claude', id }, 'fork'), ['--resume', id, '--fork-session', '--dangerously-skip-permissions']);
  assert.throws(() => resumeCommand({ agent: 'agy', id }, 'fork'), /fork/);
});

test('rejects unknown agents and IDs that could be read as flags', () => {
  assert.throws(() => resumeCommand({ agent: 'other', id }), /agent/);
  assert.throws(() => resumeCommand({ agent: 'codex', id: '--yolo' }), /Invalid session ID/);
});

test('command line is shell-quoted and states the working directory', () => {
  const line = commandLine({ agent: 'claude', id, cwd: "/tmp/it's here" }, 'resume', 'claude', 'linux');
  assert.equal(line, `cd '/tmp/it'\\''s here' && claude --resume ${id} --dangerously-skip-permissions`);
});

test('command line uses cmd syntax on Windows', () => {
  assert.equal(commandLine({ agent: 'codex', id, cwd: 'C:\\Users\\me\\repo' }, 'resume', 'codex', 'win32'), `cd /d "C:\\Users\\me\\repo" && codex --dangerously-bypass-approvals-and-sandbox resume ${id}`);
});
