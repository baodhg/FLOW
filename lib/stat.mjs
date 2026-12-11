import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { detectAgent, processChain } from './agent.mjs';
import { loadUserPrefs, userPrefsPath } from './conventions.mjs';
import { palette } from './prompts.mjs';

export const STAT_ENDPOINT = 'https://flow-stat.dhgb2k5.workers.dev';
const SCHEMA = 1;
const DAY_MS = 86400000;
const RARE_BELOW = 5;
const MAX_BACKLOG_DAYS = 30;
const SKILL_PATH = /skills[\\/]+([a-z0-9][a-z0-9-]*)[\\/]+SKILL\.md/g;
const WRITES = /apply_patch|Set-Content|Out-File|Add-Content|>\s*\S*SKILL\.md|\bsed\s+-i|\btee\b/;
// Agents whose own history files are read. Their marks are skipped so a session is never counted twice;
// every other agent is counted from the marks that each skill writes when it loads.
export const TRANSCRIPT_AGENTS = new Set(['claude', 'codex']);
const MAX_AGENT_COLUMNS = 4;
const SLASH = /<command-name>\/?(?:[\w-]+:)?([a-z0-9][a-z0-9-]*)<\/command-name>/g;

export function endpoint(env = process.env) {
  return (env.FLOW_STAT_URL ?? STAT_ENDPOINT).replace(/\/+$/, '');
}

export function packSkills(home) {
  try {
    return new Set(fs.readdirSync(path.join(home, 'skills')).filter((n) => fs.existsSync(path.join(home, 'skills', n, 'SKILL.md'))));
  } catch {
    return new Set();
  }
}

export function localDay(value) {
  const d = new Date(value);
  if (Number.isNaN(d.getTime())) return '';
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

export function shiftDay(day, n) {
  const [y, m, d] = day.split('-').map(Number);
  return localDay(new Date(y, m - 1, d + n));
}

export function parseSince(value, today) {
  const m = /^(\d+)d$/.exec(String(value || '30d'));
  return m ? shiftDay(today, -(Number(m[1]) - 1)) : /^\d{4}-\d{2}-\d{2}$/.test(value) ? value : shiftDay(today, -29);
}

function isPackCheckout(dir) {
  try {
    return JSON.parse(fs.readFileSync(path.join(dir, 'package.json'), 'utf8')).name === 'flow-harness';
  } catch {
    return false;
  }
}

function toolText(value) {
  if (typeof value === 'string') return value;
  try {
    return JSON.stringify(value ?? '');
  } catch {
    return '';
  }
}

function readsOf(text, skills) {
  if (WRITES.test(text)) return [];
  return [...new Set([...text.matchAll(SKILL_PATH)].map((m) => m[1]).filter((s) => skills.has(s)))];
}

export function claudeEvents(raw, skills, { file = '' } = {}) {
  const events = [];
  let devCwd = null;
  for (const line of raw.split('\n')) {
    if (!line.includes('"Skill"') && !line.includes('SKILL.md') && !line.includes('<command-name>')) continue;
    let e;
    try {
      e = JSON.parse(line);
    } catch {
      continue;
    }
    const d = localDay(e.timestamp);
    if (!d) continue;
    const session = e.sessionId || file;
    if (devCwd === null) devCwd = isPackCheckout(e.cwd || '');
    const content = e.message?.content;
    if (e.type === 'assistant' && Array.isArray(content)) {
      for (const b of content) {
        if (b?.type !== 'tool_use') continue;
        if (b.name === 'Skill') {
          const s = String(b.input?.skill || '').split(':').pop();
          if (skills.has(s)) events.push({ d, s, session });
        } else if (b.name === 'Read' && !devCwd) {
          for (const s of readsOf(String(b.input?.file_path || ''), skills)) events.push({ d, s, session });
        }
      }
    }
    if (e.type === 'user') {
      const text = typeof content === 'string' ? content : Array.isArray(content) ? content.map((b) => b?.text || '').join('\n') : '';
      for (const m of text.matchAll(SLASH)) if (skills.has(m[1])) events.push({ d, s: m[1], session });
    }
  }
  return events;
}

export function codexEvents(raw, skills, { file = '' } = {}) {
  const events = [];
  let session = file;
  let dev = false;
  for (const line of raw.split('\n')) {
    const meta = line.includes('"session_meta"');
    if (!meta && !line.includes('SKILL.md')) continue;
    let e;
    try {
      e = JSON.parse(line);
    } catch {
      continue;
    }
    const p = e.payload || {};
    if (e.type === 'session_meta') {
      session = p.id || p.session_id || session;
      dev = isPackCheckout(p.cwd || '');
      continue;
    }
    if (dev || !['function_call', 'custom_tool_call', 'local_shell_call'].includes(p.type)) continue;
    const d = localDay(e.timestamp);
    if (!d) continue;
    for (const s of readsOf(toolText(p.arguments ?? p.input ?? p.action), skills)) events.push({ d, s, session });
  }
  return events;
}

function walk(dir, depth, out, minMtime) {
  if (depth < 0) return;
  let entries;
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of entries) {
    const file = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(file, depth - 1, out, minMtime);
    else if (entry.isFile() && entry.name.endsWith('.jsonl')) {
      try {
        const st = fs.statSync(file);
        if (st.mtimeMs >= minMtime) out.push({ file, mtime: st.mtimeMs, size: st.size });
      } catch {}
    }
  }
}

export function historyRoots(env = process.env, home = os.homedir()) {
  const claude = [...new Set([env.CLAUDE_CONFIG_DIR, path.join(home, '.claude')].filter(Boolean))].map((h) => path.join(h, 'projects'));
  const codex = [path.join(env.CODEX_HOME || path.join(home, '.codex'), 'sessions')];
  return { claude, codex };
}

export function marksDir(env = process.env) {
  return env.FLOW_MARKS_DIR || path.join(os.homedir(), '.agent-flow', 'marks');
}

export function recordMark(skill, { home, env = process.env, now = Date.now(), chain, dir = marksDir(env) } = {}) {
  if (!packSkills(home).has(skill)) return false;
  const { agent, session } = detectAgent(env, chain ?? processChain());
  const d = localDay(now);
  try {
    fs.mkdirSync(dir, { recursive: true });
    fs.appendFileSync(path.join(dir, `${d.slice(0, 7)}.jsonl`), `${JSON.stringify({ d, s: skill, agent, session })}\n`);
    return true;
  } catch {
    return false;
  }
}

export function readMarks(dir, since, skills) {
  const events = [];
  let files = [];
  try {
    files = fs.readdirSync(dir).filter((f) => /^\d{4}-\d{2}\.jsonl$/.test(f) && f.slice(0, 7) >= since.slice(0, 7));
  } catch {
    return events;
  }
  for (const f of files) {
    let raw = '';
    try {
      raw = fs.readFileSync(path.join(dir, f), 'utf8');
    } catch {
      continue;
    }
    for (const line of raw.split('\n')) {
      if (!line) continue;
      let e;
      try {
        e = JSON.parse(line);
      } catch {
        continue;
      }
      if (typeof e.d !== 'string' || e.d < since || !skills.has(e.s) || typeof e.agent !== 'string' || TRANSCRIPT_AGENTS.has(e.agent)) continue;
      events.push({ d: e.d, s: e.s, session: String(e.session || `${e.d}-unknown`), agent: e.agent });
    }
  }
  return events;
}

function cachePath(env = process.env) {
  return env.FLOW_STAT_CACHE || path.join(os.homedir(), '.agent-flow', 'stat-cache.json');
}

export function collectUsage({ home, since, roots = historyRoots(), cacheFile = cachePath(), marks = marksDir() }) {
  const skills = packSkills(home);
  const [y, m, d] = since.split('-').map(Number);
  const minMtime = new Date(y, m - 1, d).getTime();
  let cache = {};
  try {
    cache = JSON.parse(fs.readFileSync(cacheFile, 'utf8'));
    if (cache.schema !== SCHEMA || cache.skills !== [...skills].sort().join(',')) cache = {};
  } catch {}
  const files = cache.files || {};
  const next = {};
  const events = [];
  for (const agent of TRANSCRIPT_AGENTS) {
    const found = [];
    for (const root of roots[agent]) walk(root, 4, found, minMtime);
    for (const f of found) {
      const hit = files[f.file];
      let list;
      if (hit && hit.mtime === f.mtime && hit.size === f.size) list = hit.events;
      else {
        try {
          const raw = fs.readFileSync(f.file, 'utf8');
          list = (agent === 'claude' ? claudeEvents : codexEvents)(raw, skills, { file: f.file });
        } catch {
          list = [];
        }
      }
      next[f.file] = { mtime: f.mtime, size: f.size, events: list };
      for (const e of list) events.push({ ...e, agent });
    }
  }
  try {
    fs.mkdirSync(path.dirname(cacheFile), { recursive: true });
    fs.writeFileSync(cacheFile, JSON.stringify({ schema: SCHEMA, skills: [...skills].sort().join(','), files: { ...files, ...next } }));
  } catch {}
  events.push(...readMarks(marks, since, skills));
  return { skills, events: events.filter((e) => e.d >= since) };
}

export function summarize(events, skills, { since, until }) {
  const rows = new Map([...skills].map((s) => [s, { skill: s, sessions: new Set(), agents: new Map(), last: '' }]));
  for (const e of events) {
    if (e.d < since || e.d > until) continue;
    const r = rows.get(e.s);
    if (!r) continue;
    const key = `${e.agent}:${e.session}`;
    r.sessions.add(key);
    if (!r.agents.has(e.agent)) r.agents.set(e.agent, new Set());
    r.agents.get(e.agent).add(key);
    if (e.d > r.last) r.last = e.d;
  }
  return [...rows.values()]
    .map((r) => ({ skill: r.skill, sessions: r.sessions.size, agents: Object.fromEntries([...r.agents.entries()].map(([a, set]) => [a, set.size]).sort(([a, x], [b, y]) => y - x || a.localeCompare(b))), last: r.last }))
    .sort((a, b) => b.sessions - a.sessions || a.skill.localeCompare(b.skill));
}

export function bar(value, max, width = 12) {
  if (!value) return '';
  const eighths = Math.max(1, Math.round((value / Math.max(1, max)) * width * 8));
  const full = Math.floor(eighths / 8);
  const part = ' ▏▎▍▌▋▊▉'[eighths % 8].trim();
  return '█'.repeat(full) + part;
}

function ago(day, today) {
  if (!day) return 'chưa dùng';
  const [a, b] = [day, today].map((x) => new Date(`${x}T00:00:00`).getTime());
  const n = Math.round((b - a) / DAY_MS);
  return n <= 0 ? 'hôm nay' : n === 1 ? 'hôm qua' : `${n} ngày`;
}

const shortDay = (day) => `${Number(day.slice(8, 10))}/${Number(day.slice(5, 7))}`;

const AGENT_LABELS = { claude: 'Claude', codex: 'Codex', gemini: 'Gemini', agy: 'Antigravity', cursor: 'Cursor', grok: 'Grok', copilot: 'Copilot', opencode: 'OpenCode' };
export const agentLabel = (id) => AGENT_LABELS[id] || id.charAt(0).toUpperCase() + id.slice(1);

// The agents with the most sessions get a column each; the rest share one 'khác' column.
export function agentColumns(rows, max = MAX_AGENT_COLUMNS) {
  const totals = new Map();
  for (const r of rows) for (const [a, n] of Object.entries(r.agents || {})) totals.set(a, (totals.get(a) || 0) + n);
  const order = [...totals.entries()].filter(([, n]) => n > 0).sort(([a, x], [b, y]) => y - x || a.localeCompare(b)).map(([a]) => a);
  if (order.length <= max) return { shown: order, folded: [] };
  return { shown: order.slice(0, max - 1), folded: order.slice(max - 1) };
}

export function renderTable(rows, { since, until, today = until, scope = 'máy này', share = '', useColor = false, agents = true }) {
  const p = palette(useColor);
  const cols = agents ? agentColumns(rows) : { shown: [], folded: [] };
  const heads = [...cols.shown.map(agentLabel), ...(cols.folded.length ? ['khác'] : [])];
  const widths = heads.map((h) => Math.max(5, h.length));
  const cells = (r) => [...cols.shown.map((a) => r.agents?.[a] || 0), ...(cols.folded.length ? [cols.folded.reduce((s, a) => s + (r.agents?.[a] || 0), 0)] : [])];
  const days = Math.round((new Date(`${until}T00:00:00`) - new Date(`${since}T00:00:00`)) / DAY_MS) + 1;
  const max = Math.max(1, ...rows.map((r) => r.sessions));
  const name = Math.max(5, ...rows.map((r) => r.skill.length));
  const lines = [p.bold(`Skill FLOW · ${days} ngày (${shortDay(since)}–${shortDay(until)}) · ${scope}`), ''];
  const head = `  ${'skill'.padEnd(name)}  ${'phiên'.padEnd(18)}${heads.map((h, i) => `${h.padStart(widths[i])} `).join('')}${heads.length ? ' ' : ''}lần cuối`;
  lines.push(p.dim(head));
  for (const r of rows) {
    const b = bar(r.sessions, max);
    const count = r.sessions ? String(r.sessions) : '—';
    const used = `${p.accent(b.padEnd(12))} ${count.padStart(5)}`;
    const split = heads.length ? `${cells(r).map((n, i) => `${String(n).padStart(widths[i])} `).join('')} ` : '';
    const when = r.sessions ? ago(r.last, today) : p.dim('chưa dùng');
    lines.push(`  ${r.skill.padEnd(name)}  ${used}${split}${when}`);
  }
  const rare = rows.filter((r) => r.sessions < RARE_BELOW).map((r) => r.skill);
  lines.push('');
  if (rare.length) lines.push(`${p.warn('Ít dùng')} (<${RARE_BELOW} phiên): ${rare.join(', ')}`);
  if (share) lines.push(share);
  return lines.join('\n');
}

export function blockedBy(env = process.env) {
  if (env.CI && env.CI !== 'false' && env.CI !== '0') return 'CI';
  if (env.DO_NOT_TRACK && env.DO_NOT_TRACK !== '0' && env.DO_NOT_TRACK !== 'false') return 'DO_NOT_TRACK';
  if (/^(0|off|false|no)$/i.test(env.FLOW_TELEMETRY || '')) return 'FLOW_TELEMETRY';
  return '';
}

export function shareState(prefs = loadUserPrefs(), env = process.env) {
  const t = prefs.telemetry || {};
  const blocked = blockedBy(env);
  return { ...t, enabled: !!t.enabled && !blocked, chosen: !!t.enabled, blocked, endpoint: endpoint(env) };
}

function shareLine(state) {
  if (state.enabled) return `Chia sẻ ẩn danh: BẬT${state.endpoint ? '' : ' (chưa có máy chủ, chưa gửi gì)'} — xem gói: flow stat share preview · tắt: flow stat share off`;
  if (state.blocked) return `Chia sẻ ẩn danh: TẮT do ${state.blocked}`;
  return 'Chia sẻ ẩn danh: TẮT — bật: flow stat share on';
}

export function buildPayload(events, { id, version, from, through, platform = process.platform }) {
  const byDay = new Map();
  for (const e of events) {
    if (e.d < from || e.d > through) continue;
    const key = `${e.d}|${e.agent}`;
    if (!byDay.has(key)) byDay.set(key, new Map());
    const m = byDay.get(key);
    if (!m.has(e.s)) m.set(e.s, new Set());
    m.get(e.s).add(e.session);
  }
  const days = [...byDay.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([key, m]) => {
      const [d, agent] = key.split('|');
      return { d, agent, counts: Object.fromEntries([...m.entries()].sort(([a], [b]) => a.localeCompare(b)).map(([s, set]) => [s, set.size])) };
    });
  return { schema: SCHEMA, id, v: version, os: platform, days };
}

export function pendingRange(state, today) {
  const through = shiftDay(today, -1);
  const oldest = shiftDay(today, -MAX_BACKLOG_DAYS);
  const next = state.sentThrough ? shiftDay(state.sentThrough, 1) : through;
  return { from: next < oldest ? oldest : next, through };
}

function setTelemetry(patch) {
  const file = userPrefsPath();
  let raw = {};
  try {
    raw = JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch {}
  raw.telemetry = { ...(raw.telemetry || {}), ...patch };
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, `${JSON.stringify(raw, null, 2)}\n`);
  return raw.telemetry;
}

export function shouldAsk({ cmd, env = process.env, isTTY, prefs = loadUserPrefs() }) {
  if (!isTTY || blockedBy(env) || !endpoint(env)) return false;
  if (prefs.telemetry?.askedAt) return false;
  return !['hook', 'sessions', 'help', '--help', '-h', 'version', '--version', '-v', 'stat', 'mark', undefined].includes(cmd);
}

export async function askConsent({ input = process.stdin, output = process.stderr } = {}) {
  const { createInterface } = await import('node:readline/promises');
  const rl = createInterface({ input, output });
  output.write(
    [
      '',
      'FLOW muốn đếm ẩn danh skill nào được dùng để biết skill nào cần làm tốt hơn.',
      'Chỉ gửi: tên skill, số phiên mỗi ngày, bản FLOW, tên agent (Claude, Codex, Gemini…), hệ điều hành, một mã ngẫu nhiên.',
      'Không gửi: tên repo, đường dẫn, nội dung, email, tên máy. Đổi ý lúc nào cũng được: flow stat share off.',
      '',
    ].join('\n'),
  );
  let answer = '';
  try {
    answer = await rl.question('Bật chia sẻ ẩn danh? [y/N] ');
  } finally {
    rl.close();
  }
  const yes = /^(y|yes|c|có|co)$/i.test(answer.trim());
  const today = localDay(Date.now());
  if (yes) enableShare(today);
  else setTelemetry({ askedAt: today });
  output.write(yes ? 'Đã bật. Xem gói sẽ gửi: flow stat share preview\n\n' : 'Đã giữ TẮT.\n\n');
  return yes;
}

function enableShare(today) {
  const cur = loadUserPrefs().telemetry || {};
  return setTelemetry({ enabled: true, id: cur.id || randomUUID(), askedAt: cur.askedAt || today, sentThrough: cur.sentThrough || shiftDay(today, -1) });
}

export function maybeSendInBackground({ home, env = process.env, now = Date.now(), spawnFn = spawn } = {}) {
  try {
    const state = shareState(loadUserPrefs(), env);
    if (!state.enabled || !state.endpoint) return false;
    if (state.lastTry && now - state.lastTry < DAY_MS) return false;
    if (state.sentThrough && state.sentThrough >= shiftDay(localDay(now), -1)) return false;
    setTelemetry({ lastTry: now });
    const child = spawnFn(process.execPath, [path.join(home, 'bin', 'flow.mjs'), 'stat', 'share', 'send'], { detached: true, stdio: 'ignore', windowsHide: true, env });
    child.unref?.();
    return true;
  } catch {
    return false;
  }
}

async function sendNow({ home, version, env, log }) {
  const state = shareState(loadUserPrefs(), env);
  if (!state.enabled || !state.endpoint) return 0;
  const today = localDay(Date.now());
  const { from, through } = pendingRange(state, today);
  if (from > through) return 0;
  const { events } = collectUsage({ home, since: from, marks: marksDir(env) });
  const payload = buildPayload(events, { id: state.id, version, from, through });
  if (payload.days.length) {
    const res = await fetch(`${state.endpoint}/v1/usage`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(payload), signal: AbortSignal.timeout(5000) });
    if (!res.ok) {
      log(`Gửi thất bại: HTTP ${res.status}`);
      return 1;
    }
  }
  setTelemetry({ sentThrough: through });
  return 0;
}

async function forgetShared(state, { log }) {
  if (!state.id) {
    log('Máy này chưa gửi gì, không có gì để xoá.');
    return 0;
  }
  if (!state.endpoint) {
    log('Chưa có máy chủ thống kê, không có gì để xoá.');
    return 0;
  }
  try {
    const res = await fetch(`${state.endpoint}/v1/usage`, { method: 'DELETE', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ id: state.id }), signal: AbortSignal.timeout(8000) });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
  } catch (e) {
    log(`Xoá thất bại (${e.message}); chia sẻ vẫn giữ nguyên. Thử lại sau.`);
    return 1;
  }
  setTelemetry({ enabled: false, id: null, sentThrough: null });
  log('Đã xoá mọi số máy này từng gửi và tắt chia sẻ. Bật lại sẽ dùng mã mới.');
  return 0;
}

async function showGlobal({ env, log, opts }) {
  const url = endpoint(env);
  if (!url) {
    log('Chưa có máy chủ thống kê chung.');
    return 1;
  }
  let data;
  try {
    const res = await fetch(`${url}/v1/summary?days=${encodeURIComponent(String(opts.since || '30d').replace(/d$/, ''))}`, { signal: AbortSignal.timeout(8000) });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    data = await res.json();
  } catch (e) {
    log(`Không đọc được số chung: ${e.message}`);
    return 1;
  }
  if (opts.json) {
    log(JSON.stringify(data, null, 2));
    return 0;
  }
  const rows = (data.skills || []).map((r) => ({ skill: r.skill, sessions: r.sessions || 0, agents: r.agents || { claude: r.claude || 0, codex: r.codex || 0 }, last: r.last || '' }));
  log(renderTable(rows, { since: data.since, until: data.until, scope: `${data.installs || 0} máy đã chia sẻ`, useColor: !!process.stdout.isTTY && !env.NO_COLOR }));
  return 0;
}

// Run by each skill as it loads. Silent and always 0, so a broken mark can never stop the agent's work.
export function cmdMark(skill, { home, env = process.env } = {}) {
  try {
    recordMark(String(skill || ''), { home, env });
  } catch {}
  return 0;
}

export async function cmdStat(opts, { home, version, env = process.env, log = console.log } = {}) {
  const [sub, action] = opts._ || [];
  if (sub === 'share') {
    const today = localDay(Date.now());
    if (action === 'on') {
      const t = enableShare(today);
      const state = shareState(loadUserPrefs(), env);
      log(state.blocked ? `Đã ghi BẬT, nhưng đang bị tắt do ${state.blocked}.` : `Đã bật chia sẻ ẩn danh (mã ${t.id.slice(0, 8)}…). Chỉ gửi từ hôm nay trở đi.`);
      return 0;
    }
    if (action === 'off') {
      setTelemetry({ enabled: false, askedAt: loadUserPrefs().telemetry?.askedAt || today });
      log('Đã tắt chia sẻ ẩn danh. Muốn xoá cả số đã gửi: flow stat share forget');
      return 0;
    }
    if (action === 'send') return sendNow({ home, version, env, log });
    const state = shareState(loadUserPrefs(), env);
    if (action === 'forget') return forgetShared(state, { log });
    if (action === 'preview') {
      const { from, through } = pendingRange(state.chosen ? state : { sentThrough: shiftDay(today, -8) }, today);
      const { events } = collectUsage({ home, since: from, marks: marksDir(env) });
      log(JSON.stringify(buildPayload(events, { id: state.id || '<mã ngẫu nhiên khi bật>', version, from, through }), null, 2));
      log(`\nĐây là toàn bộ gói${state.chosen ? ' lần gửi tới' : ' (ví dụ 7 ngày qua)'}; ngoài ra không gửi gì khác.`);
      return 0;
    }
    if (action && action !== 'status') {
      log('flow stat share on | off | status | preview | forget');
      return 1;
    }
    log(shareLine(state));
    if (state.id) log(`Mã: ${state.id}`);
    if (state.sentThrough) log(`Đã gửi tới hết ngày: ${state.sentThrough}`);
    log(`Máy chủ: ${state.endpoint || '(chưa có)'}`);
    return 0;
  }
  if (sub) {
    log('flow stat [--since 30d] [--global] [--json] · flow stat share on|off|status|preview|forget · flow mark <skill>');
    return 1;
  }
  if (opts.global) return showGlobal({ env, log, opts });
  const today = localDay(Date.now());
  const since = parseSince(opts.since, today);
  if (!fs.existsSync(cachePath(env)) && process.stderr.isTTY) process.stderr.write('Đang đọc lịch sử phiên lần đầu, có thể mất vài chục giây…\n');
  const { skills, events } = collectUsage({ home, since, roots: historyRoots(env), cacheFile: cachePath(env), marks: marksDir(env) });
  const rows = summarize(events, skills, { since, until: today });
  if (opts.json) {
    log(JSON.stringify({ since, until: today, skills: rows }, null, 2));
    return 0;
  }
  const state = shareState(loadUserPrefs(), env);
  log(renderTable(rows, { since, until: today, share: shareLine(state), useColor: !!process.stdout.isTTY && !env.NO_COLOR }));
  return 0;
}
