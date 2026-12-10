import { spawnSync } from 'node:child_process';
import { openSync, readSync, closeSync, readdirSync, readFileSync, statSync, existsSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { chooseSession } from './session-picker.mjs';
import { AGENTS, PERMISSION, commandLine, resumeCommand } from './session-command.mjs';
import { projectScope, scopeSessions } from './session-scope.mjs';

export function firstLine(file) {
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

export function agentCommand(agent, { home = os.homedir(), env = process.env } = {}) {
  const explicit = env[`FLOW_${agent.toUpperCase()}_BIN`];
  if (explicit) return explicit;
  const extensions = process.platform === 'win32' ? (env.PATHEXT || '.EXE;.CMD;.BAT').split(';') : [''];
  for (const dir of (env.PATH || '').split(path.delimiter).filter(Boolean)) {
    for (const ext of extensions) {
      const candidate = path.join(dir, `${agent}${ext}`);
      if (existsSync(candidate)) return candidate;
    }
  }
  // Desktop apps such as Orca ship their own agent runtimes outside PATH.
  const runtime = { codex: ['bin', 'codex'], claude: ['claude'] }[agent];
  if (runtime) {
    const root = path.join(home, 'Library', 'Application Support', 'orca', 'agent-runtimes', agent);
    try {
      for (const version of readdirSync(root).sort((a, b) => b.localeCompare(a, undefined, { numeric: true }))) {
        const bin = path.join(root, version, ...runtime);
        if (existsSync(bin)) return bin;
      }
    } catch (error) { if (error.code !== 'ENOENT') throw error; }
  }
  const local = path.join(home, '.local', 'bin', agent);
  return existsSync(local) ? local : null;
}

export async function cmdSessions(opts, cwd = process.cwd()) {
  const { discoverHistory } = await import('./session-history.mjs');
  const agent = typeof opts.agent === 'string' ? opts.agent.toLowerCase() : undefined;
  if (opts.agent !== undefined && !AGENTS.includes(agent)) { console.error(`--agent must be one of: ${AGENTS.join(', ')}.`); return 2; }
  const discovered = discoverHistory();
  if (discovered.skipped) console.error(`Warning: could not read ${discovered.skipped} session file(s).`);
  const scope = opts.all ? null : projectScope(cwd);
  let sessions = scope ? scopeSessions(discovered.sessions, scope) : discovered.sessions;
  if (agent) sessions = sessions.filter(s => s.agent === agent);
  const query = opts._.join(' ').trim();
  const filter = () => sessions.filter(s => `${s.agent} ${s.name} ${s.cwd} ${s.id}`.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
  if (opts.json) { console.log(JSON.stringify(filter().map(({ file, ...item }) => item), null, 2)); return 0; }
  const where = scope ? ` for ${scope.name} (${scope.root}); use --all for every project` : '';
  if (!sessions.length) { console.error(`No local agent sessions found${where}.`); return 1; }
  if (!process.stdin.isTTY || !process.stdout.isTTY) {
    for (const s of filter()) console.log(`${s.agent}\t${s.updated}\t${s.id}\t${s.name}\t${s.cwd}${s.archived ? '\t[archived]' : ''}${s.mappedFrom ? `\t[mapped to ${s.launchCwd}]` : ''}`);
    return 0;
  }
  const choice = await chooseSession(sessions, { initialQuery: query, project: scope?.name, initialAgent: agent });
  if (!choice) return 0;
  return runChoice(choice);
}

export function launchSession(item, action = 'resume', { run = spawnSync, log = console.error } = {}) {
  const bin = agentCommand(item.agent);
  if (!bin) { log(`${item.agent} not found. Add it to PATH or set FLOW_${item.agent.toUpperCase()}_BIN.`); return 1; }
  let args;
  try { args = resumeCommand(item, action); } catch (error) { log(error.message); return 1; }
  const launchCwd = item.launchCwd || item.cwd;
  if (!launchCwd || !existsSync(launchCwd)) { log('Original project directory is missing or unknown; cannot safely resume.'); return 1; }
  let result;
  if (process.platform === 'win32' && /\.(cmd|bat)$/i.test(bin)) {
    if (/["%\r\n]/.test(bin)) { log('Cannot safely launch this session through a Windows command script.'); return 1; }
    result = run(process.env.ComSpec || 'cmd.exe', ['/d', '/s', '/c', `""${bin}" ${args.join(' ')}"`], { stdio: 'inherit', cwd: launchCwd, windowsVerbatimArguments: true });
  } else result = run(bin, args, { stdio: 'inherit', cwd: launchCwd });
  if (result.error) { log(`Could not start agent: ${result.error.message}`); return 1; }
  return result.status ?? 1;
}

function copyText(text, { run, platform }) {
  const tools = platform === 'darwin' ? [['pbcopy', []]] : platform === 'win32' ? [['clip', []]] : [['wl-copy', []], ['xclip', ['-selection', 'clipboard']]];
  for (const [bin, args] of tools) {
    const result = run(bin, args, { input: text, stdio: ['pipe', 'ignore', 'ignore'] });
    if (!result.error && result.status === 0) return true;
  }
  return false;
}

export function handoffPrompt(session) {
  return `Use the flow-sessions MCP tool read_session with agent "${session.agent}" and id "${session.id}" to read that session (project: ${session.launchCwd || session.cwd}). Write a handoff with the goal, agreed requirements, decisions, changes, tests, next steps and risks; check Git; then continue the unfinished work.`;
}

export function runChoice(choice, { run = spawnSync, log = console.error, platform = process.platform } = {}) {
  const { session, action } = choice;
  if (action === 'handoff') { log(handoffPrompt(session)); return 0; }
  let line;
  try { line = commandLine(session, action === 'copy' ? 'resume' : action, session.agent, platform); } catch (error) { log(error.message); return 1; }
  if (session.mappedFrom) log(`Folder ${session.mappedFrom} is not on this machine; using ${session.launchCwd}.`);
  if (action === 'copy') {
    log(copyText(line, { run, platform }) ? `Copied (${PERMISSION}): ${line}` : line);
    return 0;
  }
  log(`▶ (${PERMISSION}) ${line}`);
  return launchSession(session, action, { run, log });
}
