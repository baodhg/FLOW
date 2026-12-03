import { readdirSync, readFileSync, statSync, existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { firstLine, listSessions } from './sessions.mjs';

function textContent(value) {
  if (typeof value === 'string') return value;
  if (Array.isArray(value)) return value.map(textContent).filter(Boolean).join('\n');
  if (value && typeof value === 'object' && (value.type === 'text' || value.text)) return typeof value.text === 'string' ? value.text : '';
  return '';
}

function scan(dir, depth, callback) {
  if (depth < 0 || !existsSync(dir)) return;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const file = path.join(dir, entry.name);
    if (entry.isDirectory()) scan(file, depth - 1, callback);
    else if (entry.isFile() && /\.jsonl?$/.test(entry.name)) callback(file);
  }
}

function readRecords(file, agent) {
  const raw = readFileSync(file, 'utf8');
  if (agent === 'gemini' && file.endsWith('.json')) {
    const doc = JSON.parse(raw); return [doc, ...(doc.messages || [])];
  }
  const records = raw.split('\n').filter(Boolean).map(line => { try { return JSON.parse(line); } catch { return null; } }).filter(Boolean);
  if (agent !== 'gemini') return records;
  let metadata = {};
  let messages = new Map();
  for (const record of records) {
    if (typeof record.$rewindTo === 'string') {
      const ids = [...messages.keys()];
      const index = ids.indexOf(record.$rewindTo);
      for (const id of index < 0 ? ids : ids.slice(index)) messages.delete(id);
    } else if (record.$patch && typeof record.$patch === 'object') {
      const patch = record.$patch;
      for (const update of [patch, ...(Array.isArray(patch.updates) ? patch.updates : [])]) {
        if (typeof update.id === 'string' && messages.has(update.id) && Object.hasOwn(update, 'content')) messages.set(update.id, { ...messages.get(update.id), content: update.content });
      }
      for (const id of Array.isArray(patch.removeIds) ? patch.removeIds : []) messages.delete(id);
      if (Array.isArray(patch.orderIds)) {
        const ordered = patch.orderIds.filter(id => messages.has(id));
        const orderSet = new Set(ordered);
        messages = new Map([...messages].filter(([id]) => !orderSet.has(id)).concat(ordered.map(id => [id, messages.get(id)])));
      }
    } else if (record.$set && typeof record.$set === 'object') {
      metadata = { ...metadata, ...record.$set };
      if (Array.isArray(record.$set.messages)) messages = new Map(record.$set.messages.filter(m => typeof m.id === 'string').map(m => [m.id, m]));
    } else if (typeof record.id === 'string' && record.type) messages.set(record.id, record);
    else {
      metadata = { ...metadata, ...record };
      if (Array.isArray(record.messages)) for (const message of record.messages) if (typeof message.id === 'string') messages.set(message.id, message);
    }
  }
  return [metadata, ...messages.values()];
}

function history(file, agent) {
  const records = readRecords(file, agent);
  const messages = [];
  let cwd = '', title = '', id = '', subagent = false;
  for (const r of records) {
    cwd ||= r.cwd || '';
    id ||= r.sessionId || r.payload?.id || r.payload?.session_id || '';
    if (r.payload?.thread_source === 'subagent' || r.payload?.source?.subagent || r.kind === 'subagent' || r.isSidechain === true) subagent = true;
    if (r.type === 'custom-title') title = r.customTitle || title;
    if (r.summary && typeof r.summary === 'string') title ||= r.summary;
    let role, content;
    if (agent === 'codex' && r.type === 'response_item' && r.payload?.type === 'message') {
      role = r.payload.role; content = textContent(r.payload.content);
    } else if (agent === 'claude' && ['user', 'assistant'].includes(r.type)) {
      role = r.type; content = textContent(r.message?.content);
    } else if (agent === 'gemini' && ['user', 'gemini'].includes(r.type)) {
      role = r.type === 'gemini' ? 'assistant' : 'user'; content = textContent(r.content);
    }
    if (['user', 'assistant'].includes(role) && content && !/^(<environment_context>|# AGENTS\.md instructions|<permissions instructions>)/.test(content.trim())) messages.push({ role, text: content });
  }
  title ||= messages.find(m => m.role === 'user')?.text.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 120) || '(unnamed)';
  return { id, cwd, title, messages, subagent };
}

function geminiRoot(home, file) {
  const projectDir = path.dirname(path.dirname(file));
  const marker = path.join(projectDir, '.project_root');
  try { const root = readFileSync(marker, 'utf8').trim(); if (path.isAbsolute(root)) return root; }
  catch (error) { if (error.code !== 'ENOENT') throw error; }
  try {
    const registry = JSON.parse(readFileSync(path.join(home, '.gemini', 'projects.json'), 'utf8')).projects || {};
    const roots = Object.entries(registry).filter(([root, slug]) => slug === path.basename(projectDir) && path.isAbsolute(root));
    if (roots.length === 1) return roots[0][0];
  } catch (error) { if (error.code !== 'ENOENT') throw error; }
  return '';
}

function uriPath(uri) {
  if (typeof uri !== 'string' || !uri.startsWith('file://')) return '';
  const windows = /^file:\/\/\/([A-Za-z]):(\/.*)?$/.exec(uri);
  try {
    if (windows) return `${windows[1].toUpperCase()}:${decodeURIComponent(windows[2] || '/').replace(/\//g, '\\')}`;
    return fileURLToPath(uri);
  } catch { return ''; }
}

const isoTime = value => { const date = new Date(value); return Number.isNaN(date.getTime()) || date.getUTCFullYear() < 2000 ? '' : date.toISOString(); };

// agy (Antigravity CLI) keeps conversation summaries in two undocumented stores:
// a JSON cache and a SQLite table. Read both read-only and merge by ID.
function agySessions(home) {
  const dir = path.join(home, 'conversations');
  const items = new Map();
  let skipped = 0;
  const merge = (id, data) => { if (typeof id === 'string' && id) items.set(id, { ...items.get(id), ...Object.fromEntries(Object.entries(data).filter(([, v]) => v !== '' && v !== undefined)) }); };
  try {
    const doc = JSON.parse(readFileSync(path.join(home, 'cache', 'conversation_metadata.json'), 'utf8'));
    for (const [id, entry] of Object.entries(doc.conversations || {})) {
      const s = entry?.summary;
      if (entry?.is_internal || s?.Internal) { merge(id, { hidden: true }); continue; }
      if (!s) continue;
      merge(id, { name: s.Title || s.Preview, cwd: uriPath(s.WorkspaceURIs?.[0]), updated: isoTime(s.UpdatedAt || entry.last_modified_time) });
    }
  } catch (error) { if (error.code !== 'ENOENT') skipped++; }
  const db = path.join(home, 'conversation_summaries.db');
  if (existsSync(db)) {
    const result = spawnSync('sqlite3', ['-readonly', '-json', db, 'SELECT conversation_id, title, preview, last_modified_time, workspace_uris, parent_conversation_id FROM conversation_summaries'], { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
    if (!result.error) try {
      if (result.status !== 0) throw new Error('sqlite');
      for (const row of JSON.parse(result.stdout || '[]')) {
        if (row.parent_conversation_id) { merge(row.conversation_id, { hidden: true }); continue; }
        let uris = [];
        try { uris = JSON.parse(row.workspace_uris || '[]'); } catch {}
        const known = items.get(row.conversation_id) || {};
        merge(row.conversation_id, { name: known.name ? '' : row.title || row.preview, cwd: known.cwd ? '' : uriPath(uris[0]), updated: known.updated ? '' : isoTime(row.last_modified_time) });
      }
    } catch { skipped++; }
  }
  let files = [];
  try { files = readdirSync(dir).filter(name => /\.(db|pb)$/.test(name)); } catch (error) { if (error.code !== 'ENOENT') skipped++; }
  const fileOf = new Map(files.map(name => [name.replace(/\.(db|pb)$/, ''), path.join(dir, name)]));
  for (const id of fileOf.keys()) if (!items.has(id)) merge(id, {});
  const sessions = [];
  for (const [id, item] of items) {
    if (item.hidden) continue;
    const file = fileOf.get(id) || '';
    let updated = item.updated;
    if (!updated && file) try { updated = statSync(file).mtime.toISOString(); } catch {}
    sessions.push({ agent: 'agy', id, name: String(item.name || '(untitled)').replace(/\s+/g, ' ').trim().slice(0, 120), cwd: item.cwd || '', updated: updated || new Date(0).toISOString(), archived: false, file });
  }
  return { sessions, skipped };
}

export function discoverHistory(homes = {}) {
  const codexHome = homes.codex || process.env.CODEX_HOME || path.join(os.homedir(), '.codex');
  const claudeHome = homes.claude || process.env.CLAUDE_CONFIG_DIR || path.join(os.homedir(), '.claude');
  const geminiHome = homes.gemini || process.env.GEMINI_CLI_HOME || os.homedir();
  const agyHome = homes.agy || process.env.FLOW_AGY_HOME || path.join(geminiHome, '.gemini', 'antigravity-cli');
  const found = [];
  let skipped = 0;
  const codex = listSessions(codexHome);
  const codexById = new Map(codex.sessions.map(s => [s.id, s]));
  const accept = (agent, file) => {
    try {
      if (statSync(file).size > 100 * 1024 * 1024) { skipped++; return; }
      let h, id, extra;
      if (agent === 'codex') {
        const meta = JSON.parse(firstLine(file)).payload || {};
        if (meta.thread_source === 'subagent' || meta.source?.subagent) return;
        id = meta.id || meta.session_id;
        extra = codexById.get(id);
        if (!extra) return;
        h = extra.name && extra.name !== '(unnamed)' ? { id, cwd: meta.cwd || '', title: extra.name, subagent: false } : history(file, agent);
      } else {
        h = history(file, agent);
        id = h.id || (agent === 'claude' ? path.basename(file, '.jsonl') : '');
      }
      if (h.subagent) return;
      if (!id) { skipped++; return; }
      found.push({ agent, id, name: extra?.name !== '(unnamed)' ? extra?.name || h.title : h.title, cwd: agent === 'gemini' ? geminiRoot(geminiHome, file) : extra?.cwd || h.cwd, updated: extra?.updated || statSync(file).mtime.toISOString(), archived: extra?.archived || false, file });
    } catch { skipped++; }
  };
  scan(path.join(codexHome, 'sessions'), 6, file => { if (file.endsWith('.jsonl')) accept('codex', file); });
  scan(path.join(codexHome, 'archived_sessions'), 6, file => { if (file.endsWith('.jsonl')) accept('codex', file); });
  scan(path.join(claudeHome, 'projects'), 1, file => { if (file.endsWith('.jsonl')) accept('claude', file); });
  scan(path.join(geminiHome, '.gemini', 'tmp'), 2, file => { if (path.basename(path.dirname(file)) === 'chats' && path.basename(file).startsWith('session-')) accept('gemini', file); });
  const agy = agySessions(agyHome);
  found.push(...agy.sessions);
  return { sessions: found.sort((a, b) => b.updated.localeCompare(a.updated)), skipped: skipped + codex.skipped + agy.skipped };
}

export function readHistory(session, { query = '', limit = 12, maxChars = 16000 } = {}) {
  if (session.agent === 'agy') return { messages: [], totalMessages: 0, matchedMessages: 0, truncated: false, unsupported: true, note: 'agy stores conversations in an undocumented binary format; open the session with agy to read it.' };
  const all = history(session.file, session.agent).messages;
  const selected = query ? all.filter(m => m.text.toLocaleLowerCase().includes(query.toLocaleLowerCase())) : all;
  let remaining = Math.max(1, Math.min(maxChars, 40000));
  const result = [];
  for (const item of selected.slice(-Math.max(1, Math.min(limit, 40))).reverse()) {
    if (!remaining) break;
    const matchAt = query ? item.text.toLocaleLowerCase().indexOf(query.toLocaleLowerCase()) : -1;
    const start = matchAt >= 0 ? Math.max(0, matchAt + Math.min(query.length, remaining) - remaining, Math.min(matchAt - Math.floor(remaining / 3), item.text.length - remaining)) : Math.max(0, item.text.length - remaining);
    const text = item.text.slice(start, start + remaining);
    remaining -= text.length;
    result.unshift({ role: item.role, text, truncated: text.length < item.text.length });
  }
  return { messages: result, totalMessages: all.length, matchedMessages: selected.length, truncated: selected.length > result.length || result.some(x => x.truncated) };
}
