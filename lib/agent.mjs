import { spawnSync } from 'node:child_process';
import path from 'node:path';

// Names agents use for themselves, folded to one short id each. Anything else is kept as its own slug,
// so a new agent shows up under its own name instead of being lost.
const ALIASES = {
  claude: 'claude', 'claude-code': 'claude', claudecode: 'claude',
  codex: 'codex', 'codex-cli': 'codex', 'openai-codex': 'codex',
  gemini: 'gemini', 'gemini-cli': 'gemini',
  agy: 'agy', antigravity: 'agy', 'antigravity-cli': 'agy',
  cursor: 'cursor', 'cursor-agent': 'cursor',
  grok: 'grok', 'grok-cli': 'grok',
  opencode: 'opencode', qwen: 'qwen', 'qwen-code': 'qwen', kiro: 'kiro', 'kiro-cli': 'kiro', amp: 'amp', aider: 'aider', goose: 'goose', cline: 'cline', copilot: 'copilot', 'copilot-cli': 'copilot', droid: 'droid', crush: 'crush', windsurf: 'windsurf',
};
const PROCESS_NAMES = new Set(Object.keys(ALIASES));
// Session ids an agent puts in its own environment. Only the detected agent's variables are read,
// so one agent's session is never borrowed by another started from it.
const SESSION_VARS = { claude: ['CLAUDE_CODE_SESSION_ID'], codex: ['CODEX_THREAD_ID', 'CODEX_SESSION_ID'], gemini: ['GEMINI_SESSION_ID'], agy: ['AGY_SESSION_ID'], cursor: ['CURSOR_SESSION_ID'] };

export function agentSlug(value) {
  const raw = String(value || '').toLowerCase().trim();
  if (!raw) return '';
  const head = raw.split(/[_/@\s]/)[0].replace(/[^a-z0-9-]/g, '').replace(/-+v?\d.*$/, '').replace(/^-+|-+$/g, '');
  if (ALIASES[head]) return ALIASES[head];
  const known = Object.keys(ALIASES).find((name) => head.startsWith(`${name}-`));
  if (known) return ALIASES[known];
  return /^[a-z][a-z0-9-]{1,23}$/.test(head) ? head : '';
}

// chain: ancestor processes, nearest first, as [{ pid, name }].
export function detectAgent(env = process.env, chain = []) {
  let agent = agentSlug(env.AI_AGENT);
  if (!agent && env.CLAUDECODE) agent = 'claude';
  if (!agent && Object.keys(env).some((k) => k.startsWith('CODEX_') && k !== 'CODEX_HOME')) agent = 'codex';
  if (!agent && env.GEMINI_CLI) agent = 'gemini';
  if (!agent && Object.keys(env).some((k) => k.startsWith('AGY_CLI_'))) agent = 'agy';
  if (!agent && (env.CURSOR_AGENT || env.CURSOR_TRACE_ID)) agent = 'cursor';
  const owner = chain.find((p) => PROCESS_NAMES.has(processName(p.name)));
  if (!agent && owner) agent = ALIASES[processName(owner.name)];
  const named = [...(SESSION_VARS[agent] || []), 'AI_AGENT_SESSION_ID'].map((k) => env[k]).find(Boolean);
  const session = named ? String(named).slice(0, 80) : owner ? `pid-${owner.pid}` : chain[0] ? `pid-${chain[0].pid}` : '';
  return { agent: agent || 'unknown', session };
}

function processName(name) {
  return path.basename(String(name || '')).toLowerCase().replace(/\.exe$/, '');
}

export function processChain(start = process.ppid, limit = 8) {
  const chain = [];
  if (process.platform === 'win32') return start ? [{ pid: start, name: '' }] : chain;
  let pid = start;
  while (pid > 1 && chain.length < limit) {
    const res = spawnSync('ps', ['-o', 'ppid=,comm=', '-p', String(pid)], { encoding: 'utf8', timeout: 1000 });
    const m = /^\s*(\d+)\s+(.+?)\s*$/.exec(res.stdout || '');
    if (!m) break;
    chain.push({ pid, name: m[2] });
    pid = Number(m[1]);
  }
  return chain;
}
