import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { agentCommand } from './sessions.mjs';
import { resumeCommand, shellQuote } from './session-command.mjs';

export function openSession(session, { platform = process.platform, run = spawnSync } = {}) {
  const bin = agentCommand(session.agent);
  if (!bin) throw new Error(`${session.agent} not found; install it or set FLOW_${session.agent.toUpperCase()}_BIN.`);
  const cwd = session.launchCwd || session.cwd;
  if (!cwd || !existsSync(cwd)) throw new Error('The original project directory is missing; restore it before opening this session.');
  const args = resumeCommand(session);
  let result;
  if (platform === 'darwin') {
    const command = `cd ${shellQuote(cwd)} && ${[bin, ...args].map(shellQuote).join(' ')}`;
    const script = `tell application "Terminal" to do script ${JSON.stringify(command)}`;
    result = run('osascript', ['-e', script], { encoding: 'utf8', timeout: 15000 });
  } else throw new Error('Opening a new terminal automatically is not supported on this platform; run flow sessions in a terminal and select the session.');
  if (result.error || result.status !== 0) throw new Error(`Could not open terminal: ${result.error?.message || (result.stderr || '').trim() || `exit ${result.status}`}`);
}
