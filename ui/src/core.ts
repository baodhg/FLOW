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
  terminal_folders: { input: undefined; output: Success<TerminalFolders> };
  open_terminal: { input: TerminalSize & { path: string; output: OutputChannel }; output: number };
  write_terminal: { input: { id: number; input: string }; output: null };
  resize_terminal: { input: TerminalSize & { id: number }; output: null };
  acknowledge_terminal: { input: { id: number; bytes: number }; output: null };
  close_terminal: { input: { id: number }; output: null };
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

export const terminalFolders = () => call("terminal_folders");
export const writeTerminal = (id: number, input: string) => call("write_terminal", { id, input });
export const resizeTerminal = (id: number, size: TerminalSize) => call("resize_terminal", { id, ...size });
export const acknowledgeTerminal = (id: number, bytes: number) => call("acknowledge_terminal", { id, bytes });
export const closeTerminal = (id: number) => call("close_terminal", { id });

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
