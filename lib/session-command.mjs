// One table for how each agent reopens its own session. Resuming always runs
// with full access: the agent will not ask before running commands.
export const AGENTS = ['claude', 'codex', 'agy', 'gemini'];
export const AGENT_LABELS = { claude: 'Claude', codex: 'Codex', agy: 'agy', gemini: 'Gemini' };
export const PERMISSION = 'full-access';

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

const COMMANDS = {
  codex: { resume: id => ['--dangerously-bypass-approvals-and-sandbox', 'resume', id], fork: id => ['--dangerously-bypass-approvals-and-sandbox', 'fork', id] },
  claude: { resume: id => ['--resume', id, '--dangerously-skip-permissions'], fork: id => ['--resume', id, '--fork-session', '--dangerously-skip-permissions'] },
  agy: { resume: id => ['--conversation', id, '--dangerously-skip-permissions'] },
  gemini: { resume: id => ['--resume', id, '--yolo'] },
};

export function canFork(agent) { return !!COMMANDS[agent]?.fork; }

export function resumeCommand(session, action = 'resume') {
  const table = COMMANDS[session.agent];
  if (!table) throw new Error(`Unknown agent: ${session.agent}; expected one of ${AGENTS.join(', ')}.`);
  if (!UUID.test(String(session.id))) throw new Error('Invalid session ID.');
  if (!table[action]) throw new Error(`${AGENT_LABELS[session.agent]} cannot ${action} a session.`);
  return table[action](session.id);
}

export function shellQuote(value) { return `'${String(value).replace(/'/g, "'\\''")}'`; }

const plain = value => /^[\w@%+=:,./-]+$/.test(value) ? value : shellQuote(value);

export function commandLine(session, action = 'resume', bin = session.agent, platform = process.platform) {
  const cwd = session.launchCwd || session.cwd;
  const args = resumeCommand(session, action);
  if (platform === 'win32') {
    const command = [/[\s&|<>^]/.test(bin) ? `"${bin}"` : bin, ...args].join(' ');
    return cwd ? `cd /d "${cwd}" && ${command}` : command;
  }
  const command = [bin, ...args].map(plain).join(' ');
  return cwd ? `cd ${shellQuote(cwd)} && ${command}` : command;
}
