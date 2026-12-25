import type { AgentSession, TerminalEvent, WorktreeCommand, WorktreeSetupConfig } from "../../src/core";

type Output = { onmessage: (message: ArrayBuffer | TerminalEvent) => void };
type Input = Record<string, unknown>;

interface FakeRun {
  terminal: number;
  folder: string;
  lines: string[];
  code: number;
  state: WorktreeCommand["state"];
  output?: Output;
  onEnd: (run: FakeRun) => void;
}

const STEP_MS = 700;
const encoder = new TextEncoder();
const runs = new Map<number, FakeRun>();
let nextTerminal = 5000;
let config: WorktreeSetupConfig = { setup: "npm ci", archive: "npm run archive", copy: [".env.local"], shared: ["node_modules"], startup: "wait", source: "repo", approved: false };

export const setupConfig = () => config;

export const infoOf = (terminal: number): WorktreeCommand => {
  const run = runs.get(terminal)!;
  return { terminal, state: run.state, exit_code: run.state === "done" || run.state === "failed" ? run.code : null };
};

const write = (run: FakeRun, line: string) => {
  run.lines.push(line);
  run.output?.onmessage(encoder.encode(`${line}\r\n`).buffer);
};

const end = (run: FakeRun, state: WorktreeCommand["state"]) => {
  if (run.state !== "running") return;
  run.state = state;
  run.output?.onmessage({ kind: "exited", code: state === "stopped" ? null : run.code, signal: state === "stopped" ? "Hangup: 1" : null });
  run.onEnd(run);
};

export function startCommand(folder: string, command: string, onEnd: FakeRun["onEnd"]): number {
  const terminal = nextTerminal++;
  const run: FakeRun = { terminal, folder, lines: [`$ ${command}`], code: command.includes("fail") ? 7 : 0, state: "running", onEnd };
  runs.set(terminal, run);
  let step = 0;
  const timer = setInterval(() => {
    step += 1;
    if (run.state !== "running") return clearInterval(timer);
    if (step < 7) return write(run, `[preview] step ${step} of 6`);
    clearInterval(timer);
    end(run, run.code === 0 ? "done" : "failed");
  }, STEP_MS);
  return terminal;
}

export function attachCommand(terminal: number, output: Output): boolean {
  const run = runs.get(terminal);
  if (!run) return false;
  run.output = output;
  setTimeout(() => output.onmessage(encoder.encode(run.lines.map((line) => `${line}\r\n`).join("")).buffer), 30);
  if (run.state !== "running") setTimeout(() => output.onmessage({ kind: "exited", code: run.code, signal: null }), 60);
  return true;
}

export const withCommands = (session: AgentSession): AgentSession => ({
  ...session,
  setup: session.setup && infoOf(session.setup.terminal),
  archive: session.archive && infoOf(session.archive.terminal),
});

export const handlers: Record<string, (input: Input) => unknown> = {
  read_worktree_setup: () => config,
  approve_worktree_setup: () => (config = { ...config, approved: true }),
  save_personal_worktree_setup: ({ config: next }) => (config = { ...(next as WorktreeSetupConfig), source: "personal", approved: true }),
  stop_worktree_command: ({ terminal }) => {
    const run = runs.get(Number(terminal));
    if (run) end(run, "stopped");
    return null;
  },
};
