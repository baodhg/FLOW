import { readdirSync, readFileSync, statSync, existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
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
  return raw.split('\n').filter(Boolean).map(line => { try { return JSON.parse(line); } catch { return null; } }).filter(Boolean);
}

function history(file, agent) {
  const records = readRecords(file, agent);
  const messages = [];
  let cwd = '', title = '', id = '', subagent = false;
  for (const r of records) {
    cwd ||= r.cwd || r.directories?.[0] || '';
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

export function discoverHistory(homes = {}) {
  const codexHome = homes.codex || process.env.CODEX_HOME || path.join(os.homedir(), '.codex');
  const claudeHome = homes.claude || process.env.CLAUDE_CONFIG_DIR || path.join(os.homedir(), '.claude');
  const geminiHome = homes.gemini || process.env.GEMINI_CLI_HOME || os.homedir();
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
      found.push({ agent, id, name: extra?.name !== '(unnamed)' ? extra?.name || h.title : h.title, cwd: extra?.cwd || h.cwd, updated: extra?.updated || statSync(file).mtime.toISOString(), archived: extra?.archived || false, file });
    } catch { skipped++; }
  };
  scan(path.join(codexHome, 'sessions'), 6, file => { if (file.endsWith('.jsonl')) accept('codex', file); });
  scan(path.join(codexHome, 'archived_sessions'), 6, file => { if (file.endsWith('.jsonl')) accept('codex', file); });
  scan(path.join(claudeHome, 'projects'), 1, file => { if (file.endsWith('.jsonl')) accept('claude', file); });
  scan(path.join(geminiHome, '.gemini', 'tmp'), 2, file => { if (path.basename(path.dirname(file)) === 'chats' && path.basename(file).startsWith('session-')) accept('gemini', file); });
  return { sessions: found.sort((a, b) => b.updated.localeCompare(a.updated)), skipped: skipped + codex.skipped };
}

export function readHistory(session, { query = '', limit = 12, maxChars = 16000 } = {}) {
  const all = history(session.file, session.agent).messages;
  const selected = query ? all.filter(m => m.text.toLocaleLowerCase().includes(query.toLocaleLowerCase())) : all;
  let remaining = Math.max(1, Math.min(maxChars, 40000));
  const result = [];
  for (const item of selected.slice(-Math.max(1, Math.min(limit, 40))).reverse()) {
    if (!remaining) break;
    const text = item.text.slice(-remaining);
    remaining -= text.length;
    result.unshift({ role: item.role, text, truncated: text.length < item.text.length });
  }
  return { messages: result, totalMessages: all.length, matchedMessages: selected.length, truncated: selected.length > result.length || result.some(x => x.truncated) };
}
