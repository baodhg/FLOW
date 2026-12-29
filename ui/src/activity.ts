import type { AgentSession, BranchStatus, ChangedFile } from "./core";
import type { ErrorBody } from "./kit";
import { t } from "./language.ts";

export const isActive = ({ state }: AgentSession): boolean => state === "setup" || takesInput({ state });
export const takesInput = ({ state }: Pick<AgentSession, "state">): boolean => state === "running" || state === "waiting" || state === "done" || state === "interrupted";

const GROUPS: { state: AgentSession["state"]; title: string }[] = [
  { state: "waiting", get title() { return t("waiting"); } },
  { state: "failed", get title() { return t("error"); } },
  { state: "setup", get title() { return t("settingUp"); } },
  { state: "running", get title() { return t("running"); } },
  { state: "interrupted", get title() { return t("turnInterrupted"); } },
  { state: "done", get title() { return t("turnFinished"); } },
  { state: "stopped", get title() { return t("stopped"); } },
  { state: "exited", get title() { return t("done"); } },
];

export interface StateGroup<T> {
  state: AgentSession["state"];
  title: string;
  sessions: T[];
}

export interface TreeActivity {
  files: ChangedFile[];
  omitted: number;
  isShared: boolean;
  error: ErrorBody | null;
}

export interface LooseFiles {
  worktree: string;
  files: ChangedFile[];
  omitted: number;
}

export const groupByState = <T extends AgentSession>(sessions: T[]): StateGroup<T>[] =>
  GROUPS.map((group) => ({ ...group, sessions: sessions.filter(({ state }) => state === group.state) })).filter((group) => group.sessions.length > 0);

export const needsAttention = (sessions: AgentSession[]): boolean => sessions.some(({ state }) => state === "waiting" || state === "failed");

const sessionsIn = (worktree: string, sessions: AgentSession[]) => sessions.filter((session) => session.worktree === worktree).length;

export function treeActivity(session: AgentSession, sessions: AgentSession[], branches: BranchStatus[]): TreeActivity {
  const status = branches.find(({ worktree }) => worktree === session.worktree);
  const isShared = sessionsIn(session.worktree, sessions) > 1;
  return {
    files: status?.files.filter((file) => file.sessions.includes(session.id)) ?? [],
    omitted: isShared ? 0 : (status?.files_omitted ?? 0),
    isShared,
    error: status?.files_error ?? null,
  };
}

export const unassigned = (sessions: AgentSession[], branches: BranchStatus[]): LooseFiles[] =>
  branches
    .map(({ worktree, files, files_omitted }) => ({
      worktree,
      files: files.filter((file) => file.sessions.length === 0),
      omitted: sessionsIn(worktree, sessions) === 1 ? 0 : files_omitted,
    }))
    .filter(({ files, omitted }) => files.length + omitted > 0);

export const problemOf = ({ message, causes }: ErrorBody): string => causes.at(-1) ?? message;
