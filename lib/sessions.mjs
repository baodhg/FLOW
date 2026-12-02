import { spawnSync } from 'node:child_process';
import { openSync, readSync, closeSync, readdirSync, readFileSync, statSync, existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline/promises';

function firstLine(file) {
  const fd = openSync(file, 'r');
  try {
    const chunks = [];
    let offset = 0;
    while (offset < 1024 * 1024) {
      const buffer = Buffer.alloc(8192);
      const n = readSync(fd, buffer, 0, buffer.length, offset);
      if (!n) break;
      const end = buffer.subarray(0, n).indexOf(10);
      chunks.push(buffer.subarray(0, end < 0 ? n : end));
      if (end >= 0) break;
      offset += n;
    }
    return Buffer.concat(chunks).toString('utf8');
  } finally { closeSync(fd); }
}

export function listSessions(home) {
  const names = new Map();
  try {
    for (const line of readFileSync(path.join(home, 'session_index.jsonl'), 'utf8').split('\n')) {
      try { const item = JSON.parse(line); if (item.id) names.set(item.id, item); } catch {}
    }
  } catch (error) { if (error.code !== 'ENOENT') throw error; }
  const dbItems = new Map();
  if (!existsSync(home)) return { sessions: [], skipped: 0 };
  const databases = readdirSync(home).filter(x => /^state_\d+\.sqlite$/.test(x)).sort((a, b) => b.localeCompare(a, undefined, { numeric: true }));
  if (databases.length) {
    const result = spawnSync('sqlite3', ['-readonly', '-json', path.join(home, databases[0]), 'SELECT id, title, updated_at, archived FROM threads'], { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 });
    if (result.status === 0) {
      try { for (const row of JSON.parse(result.stdout || '[]')) dbItems.set(row.id, row); }
      catch { console.error('Warning: could not parse Codex session index.'); }
    } else console.error('Warning: could not read Codex session index; some session names may be unavailable.');
  }
  const sessions = new Map();
  let skipped = 0;
  function visit(dir, archived) {
    let entries;
    try { entries = readdirSync(dir, { withFileTypes: true }); }
    catch (error) { if (error.code === 'ENOENT') return; throw error; }
    for (const entry of entries) {
      const file = path.join(dir, entry.name);
      if (entry.isDirectory()) { visit(file, archived); continue; }
      if (!entry.isFile() || !entry.name.endsWith('.jsonl')) continue;
      try {
        const record = JSON.parse(firstLine(file));
        const meta = record.payload;
        const id = meta?.id || meta?.session_id;
        if (record.type !== 'session_meta' || !id) { skipped++; continue; }
        const named = names.get(id);
        const indexed = dbItems.get(id);
        const mtime = statSync(file).mtime.toISOString();
        const item = { id, name: named?.thread_name || indexed?.title || '(unnamed)', cwd: meta.cwd || '', updated: named?.updated_at || (indexed?.updated_at ? new Date(indexed.updated_at * 1000).toISOString() : mtime), archived: archived || !!indexed?.archived };
        if (!sessions.has(id) || sessions.get(id).updated < item.updated) sessions.set(id, item);
      } catch { skipped++; }
    }
  }
  visit(path.join(home, 'sessions'), false);
  visit(path.join(home, 'archived_sessions'), true);
  return { sessions: [...sessions.values()].sort((a, b) => b.updated.localeCompare(a.updated)), skipped };
}

export function agentCommand(agent) {
  const explicit = process.env[`FLOW_${agent.toUpperCase()}_BIN`];
  if (explicit) return explicit;
  const extensions = process.platform === 'win32' ? (process.env.PATHEXT || '.EXE;.CMD;.BAT').split(';') : [''];
  for (const dir of (process.env.PATH || '').split(path.delimiter)) {
    for (const ext of extensions) {
      const candidate = path.join(dir || '.', `${agent}${ext}`);
      if (existsSync(candidate)) return candidate;
    }
  }
  if (agent !== 'codex') return null;
  const root = path.join(os.homedir(), 'Library', 'Application Support', 'orca', 'agent-runtimes', 'codex');
  try {
    for (const version of readdirSync(root).sort((a, b) => b.localeCompare(a, undefined, { numeric: true }))) {
      const bin = path.join(root, version, 'bin', 'codex');
      if (existsSync(bin)) return bin;
    }
  } catch (error) { if (error.code !== 'ENOENT') throw error; }
  return null;
}

export async function cmdSessions(opts) {
  const { discoverHistory } = await import('./session-history.mjs');
  const { sessions, skipped } = discoverHistory();
  if (skipped) console.error(`Warning: could not read ${skipped} session file(s).`);
  if (!sessions.length) { console.error('No local agent sessions found.'); return 1; }
  let query = opts._.join(' ').trim();
  const filter = () => sessions.filter(s => `${s.agent} ${s.name} ${s.cwd} ${s.id}`.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
  if (opts.json) { console.log(JSON.stringify(filter().map(({ file, ...item }) => item), null, 2)); return 0; }
  if (!process.stdin.isTTY || !process.stdout.isTTY) {
    for (const s of filter()) console.log(`${s.agent}\t${s.updated}\t${s.id}\t${s.name}\t${s.cwd}${s.archived ? '\t[archived]' : ''}`);
    return 0;
  }
  const rl = readline.createInterface({ input: process.stdin, output: process.stdout });
  let page = 0;
  try {
    while (true) {
      const matches = filter();
      const pages = Math.max(1, Math.ceil(matches.length / 10));
      page = Math.min(page, pages - 1);
      console.log(`\nAgent sessions: ${matches.length} matches · page ${page + 1}/${pages}${query ? ` · search: ${query}` : ''}`);
      const shown = matches.slice(page * 10, page * 10 + 10);
      shown.forEach((s, i) => console.log(`${String(page * 10 + i + 1).padStart(2)}. [${s.agent}] ${s.name.replace(/[\x00-\x1f\x7f-\x9f]/g, ' ')}${s.archived ? ' [archived]' : ''}\n    ${s.updated.slice(0, 16).replace('T', ' ')}  ${s.cwd.replace(/[\x00-\x1f\x7f-\x9f]/g, ' ')}  ${s.id}`));
      const answer = (await rl.question('Number: open · /text: search · n/p: page · q: quit > ')).trim();
      if (answer === 'q') return 0;
      if (answer === 'n') { page = Math.min(page + 1, pages - 1); continue; }
      if (answer === 'p') { page = Math.max(page - 1, 0); continue; }
      if (answer.startsWith('/')) { query = answer.slice(1).trim(); page = 0; continue; }
      const item = /^\d+$/.test(answer) ? shown[Number(answer) - page * 10 - 1] : null;
      if (!item) { console.log('Choose a number shown on this page.'); continue; }
      const bin = agentCommand(item.agent);
      if (!bin) { console.error(`${item.agent} not found. Add it to PATH or set FLOW_${item.agent.toUpperCase()}_BIN.`); return 1; }
      rl.close();
      const args = item.agent === 'codex' ? ['resume', item.id] : ['--resume', item.id];
      const launchCwd = item.cwd && existsSync(item.cwd) ? item.cwd : process.cwd();
      if (item.agent === 'gemini' && (!item.cwd || !existsSync(item.cwd))) { console.error('Gemini project directory is unknown; open the project directory and use gemini --resume with this session ID.'); return 1; }
      let result;
      if (process.platform === 'win32' && /\.(cmd|bat)$/i.test(bin)) {
        if (!/^[a-f0-9-]{36}$/i.test(item.id) || /[\"%\r\n]/.test(bin)) {
          console.error('Cannot safely launch this session through a Windows command script.');
          return 1;
        }
        result = spawnSync(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', `""${bin}" ${args[0]} ${item.id}"`], { stdio: 'inherit', cwd: launchCwd, windowsVerbatimArguments: true });
      } else result = spawnSync(bin, args, { stdio: 'inherit', cwd: launchCwd });
      if (result.error) { console.error(`Could not start agent: ${result.error.message}`); return 1; }
      return result.status ?? 1;
    }
  } finally { rl.close(); }
}
