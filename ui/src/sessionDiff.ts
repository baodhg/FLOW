import type { AgentSession, ChangedFile, SessionDiff, WorktreeChoice } from "./core";

type Session = Pick<AgentSession, "id" | "name" | "worktree" | "codex_stdio">;
type Tree = Pick<WorktreeChoice, "id" | "path" | "repository_root" | "branch">;

export interface DiffSource {
  id: number;
  name: string;
  worktree: string;
  branch: string;
  path: string;
}

export function diffSources(id: number, selected: string, sessions: Session[], trees: Tree[]) {
  const current = trees.find((tree) => tree.id === selected);
  if (!current) return;
  const allowed = new Map(trees.filter((tree) => (tree === current || (!!current.repository_root && tree.repository_root === current.repository_root)) && tree.id !== null).map((tree) => [tree.path, tree]));
  const sources: DiffSource[] = [];
  for (const session of sessions) {
    const tree = allowed.get(session.worktree);
    if (!session.codex_stdio || !tree || tree.id === null) continue;
    sources.push({ id: session.id, name: session.name, worktree: tree.id, path: tree.path, branch: tree.branch ?? tree.path });
  }
  const active = sources.find((source) => source.id === id && source.worktree === selected);
  if (active) return { active, others: sources.filter((source) => source.id !== id) };
}

export function toggleSource(ids: number[], id: number) {
  return ids.includes(id) ? ids.filter((value) => value !== id) : [...ids, id];
}

export interface SessionRow {
  path: string;
  status: ChangedFile["status"];
  sessions: number[];
  verified?: SessionDiff["files"][number];
}

export function sessionRows(id: number, files: SessionDiff["files"], changes: ChangedFile[]) {
  const git = new Map(changes.map((file) => [file.path, file]));
  const rows: SessionRow[] = files.map((file) => {
    const entry = git.get(file.path);
    git.delete(file.path);
    return { path: file.path, status: entry?.status ?? "modified", sessions: entry?.sessions ?? [], verified: file };
  });
  for (const file of git.values()) {
    if (file.sessions.includes(id)) rows.push(file);
  }
  return rows;
}

export function detailStatus(listed: ChangedFile["status"], compared?: ChangedFile["status"]) {
  const status = compared ?? listed;
  return { status, changed: status !== listed };
}

export function fileTotals(rows: SessionRow[]) {
  const counts = new Map<SessionRow["status"], number>();
  for (const { status } of rows) counts.set(status, (counts.get(status) ?? 0) + 1);
  const order = ["added", "modified", "deleted", "renamed", "untracked"] as const;
  return order.filter((status) => counts.has(status)).map((status) => [status, counts.get(status)!] as const);
}
