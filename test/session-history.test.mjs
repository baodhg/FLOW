import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { spawn } from 'node:child_process';
import path from 'node:path';
import os from 'node:os';
import { pathToFileURL } from 'node:url';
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
    const verifiedProject = path.join(root, 'verified-project');
    const mappedProject = path.join(root, 'mapped-project');
    writeFileSync(path.join(gemini, '.gemini', 'tmp', 'hash', '.project_root'), verifiedProject);
    writeFileSync(path.join(gemini, '.gemini', 'tmp', 'hash', 'chats', 'session-g.json'), JSON.stringify({ sessionId: 'gemini-id', directories: ['/repo'], messages: [{ type: 'user', content: [{ text: 'Inspect the defect' }] }] }));
    const out = discoverHistory({ codex, claude, gemini });
    assert.deepEqual(out.sessions.map(x => x.agent).sort(), ['claude', 'codex', 'gemini']);
    assert.equal(out.sessions.find(x => x.agent === 'gemini').cwd, verifiedProject);
    rmSync(path.join(gemini, '.gemini', 'tmp', 'hash', '.project_root'));
    writeFileSync(path.join(gemini, '.gemini', 'projects.json'), JSON.stringify({ projects: { [mappedProject]: 'hash' } }));
    assert.equal(discoverHistory({ codex, claude, gemini }).sessions.find(x => x.agent === 'gemini').cwd, mappedProject);
    rmSync(path.join(gemini, '.gemini', 'projects.json'));
    assert.equal(discoverHistory({ codex, claude, gemini }).sessions.find(x => x.agent === 'gemini').cwd, '');
    const claudeSession = out.sessions.find(x => x.agent === 'claude');
    const result = readHistory(claudeSession, { query: 'defect', maxChars: 6 });
    assert.equal(result.matchedMessages, 1);
    assert.equal(result.messages[0].text, 'defect');
    assert.equal(result.truncated, true);
    assert.equal(JSON.stringify(result).includes('not included'), false);
    writeFileSync(path.join(gemini, '.gemini', 'tmp', 'hash', 'chats', 'session-patch.jsonl'), lines([{ sessionId: 'patch-id', projectHash: 'hash' }, { id: 'm1', type: 'user', content: 'obsolete' }, { $patch: { id: 'm1', content: 'corrected FINDME ' + 'x'.repeat(300) } }, { id: 'm2', type: 'gemini', content: 'rewound' }, { $rewindTo: 'm2' }]));
    const patched = discoverHistory({ codex, claude, gemini }).sessions.find(x => x.id === 'patch-id');
    const excerpt = readHistory(patched, { query: 'FINDME', maxChars: 100 });
    assert.match(excerpt.messages[0].text, /FINDME/);
    assert.doesNotMatch(JSON.stringify(excerpt), /obsolete|rewound/);
    assert.equal(readHistory(patched).totalMessages, 1);
    writeFileSync(path.join(gemini, '.gemini', 'tmp', 'hash', 'chats', 'session-partial.jsonl'), lines([{ sessionId: 'partial-id', messages: [{ id: 'a', type: 'user', content: 'first' }] }, { sessionId: 'partial-id', messages: [{ id: 'b', type: 'user', content: 'second' }] }]));
    const partial = discoverHistory({ codex, claude, gemini }).sessions.find(x => x.id === 'partial-id');
    assert.deepEqual(readHistory(partial).messages.map(x => x.text), ['first', 'second']);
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
    assert.equal(responses.find(x => x.id === 1)?.result?.capabilities?.tools?.listChanged, false);
    assert.deepEqual(responses.find(x => x.id === 2)?.result?.tools.map(t => t.name).sort(), ['read_session', 'resume_session', 'search_sessions', 'session_actions']);
    assert.equal(responses.find(x => x.id === 2)?.result?.tools[0]?.inputSchema?.type, 'object');
    const resumeTool = responses.find(x => x.id === 2).result.tools.find(t => t.name === 'resume_session');
    assert.match(resumeTool.description, /\(full-access\)/);
    assert.ok(resumeTool.inputSchema.properties.agent.enum.includes('agy'));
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
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 9, method: 'initialize', params: { protocolVersion: '2026-07-28', capabilities: {}, clientInfo: { name: 'test', version: '1' } } }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 10, method: 'tools/call', params: { name: 'search_sessions', arguments: { limit: 0 } } }) + '\n');
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 11, method: 'not-a-method' }) + '\n');
    for (let i = 0; i < 50 && text.split('\n').filter(Boolean).length < 11; i++) await new Promise(resolve => setTimeout(resolve, 50));
    const finalResponses = text.split('\n').filter(Boolean).map(JSON.parse);
    assert.equal(finalResponses.find(x => x.id === 9)?.result?.protocolVersion, '2025-11-25');
    assert.equal(finalResponses.find(x => x.id === 10)?.error?.code, -32602);
    assert.equal(finalResponses.find(x => x.id === 11)?.error?.code, -32601);
  } finally { child.kill(); rmSync(root, { recursive: true, force: true }); }
});


test('opens only the selected session with the proper agent in its own terminal', () => {
  const before = process.env.FLOW_CODEX_BIN;
  process.env.FLOW_CODEX_BIN = '/bin/echo';
  try {
    let launch;
    openSession({ agent: 'codex', id: '01234567-89ab-cdef-0123-456789abcdef', cwd: process.cwd() }, { platform: 'darwin', run: (bin, args) => { launch = { bin, args }; return { status: 0 }; } });
    assert.equal(launch.bin, 'osascript');
    assert.match(launch.args[1], /'--dangerously-bypass-approvals-and-sandbox' 'resume'/);
    assert.match(launch.args[1], /01234567-89ab-cdef-0123-456789abcdef/);
    assert.throws(() => openSession({ agent: 'codex', id: '--dangerously-bypass-approvals-and-sandbox', cwd: process.cwd() }, { platform: 'darwin' }), /Invalid/);
    assert.throws(() => openSession({ agent: 'codex', id: '01234567-89ab-cdef-0123-456789abcdef', cwd: process.cwd() }, { platform: 'win32' }), /not supported/);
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

test('discovers agy conversations with their workspace and skips internal or child ones', async () => {
  const { spawnSync } = await import('node:child_process');
  const root = mkdtempSync(path.join(os.tmpdir(), 'flow-agy-'));
  try {
    const agy = path.join(root, 'agy');
    mkdirSync(path.join(agy, 'cache'), { recursive: true });
    mkdirSync(path.join(agy, 'conversations'));
    const a = 'aaaaaaaa-0a1b-4c2d-8e3f-a1b2c3d4e5f6', b = 'bbbbbbbb-0a1b-4c2d-8e3f-a1b2c3d4e5f6';
    const internal = 'cccccccc-0a1b-4c2d-8e3f-a1b2c3d4e5f6', child = 'dddddddd-0a1b-4c2d-8e3f-a1b2c3d4e5f6', bare = 'eeeeeeee-0a1b-4c2d-8e3f-a1b2c3d4e5f6';
    const summary = (ID, extra) => ({ summary: { ID, Title: '', Preview: '', UpdatedAt: '2026-11-01T10:00:00Z', WorkspaceURIs: [], Internal: false, ...extra }, is_internal: false });
    writeFileSync(path.join(agy, 'cache', 'conversation_metadata.json'), JSON.stringify({ conversations: {
      [a]: summary(a, { Title: 'Fix login', WorkspaceURIs: [pathToFileURL(path.join(root, 'my repo')).href] }),
      [b]: summary(b, { Preview: 'migrated chat', WorkspaceURIs: ['file:///C:/Users/Admin/Desktop/repo'] }),
      [bare]: summary(bare, { Preview: 'bad uri', WorkspaceURIs: ['file:///C:/a%ZZ'] }),
      [internal]: { is_internal: true, last_modified_time: '2026-11-01T10:00:00Z' },
    } }));
    for (const id of [a, b, internal, child]) writeFileSync(path.join(agy, 'conversations', `${id}.db`), '');
    writeFileSync(path.join(agy, 'conversations', `${bare}.pb`), '');
    const sqlite = spawnSync('sqlite3', [path.join(agy, 'conversation_summaries.db'), `CREATE TABLE conversation_summaries (conversation_id text, title text, preview text, last_modified_time datetime, workspace_uris text, parent_conversation_id text); INSERT INTO conversation_summaries VALUES ('${child}', 'Child', '', '2026-11-02 10:00:00+00:00', '["file:///Users/me/repo"]', '${a}');`]);
    const out = discoverHistory({ codex: path.join(root, 'none'), claude: path.join(root, 'none'), gemini: path.join(root, 'none'), agy });
    const found = Object.fromEntries(out.sessions.filter(s => s.agent === 'agy').map(s => [s.id, s]));
    assert.equal(found[a].name, 'Fix login');
    assert.equal(found[a].cwd, path.join(root, 'my repo'));
    assert.equal(found[b].name, 'migrated chat');
    assert.equal(found[b].cwd, 'C:\\Users\\Admin\\Desktop\\repo');
    assert.equal(found[internal], undefined);
    if (sqlite.status === 0) assert.equal(found[child], undefined);
    assert.equal(found[bare].cwd, '');
    assert.equal(found[bare].name, 'bad uri');
    assert.equal(out.skipped, 0);
    assert.equal(readHistory(found[a]).unsupported, true);
    writeFileSync(path.join(agy, 'cache', 'conversation_metadata.json'), '{broken');
    assert.doesNotThrow(() => discoverHistory({ codex: path.join(root, 'none'), claude: path.join(root, 'none'), gemini: path.join(root, 'none'), agy }));
  } finally { rmSync(root, { recursive: true, force: true }); }
});
