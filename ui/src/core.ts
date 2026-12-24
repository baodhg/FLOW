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

interface Commands {
  current_folder: { input: undefined; output: OpenedFolder | null };
  choose_folder: { input: undefined; output: OpenedFolder | null };
  search: { input: { query: string; limit: number; cursor: string | null }; output: Success<Hit[]> };
  read_file: { input: { path: string }; output: Success<OpenedFile> };
  resources: { input: undefined; output: Resources };
  resource_apps: { input: { metric: Metric }; output: AppList };
  close_resources: { input: undefined; output: null };
}

declare global {
  interface Window {
    __TAURI__?: { core: { invoke: (command: string, input?: object) => Promise<unknown> } };
  }
}

async function call<Name extends keyof Commands>(name: Name, input?: Commands[Name]["input"]): Promise<Commands[Name]["output"]> {
  if (!window.__TAURI__) throw new Error("the page is not running inside FLOW Desk");
  return (await window.__TAURI__.core.invoke(name, input)) as Commands[Name]["output"];
}

export const currentFolder = () => call("current_folder");
export const chooseFolder = () => call("choose_folder");
export const search = (query: string, limit: number, cursor: string | null) => call("search", { query, limit, cursor });
export const readFile = (path: string) => call("read_file", { path });
export const readResources = () => call("resources");
export const readResourceApps = (metric: Metric) => call("resource_apps", { metric });
export const closeResources = () => call("close_resources");

export function toFailure(reason: unknown): Failure {
  if (typeof reason === "object" && reason !== null && "error" in reason && "meta" in reason) return reason as Failure;
  const message = reason instanceof Error ? reason.message : String(reason);
  return { error: { code: "internal", message, hint: null, causes: [] }, meta: { request_id: "" } };
}
