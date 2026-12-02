import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { spawn } from 'node:child_process';
import path from 'node:path';
import os from 'node:os';
import { discoverHistory, readHistory } from '../lib/session-history.mjs';
import { openSession } from '../lib/session-launch.mjs';
import { sessionActions } from '../lib/session-actions.mjs';

test('discovers different agents and reads bounded, selected conversation text', () => {
  const root = mkdtempSync(path.join(os.tmpdir(), 'flow-history-'));
  try {
    const codex = path.join(root, 'codex'), claude = path.join(root, 'claude'), gemini = path.join(root, 'gemini');
    for (const dir of [path.join(codex, 'sessions'), path.join(claude, 'projects', 'project'), path.join(gemini, '.gemini', 'tmp', 'hash', 'chats')]) mkdirSync(dir, { recursive: true });
    const lines = records => records.map(JSON.stringify).join('\n') + '\n';
    writeFileSync(path.join(codex, 'sessions', 'a.jsonl'), lines([{ type: 'session_meta', payload: { id: 'codex-id', cwd: '/repo' } }, { type: 'response_item', payload: { type: 'message', role: 'user', content: [{ type: 'input_text', text: 'Find the defect' }] } }]));
    writeFileSync(path.join(codex, 'sessions', 'sub.jsonl'), lines([{ type: 'session_meta', payload: { id: 'sub-id', thread_source: 'subagent' } }]));
    writeFileSync(path.join(claude, 'projects', 'project', 'c.jsonl'), lines([{ type: 'user', sessionId: 'claude-id', cwd: '/repo', message: { content: 'Please fix this' } }, { type: 'assistant', sessionId: 'claude-id', message: { content: [{ type: 'text', text: 'Found the defect' }, { type: 'tool_use', name: 'tool', input: { secret: 'not included' } }] } }]));
    writeFileSync(path.join(gemini, '.gemini', 'tmp', 'hash', 'chats', 'session-g.json'), JSON.stringify({ sessionId: 'gemini-id', directories: ['/repo'], messages: [{ type: 'user', content: [{ text: 'Inspect the defect' }] }] }));
    const out = discoverHistory({ codex, claude, gemini });
    assert.deepEqual(out.sessions.map(x => x.agent).sort(), ['claude', 'codex', 'gemini']);
    const claudeSession = out.sessions.find(x => x.agent === 'claude');
    const result = readHistory(claudeSession, { query: 'defect', maxChars: 6 });
    assert.equal(result.matchedMessages, 1);
    assert.equal(result.messages[0].text, 'defect');
    assert.equal(result.truncated, true);
    assert.equal(JSON.stringify(result).includes('not included'), false);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

test('MCP server negotiates stdio and advertises bounded history tools', async () => {
  const root = mkdtempSync(path.join(os.tmpdir(), 'flow-mcp-'));
  const codex = path.join(root, 'codex');
  mkdirSync(path.join(codex, 'sessions'), { recursive: true });
  writeFileSync(path.join(codex, 'sessions', 'one.jsonl'), [JSON.stringify({ type: 'session_meta', payload: { id: 'example', cwd: '/repo' } }), JSON.stringify({ type: 'response_item', payload: { type: 'message', role: 'user', content: [{ type: 'input_text', text: 'handoff evidence' }] } })].join('\n') + '\n');
  writeFileSync(path.join(codex, 'sessions', 'two.jsonl'), JSON.stringify({ type: 'session_meta', payload: { id: 'second', cwd: '/repo' } }) + '\n');
  const child = spawn(process.execPath, ['bin/flow.mjs', 'sessions', 'mcp'], { cwd: process.cwd(), env: { ...process.env, CODEX_HOME: codex, CLAUDE_CONFIG_DIR: path.join(root, 'claude'), GEMINI_CLI_HOME: root }, stdio: ['pipe', 'pipe', 'pipe'] });
  let text = '';
  child.stdout.setEncoding('utf8');
  child.stdout.on('data', chunk => { text += chunk; });
  try {
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-03-26', capabilities: {}, clientInfo: { name: 'test', version: '1' } } }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'tools/list', params: {} }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 3, method: 'tools/call', params: { name: 'read_session', arguments: { agent: 'codex', id: 'example', maxChars: 100 } } }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'search_sessions', arguments: { limit: 1 } } }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 5, method: 'tools/call', params: { name: 'search_sessions', arguments: { limit: 1, offset: 1 } } }) + '\n');
    for (let i = 0; i < 50 && text.split('\n').filter(Boolean).length < 5; i++) await new Promise(resolve => setTimeout(resolve, 50));
    const responses = text.split('\n').filter(Boolean).map(JSON.parse);
    assert.equal(responses.find(x => x.id === 1)?.result?.serverInfo?.name, 'flow-sessions');
    assert.deepEqual(responses.find(x => x.id === 2)?.result?.tools.map(t => t.name).sort(), ['read_session', 'resume_session', 'search_sessions', 'session_actions']);
    const payload = JSON.parse(responses.find(x => x.id === 3).result.content[0].text);
    assert.equal(payload.messages[0].text, 'handoff evidence');
    const page1 = JSON.parse(responses.find(x => x.id === 4).result.content[0].text);
    const page2 = JSON.parse(responses.find(x => x.id === 5).result.content[0].text);
    assert.equal(page1.nextOffset, 1);
    assert.equal(page2.nextOffset, null);
    assert.notEqual(page1.sessions[0].id, page2.sessions[0].id);
    writeFileSync(path.join(codex, 'sessions', 'new.jsonl'), JSON.stringify({ type: 'session_meta', payload: { id: 'newer', cwd: '/repo' } }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 6, method: 'tools/call', params: { name: 'search_sessions', arguments: { limit: 1, offset: 1, snapshotId: page1.snapshotId } } }) + '\n');
    for (let i = 0; i < 50 && text.split('\n').filter(Boolean).length < 6; i++) await new Promise(resolve => setTimeout(resolve, 50));
    const stable = text.split('\n').filter(Boolean).map(JSON.parse).find(x => x.id === 6);
    assert.equal(JSON.parse(stable.result.content[0].text).sessions[0].id, page2.sessions[0].id);
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 7, method: 'tools/call', params: { name: 'session_actions', arguments: { agent: 'codex', id: 'example', currentAgent: 'claude' } } }) + '\n');
    for (let i = 0; i < 50 && text.split('\n').filter(Boolean).length < 7; i++) await new Promise(resolve => setTimeout(resolve, 50));
    const action = text.split('\n').filter(Boolean).map(JSON.parse).find(x => x.id === 7);
    assert.equal(JSON.parse(action.result.content[0].text).recommended, 'analyze_in_current_agent');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 8, method: 'tools/call', params: { name: 'resume_session', arguments: { agent: 'codex', id: 'example' } } }) + '\n');
    for (let i = 0; i < 50 && text.split('\n').filter(Boolean).length < 8; i++) await new Promise(resolve => setTimeout(resolve, 50));
    const missingIntent = text.split('\n').filter(Boolean).map(JSON.parse).find(x => x.id === 8);
    assert.ok(missingIntent.result?.isError || missingIntent.error);
  } finally { child.kill(); rmSync(root, { recursive: true, force: true }); }
});


test('opens only the selected session with the proper agent in its own terminal', () => {
  const before = process.env.FLOW_CODEX_BIN;
  process.env.FLOW_CODEX_BIN = '/bin/echo';
  try {
    let launch;
    openSession({ agent: 'codex', id: 'abc-123', cwd: process.cwd() }, { platform: 'darwin', run: (bin, args) => { launch = { bin, args }; return { status: 0 }; } });
    assert.equal(launch.bin, 'osascript');
    assert.match(launch.args[1], /resume/);
    assert.match(launch.args[1], /abc-123/);
    assert.throws(() => openSession({ agent: 'codex', id: 'bad;command', cwd: process.cwd() }, { platform: 'darwin' }), /Invalid/);
    assert.throws(() => openSession({ agent: 'codex', id: 'abc-123', cwd: process.cwd() }, { platform: 'win32' }), /not supported/);
  } finally { if (before === undefined) delete process.env.FLOW_CODEX_BIN; else process.env.FLOW_CODEX_BIN = before; }
});


test('a session from another agent is analyzed instead of resumed in the current chat', () => {
  const cross = sessionActions('codex', 'claude');
  assert.equal(cross.recommended, 'analyze_in_current_agent');
  assert.equal(cross.resumeInCurrentChat, false);
  assert.equal(cross.sameAgent, false);
  const same = sessionActions('codex', 'codex');
  assert.equal(same.recommended, 'open_original_agent');
  assert.equal(same.resumeInCurrentChat, false);
});
