import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import worker, { MAX_ROWS, MAX_SESSIONS, NEW_INSTALLS_PER_ADDRESS, summaryWindow, sweep, validateUsage } from '../telemetry/worker.js';

const sqlite = await import('node:sqlite').catch(() => null);
const SCHEMA = fs.readFileSync(path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'telemetry', 'schema.sql'), 'utf8');
const needsSqlite = { skip: sqlite ? false : 'node:sqlite needs Node 22' };
const DAY_MS = 86400000;
const today = () => new Date().toISOString().slice(0, 10);
const daysAgo = (n) => new Date(Date.now() - n * DAY_MS).toISOString().slice(0, 10);

function fakeD1() {
  const db = new sqlite.DatabaseSync(':memory:');
  db.exec(SCHEMA);
  const statement = (sql, args = []) => ({
    bind: (...values) => statement(sql, values),
    first: async () => db.prepare(sql).get(...args) ?? null,
    all: async () => ({ results: db.prepare(sql).all(...args) }),
    run: async () => ({ meta: { changes: Number(db.prepare(sql).run(...args).changes) } }),
  });
  return {
    db,
    prepare: (sql) => statement(sql),
    async batch(list) {
      db.exec('BEGIN');
      try {
        const out = [];
        for (const item of list) out.push(await item.run());
        db.exec('COMMIT');
        return out;
      } catch (error) {
        db.exec('ROLLBACK');
        throw error;
      }
    },
  };
}

const uuid = (n) => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`;
const payload = (id, counts = { flow: 3 }, d = daysAgo(1)) => ({ schema: 1, id, v: '1.6.0', os: 'darwin', days: [{ d, agent: 'codex', counts }] });
const post = (env, body, address = '203.0.113.9') =>
  worker.fetch(new Request('https://x/v1/usage', { method: 'POST', body: JSON.stringify(body), headers: { 'cf-connecting-ip': address } }), env);
const summary = async (env, days = 30) => (await worker.fetch(new Request(`https://x/v1/summary?days=${days}`), env)).json();

test('the server refuses days older than the client ever sends and posts with too many rows', () => {
  const now = Date.now();
  assert.equal(validateUsage(payload(uuid(1), { flow: 1 }, daysAgo(30)), now), '');
  assert.equal(validateUsage(payload(uuid(1), { flow: 1 }, daysAgo(40)), now), 'd');
  const skills = Object.fromEntries(Array.from({ length: 20 }, (_, i) => [`flow-s${String.fromCharCode(97 + i)}x`, 1]));
  const days = Array.from({ length: 31 }, (_, i) => ({ d: daysAgo(i), agent: 'codex', counts: skills }));
  assert.ok(days.length * 20 > MAX_ROWS);
  assert.equal(validateUsage({ ...payload(uuid(1)), days }, now), 'size');
});

test('one install cannot add more than the session cap to a skill on one day', needsSqlite, async () => {
  const env = { DB: fakeD1() };
  assert.equal((await post(env, payload(uuid(1), { flow: 9999 }))).status, 200);
  assert.equal(env.DB.db.prepare('SELECT n FROM usage').get().n, MAX_SESSIONS);
});

test('one address can only bring a few new installs a day, and never stores the address', needsSqlite, async () => {
  const env = { DB: fakeD1() };
  for (let i = 1; i <= NEW_INSTALLS_PER_ADDRESS; i++) assert.equal((await post(env, payload(uuid(i)))).status, 200);
  assert.equal((await post(env, payload(uuid(99)))).status, 429);
  assert.equal((await post(env, payload(uuid(98)), '198.51.100.7')).status, 200);
  assert.equal(env.DB.db.prepare('SELECT COUNT(*) AS n FROM usage WHERE id = ?').get(uuid(99)).n, 0);
  const keys = env.DB.db.prepare('SELECT key FROM newcomers').all().map((row) => row.key);
  assert.ok(keys.every((key) => /^[0-9a-f]{32}$/.test(key) && !key.includes('203')));
});

test('the summary is computed once an hour, not on every read', needsSqlite, async () => {
  const env = { DB: fakeD1() };
  await post(env, payload(uuid(1), { flow: 3 }));
  assert.equal((await summary(env)).skills[0].sessions, 3);
  env.DB.db.prepare("UPDATE usage SET n = 50").run();
  assert.equal((await summary(env)).skills[0].sessions, 3);
  env.DB.db.prepare('UPDATE summary_cache SET at = at - 3600001').run();
  assert.equal((await summary(env)).skills[0].sessions, 50);
});

test('any asked window snaps to one of a few, so reads cannot dodge the cache', () => {
  assert.equal(summaryWindow('1'), 7);
  assert.equal(summaryWindow('30'), 30);
  assert.equal(summaryWindow('31'), 90);
  assert.equal(summaryWindow('5000'), 365);
  assert.equal(summaryWindow('junk'), 30);
  assert.equal(summaryWindow(null), 30);
});

test('an install can delete everything it sent, and the totals forget it at once', needsSqlite, async () => {
  const env = { DB: fakeD1() };
  await post(env, payload(uuid(1), { flow: 3 }));
  await post(env, payload(uuid(2), { flow: 4 }));
  assert.equal((await summary(env)).skills[0].sessions, 7);
  const forget = (body) => worker.fetch(new Request('https://x/v1/usage', { method: 'DELETE', body: JSON.stringify(body) }), env);
  assert.equal((await forget({ id: 'not-an-id' })).status, 400);
  const res = await forget({ id: uuid(1) });
  assert.deepEqual(await res.json(), { ok: true, removed: 1 });
  assert.equal((await summary(env)).skills[0].sessions, 4);
  assert.equal(env.DB.db.prepare('SELECT COUNT(*) AS n FROM installs WHERE id = ?').get(uuid(1)).n, 0);
});

test('the daily sweep drops rows past the keep window and spent address counters', needsSqlite, async () => {
  const env = { DB: fakeD1() };
  env.DB.db.prepare("INSERT INTO usage VALUES (?, ?, 'codex', 'flow', '1.6.0', 'darwin', 1)").run(uuid(1), daysAgo(401));
  env.DB.db.prepare("INSERT INTO usage VALUES (?, ?, 'codex', 'flow', '1.6.0', 'darwin', 1)").run(uuid(1), today());
  env.DB.db.prepare("INSERT INTO newcomers VALUES ('a', ?, 1), ('b', ?, 1)").run(daysAgo(3), today());
  await sweep(env);
  assert.equal(env.DB.db.prepare('SELECT COUNT(*) AS n FROM usage').get().n, 1);
  assert.deepEqual(env.DB.db.prepare('SELECT key FROM newcomers').all().map((row) => row.key), ['b']);
});
