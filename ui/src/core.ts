import type { ErrorBody, Hit } from "./kit";

export interface OpenedFolder {
  name: string;
  path: string;
}

export interface OpenedFile {
  path: string;
  lines: string[];
  redacted_lines: number;
}

export interface WorktreeChoice { id: string | null; path: string; repository: string; base_branch: string | null; branch: string | null; changed: number; untracked: number }
export interface WorktreeList { worktrees: WorktreeChoice[]; unreadable: { path: string; reason: string }[]; skipped: number }
export interface DiffLine { kind: " " | "+" | "-"; old_line: number | null; new_line: number | null; text: string }
export interface DiffFile { path: string; status: "added" | "modified" | "deleted" | "renamed" | "untracked"; old_path: string | null; hunks: { header: string; lines: DiffLine[] }[] }
export interface DiffReport { worktree: string; base_branch: string; merge_base: string; files: DiffFile[]; omitted: { path: string; reason: string }[]; redacted_lines: number; truncated: boolean }

export interface ConfiguredAgent { name: string; provider: string; enabled: boolean; program_found: boolean }
export interface AgentSession { id: number; name: string; provider: string; branch: string; worktree: string; state: "running" | "waiting" | "exited" | "failed"; exit_code: number | null; last_output: string; discarded_output_bytes: number; error: string | null; changed_files: number; added_lines: number; removed_lines: number; }

export interface WorkspaceSummary {
  files: number;
  skipped: Record<string, number>;
  redacted_lines: number;
}

export interface Page {
  limit: number;
  returned: number;
  total: number;
  has_more: boolean;
  next_cursor: string | null;
}

export interface Meta {
  request_id: string;
  generated_at: string;
  duration_ms: number;
  workspace?: WorkspaceSummary;
  page?: Page;
}

export interface Success<T> {
  data: T;
  meta: Meta;
  warnings: { code: string; message: string }[];
}

export interface Failure {
  error: ErrorBody;
  meta: Pick<Meta, "request_id">;
}

export interface Rates {
  received: number;
  sent: number;
}

export interface ResourceSample {
  age_seconds: number;
  cpu: { user: number; system: number; cores: number[] } | null;
  memory: { total: number; used: number; app: number; wired: number; compressed: number; swap: number | null } | null;
  network: Rates | null;
}

export interface Resources {
  interval_seconds: number;
  samples: ResourceSample[];
  pressure: "normal" | "warning" | "critical" | null;
  core_groups: { kind: "efficiency" | "performance" | "super"; cores: number[] }[];
}

export type Metric = "cpu" | "memory" | "network";

export interface AppUsage {
  name: string;
  processes: number;
  value: number;
  network: Rates | null;
  members: { name: string; pid: number; value: number }[];
}

export interface AppList {
  apps: AppUsage[];
  total: number;
  measuring: boolean;
}

export interface TerminalFolder {
  path: string | null;
  location: string;
  branch: string | null;
}

export interface TerminalFolders {
  folders: TerminalFolder[];
  skipped: number;
}

export type TerminalEvent = { kind: "foreground"; process: string } | { kind: "discarded"; bytes: number } | { kind: "exited"; code: number | null; signal: string | null };

export interface TerminalSize {
  rows: number;
  columns: number;
}

interface OutputChannel {
  onmessage: (message: ArrayBuffer | TerminalEvent) => void;
}

interface Commands {
  current_folder: { input: undefined; output: OpenedFolder | null };
  choose_folder: { input: undefined; output: OpenedFolder | null };
  search: { input: { query: string; limit: number; cursor: string | null }; output: Success<Hit[]> };
  read_file: { input: { path: string }; output: Success<OpenedFile> };
  list_worktrees: { input: undefined; output: Success<WorktreeList> };
  read_diff: { input: { worktree: string }; output: Success<DiffReport> };
  terminal_folders: { input: undefined; output: Success<TerminalFolders> };
  open_terminal: { input: TerminalSize & { path: string; output: OutputChannel }; output: number };
  write_terminal: { input: { id: number; input: string }; output: null };
  resize_terminal: { input: TerminalSize & { id: number }; output: null };
  acknowledge_terminal: { input: { id: number; bytes: number }; output: null };
  close_terminal: { input: { id: number }; output: null };
  list_configured_agents: { input: undefined; output: ConfiguredAgent[] };
  set_agent_enabled: { input: { name: string; enabled: boolean }; output: ConfiguredAgent[] };
  allowed_worktree_roots: { input: undefined; output: string[] };
  choose_worktree_directory: { input: undefined; output: string[] };
  create_agent_session: { input: { agent: string; name: string; base_branch: string }; output: AgentSession };
  list_agent_sessions: { input: undefined; output: AgentSession[] };
  stop_agent_session: { input: { id: number }; output: null };
  remove_agent_worktree: { input: { id: number; confirmed: boolean }; output: null };
  resources: { input: undefined; output: Resources };
  resource_apps: { input: { metric: Metric }; output: AppList };
  close_resources: { input: undefined; output: null };
}

declare global {
  interface Window {
    __TAURI__?: { core: { invoke: (command: string, input?: object) => Promise<unknown>; Channel: new () => OutputChannel } };
  }
}

const OUTSIDE_DESK = "the page is not running inside FLOW Desk";

async function call<Name extends keyof Commands>(name: Name, input?: Commands[Name]["input"]): Promise<Commands[Name]["output"]> {
  if (!window.__TAURI__) throw new Error(OUTSIDE_DESK);
  return (await window.__TAURI__.core.invoke(name, input)) as Commands[Name]["output"];
}

export const currentFolder = () => call("current_folder");
export const chooseFolder = () => call("choose_folder");
export const search = (query: string, limit: number, cursor: string | null) => call("search", { query, limit, cursor });
export const readFile = (path: string) => call("read_file", { path });
export const listWorktrees = () => call("list_worktrees");
export const readDiff = (worktree: string) => call("read_diff", { worktree });
export const readResources = () => call("resources");
export const readResourceApps = (metric: Metric) => call("resource_apps", { metric });
export const closeResources = () => call("close_resources");

export const terminalFolders = () => call("terminal_folders");
export const writeTerminal = (id: number, input: string) => call("write_terminal", { id, input });
export const resizeTerminal = (id: number, size: TerminalSize) => call("resize_terminal", { id, ...size });
export const acknowledgeTerminal = (id: number, bytes: number) => call("acknowledge_terminal", { id, bytes });
export const closeTerminal = (id: number) => call("close_terminal", { id });
export const listConfiguredAgents = () => call("list_configured_agents");
export const setAgentEnabled = (name: string, enabled: boolean) => call("set_agent_enabled", { name, enabled });
export const allowedWorktreeRoots = () => call("allowed_worktree_roots");
export const chooseWorktreeDirectory = () => call("choose_worktree_directory");
export const createAgentSession = (agent: string, name: string, base_branch: string) => call("create_agent_session", { agent, name, base_branch });
export const listAgentSessions = () => call("list_agent_sessions");
export const stopAgentSession = (id: number) => call("stop_agent_session", { id });
export const removeAgentWorktree = (id: number, confirmed: boolean) => call("remove_agent_worktree", { id, confirmed });

export async function openTerminal(path: string, size: TerminalSize, onMessage: (message: ArrayBuffer | TerminalEvent) => void): Promise<number> {
  if (!window.__TAURI__) throw new Error(OUTSIDE_DESK);
  const output = new window.__TAURI__.core.Channel();
  output.onmessage = onMessage;
  return call("open_terminal", { path, ...size, output });
}

export function toFailure(reason: unknown): Failure {
  if (typeof reason === "object" && reason !== null && "error" in reason && "meta" in reason) return reason as Failure;
  const message = reason instanceof Error ? reason.message : String(reason);
  return { error: { code: "internal", message, hint: null, causes: [] }, meta: { request_id: "" } };
}
