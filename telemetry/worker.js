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

const dayOf = (ms) => new Date(ms).toISOString().slice(0, 10);

export function validateUsage(body, now = Date.now()) {
  if (!body || typeof body !== 'object' || Array.isArray(body)) return 'body';
  const keys = Object.keys(body).sort().join(',');
  if (keys !== 'days,id,os,schema,v') return 'keys';
  if (body.schema !== 1) return 'schema';
  if (typeof body.id !== 'string' || !UUID.test(body.id)) return 'id';
  if (typeof body.v !== 'string' || !VERSION.test(body.v)) return 'v';
  if (!SYSTEMS.has(body.os)) return 'os';
  if (!Array.isArray(body.days) || body.days.length > 800) return 'days';
  const oldest = dayOf(now - 400 * 86400000);
  const newest = dayOf(now + 86400000);
  if (new Set(body.days.map((day) => day?.agent)).size > MAX_AGENTS_PER_POST) return 'agent';
  for (const day of body.days) {
    if (!day || typeof day !== 'object' || Object.keys(day).sort().join(',') !== 'agent,counts,d') return 'day';
    if (typeof day.d !== 'string' || !DAY.test(day.d) || day.d < oldest || day.d > newest) return 'd';
    if (typeof day.agent !== 'string' || !AGENT.test(day.agent)) return 'agent';
    if (!day.counts || typeof day.counts !== 'object' || Array.isArray(day.counts)) return 'counts';
    const entries = Object.entries(day.counts);
    if (entries.length > 40) return 'counts';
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

const json = (data, status = 200, extra = {}) =>
  new Response(JSON.stringify(data), { status, headers: { 'content-type': 'application/json', 'access-control-allow-origin': '*', ...extra } });

async function postUsage(request, env) {
  if (env.PER_IP) {
    const { success } = await env.PER_IP.limit({ key: request.headers.get('cf-connecting-ip') || 'unknown' });
    if (!success) return json({ error: 'slow down' }, 429);
  }
  const length = Number(request.headers.get('content-length') || 0);
  if (length > MAX_BODY) return json({ error: 'too large' }, 413);
  const text = await request.text();
  if (text.length > MAX_BODY) return json({ error: 'too large' }, 413);
  let body;
  try {
    body = JSON.parse(text);
  } catch {
    return json({ error: 'json' }, 400);
  }
  const problem = validateUsage(body);
  if (problem) return json({ error: problem }, 400);
  const now = Date.now();
  const seen = await env.DB.prepare('SELECT last_post FROM installs WHERE id = ?').bind(body.id).first();
  if (seen && now - seen.last_post < POST_EVERY_MS) return json({ error: 'slow down' }, 429);
  const statements = [env.DB.prepare('INSERT INTO installs (id, last_post) VALUES (?, ?) ON CONFLICT(id) DO UPDATE SET last_post = excluded.last_post').bind(body.id, now)];
  for (const day of body.days) {
    for (const [skill, n] of Object.entries(day.counts)) {
      statements.push(
        env.DB.prepare('INSERT INTO usage (id, day, agent, skill, v, os, n) VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id, day, agent, skill) DO UPDATE SET n = excluded.n, v = excluded.v, os = excluded.os').bind(body.id, day.d, day.agent, skill, body.v, body.os, n),
      );
    }
  }
  await env.DB.batch(statements);
  return json({ ok: true });
}

async function getSummary(url, env) {
  const days = Math.min(365, Math.max(1, Number(url.searchParams.get('days')) || 30));
  const until = dayOf(Date.now());
  const since = dayOf(Date.now() - (days - 1) * 86400000);
  const { results } = await env.DB.prepare('SELECT skill, agent, SUM(n) AS n, MAX(day) AS last FROM usage WHERE day >= ? GROUP BY skill, agent').bind(since).all();
  const count = await env.DB.prepare('SELECT COUNT(DISTINCT id) AS installs FROM usage WHERE day >= ?').bind(since).first();
  return json(shapeSummary(results || [], { since, until, installs: count?.installs || 0 }), 200, { 'cache-control': 'public, max-age=3600' });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (request.method === 'OPTIONS') return new Response(null, { status: 204, headers: { 'access-control-allow-origin': '*', 'access-control-allow-methods': 'GET, POST', 'access-control-allow-headers': 'content-type' } });
    if (url.pathname === '/v1/usage' && request.method === 'POST') return postUsage(request, env);
    if (url.pathname === '/v1/summary' && request.method === 'GET') return getSummary(url, env);
    return json({ error: 'not found' }, 404);
  },
};
