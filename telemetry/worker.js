const MAX_BODY = 64 * 1024;
const SKILL = /^(flow|flow-[a-z]{2,20}|blender-craft)$/;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const VERSION = /^\d{1,3}\.\d{1,3}\.\d{1,4}([-+][\w.]{1,20})?$/;
const DAY = /^\d{4}-\d{2}-\d{2}$/;
// Any agent name FLOW can tell apart; new agents need no server change.
const AGENT = /^[a-z][a-z0-9-]{1,23}$/;
const MAX_AGENTS_PER_POST = 12;
const SYSTEMS = new Set(['darwin', 'linux', 'win32']);
const POST_EVERY_MS = 3600000;
const DAY_MS = 86400000;
// The client sends at most the last 30 days; one spare day covers time zones.
export const BACKLOG_DAYS = 31;
export const MAX_ROWS = 600;
// Sessions one install can add to one skill on one day; real use stays far below.
export const MAX_SESSIONS = 200;
export const NEW_INSTALLS_PER_ADDRESS = 5;
export const WINDOWS = [7, 30, 90, 365];
const SUMMARY_FRESH_MS = 3600000;
const KEEP_DAYS = 400;

const dayOf = (ms) => new Date(ms).toISOString().slice(0, 10);

export function validateUsage(body, now = Date.now()) {
  if (!body || typeof body !== 'object' || Array.isArray(body)) return 'body';
  const keys = Object.keys(body).sort().join(',');
  if (keys !== 'days,id,os,schema,v') return 'keys';
  if (body.schema !== 1) return 'schema';
  if (typeof body.id !== 'string' || !UUID.test(body.id)) return 'id';
  if (typeof body.v !== 'string' || !VERSION.test(body.v)) return 'v';
  if (!SYSTEMS.has(body.os)) return 'os';
  if (!Array.isArray(body.days) || body.days.length > MAX_ROWS) return 'days';
  const oldest = dayOf(now - BACKLOG_DAYS * DAY_MS);
  const newest = dayOf(now + DAY_MS);
  if (new Set(body.days.map((day) => day?.agent)).size > MAX_AGENTS_PER_POST) return 'agent';
  let rows = 0;
  for (const day of body.days) {
    if (!day || typeof day !== 'object' || Object.keys(day).sort().join(',') !== 'agent,counts,d') return 'day';
    if (typeof day.d !== 'string' || !DAY.test(day.d) || day.d < oldest || day.d > newest) return 'd';
    if (typeof day.agent !== 'string' || !AGENT.test(day.agent)) return 'agent';
    if (!day.counts || typeof day.counts !== 'object' || Array.isArray(day.counts)) return 'counts';
    const entries = Object.entries(day.counts);
    if (entries.length > 40) return 'counts';
    rows += entries.length;
    if (rows > MAX_ROWS) return 'size';
    for (const [skill, n] of entries) {
      if (!SKILL.test(skill)) return 'skill';
      if (!Number.isInteger(n) || n < 0 || n > 10000) return 'n';
    }
  }
  return '';
}

export function shapeSummary(rows, { since, until, installs }) {
  const bySkill = new Map();
  for (const r of rows) {
    const cur = bySkill.get(r.skill) || { skill: r.skill, sessions: 0, claude: 0, codex: 0, agents: {}, last: '' };
    cur.sessions += r.n;
    if (r.agent === 'claude' || r.agent === 'codex') cur[r.agent] += r.n;
    cur.agents[r.agent] = (cur.agents[r.agent] || 0) + r.n;
    if (r.last > cur.last) cur.last = r.last;
    bySkill.set(r.skill, cur);
  }
  const totals = {};
  for (const row of bySkill.values()) {
    row.agents = Object.fromEntries(Object.entries(row.agents).sort(([a, x], [b, y]) => y - x || a.localeCompare(b)));
    for (const [agent, n] of Object.entries(row.agents)) totals[agent] = (totals[agent] || 0) + n;
  }
  const agents = Object.fromEntries(Object.entries(totals).sort(([a, x], [b, y]) => y - x || a.localeCompare(b)));
  return { since, until, installs, agents, skills: [...bySkill.values()].sort((a, b) => b.sessions - a.sessions || a.skill.localeCompare(b.skill)) };
}

export function summaryWindow(asked) {
  const days = Number(asked) || 30;
  return WINDOWS.find((window) => window >= days) ?? WINDOWS[WINDOWS.length - 1];
}

const json = (data, status = 200, extra = {}) =>
  new Response(JSON.stringify(data), { status, headers: { 'content-type': 'application/json', 'access-control-allow-origin': '*', ...extra } });

async function readJson(request) {
  const length = Number(request.headers.get('content-length') || 0);
  if (length > MAX_BODY) return { error: json({ error: 'too large' }, 413) };
  const text = await request.text();
  if (text.length > MAX_BODY) return { error: json({ error: 'too large' }, 413) };
  try {
    return { body: JSON.parse(text) };
  } catch {
    return { error: json({ error: 'json' }, 400) };
  }
}

async function addressKey(request, env, day) {
  const address = request.headers.get('cf-connecting-ip') || 'unknown';
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`${env.ADDRESS_SALT || 'flow-stat'}|${day}|${address}`));
  return [...new Uint8Array(digest).slice(0, 16)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

async function slowedDown(request, env) {
  if (!env.PER_IP) return false;
  const { success } = await env.PER_IP.limit({ key: request.headers.get('cf-connecting-ip') || 'unknown' });
  return !success;
}

async function postUsage(request, env) {
  if (await slowedDown(request, env)) return json({ error: 'slow down' }, 429);
  const { body, error } = await readJson(request);
  if (error) return error;
  const now = Date.now();
  const problem = validateUsage(body, now);
  if (problem) return json({ error: problem }, 400);
  const seen = await env.DB.prepare('SELECT last_post FROM installs WHERE id = ?').bind(body.id).first();
  if (seen && now - seen.last_post < POST_EVERY_MS) return json({ error: 'slow down' }, 429);
  if (!seen) {
    const day = dayOf(now);
    const key = await addressKey(request, env, day);
    const row = await env.DB.prepare('INSERT INTO newcomers (key, day, n) VALUES (?, ?, 1) ON CONFLICT(key, day) DO UPDATE SET n = n + 1 RETURNING n').bind(key, day).first();
    if (row && row.n > NEW_INSTALLS_PER_ADDRESS) return json({ error: 'too many new installs' }, 429);
  }
  const statements = [env.DB.prepare('INSERT INTO installs (id, last_post) VALUES (?, ?) ON CONFLICT(id) DO UPDATE SET last_post = excluded.last_post').bind(body.id, now)];
  for (const day of body.days) {
    for (const [skill, n] of Object.entries(day.counts)) {
      statements.push(
        env.DB.prepare('INSERT INTO usage (id, day, agent, skill, v, os, n) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id, day, agent, skill) DO UPDATE SET n = excluded.n, v = excluded.v, os = excluded.os').bind(body.id, day.d, day.agent, skill, body.v, body.os, Math.min(n, MAX_SESSIONS)),
      );
    }
  }
  await env.DB.batch(statements);
  return json({ ok: true });
}

async function deleteUsage(request, env) {
  if (await slowedDown(request, env)) return json({ error: 'slow down' }, 429);
  const { body, error } = await readJson(request);
  if (error) return error;
  if (!body || typeof body.id !== 'string' || !UUID.test(body.id) || Object.keys(body).length !== 1) return json({ error: 'id' }, 400);
  const [removed] = await env.DB.batch([
    env.DB.prepare('DELETE FROM usage WHERE id = ?').bind(body.id),
    env.DB.prepare('DELETE FROM installs WHERE id = ?').bind(body.id),
    env.DB.prepare('DELETE FROM summary_cache'),
  ]);
  return json({ ok: true, removed: removed?.meta?.changes ?? 0 });
}

async function getSummary(url, env, now = Date.now()) {
  const days = summaryWindow(url.searchParams.get('days'));
  const headers = { 'cache-control': 'public, max-age=3600' };
  const cached = await env.DB.prepare('SELECT body, at FROM summary_cache WHERE days = ?').bind(days).first();
  if (cached && now - cached.at < SUMMARY_FRESH_MS) return new Response(cached.body, { headers: { 'content-type': 'application/json', 'access-control-allow-origin': '*', ...headers } });
  const until = dayOf(now);
  const since = dayOf(now - (days - 1) * DAY_MS);
  const { results } = await env.DB.prepare('SELECT skill, agent, SUM(n) AS n, MAX(day) AS last FROM usage WHERE day >= ? GROUP BY skill, agent').bind(since).all();
  const count = await env.DB.prepare('SELECT COUNT(DISTINCT id) AS installs FROM usage WHERE day >= ?').bind(since).first();
  const body = JSON.stringify(shapeSummary(results || [], { since, until, installs: count?.installs || 0 }));
  await env.DB.prepare('INSERT INTO summary_cache (days, body, at) VALUES (?, ?, ?) ON CONFLICT(days) DO UPDATE SET body = excluded.body, at = excluded.at').bind(days, body, now).run();
  return new Response(body, { headers: { 'content-type': 'application/json', 'access-control-allow-origin': '*', ...headers } });
}

export async function sweep(env, now = Date.now()) {
  await env.DB.batch([
    env.DB.prepare('DELETE FROM usage WHERE day < ?').bind(dayOf(now - KEEP_DAYS * DAY_MS)),
    env.DB.prepare('DELETE FROM newcomers WHERE day < ?').bind(dayOf(now - DAY_MS)),
  ]);
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (request.method === 'OPTIONS') return new Response(null, { status: 204, headers: { 'access-control-allow-origin': '*', 'access-control-allow-methods': 'GET, POST, DELETE', 'access-control-allow-headers': 'content-type' } });
    if (url.pathname === '/v1/usage' && request.method === 'POST') return postUsage(request, env);
    if (url.pathname === '/v1/usage' && request.method === 'DELETE') return deleteUsage(request, env);
    if (url.pathname === '/v1/summary' && request.method === 'GET') return getSummary(url, env);
    return json({ error: 'not found' }, 404);
  },
  async scheduled(_event, env) {
    await sweep(env);
  },
};
