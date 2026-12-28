import type { AgentSession, ChangedFile, SessionDiff, WorktreeChoice } from "./core";

type Session = Pick<AgentSession, "id" | "name" | "worktree" | "codex_stdio" | "session_diff">;
type Tree = Pick<WorktreeChoice, "id" | "path" | "repository_root" | "branch">;

export interface DiffSource {
  id: number;
  name: string;
  worktree: string;
  branch: string;
  path: string;
  peers: Peer[];
}

type Peer = Pick<AgentSession, "id" | "name">;

export function diffSources(id: number, selected: string, sessions: Session[], trees: Tree[]) {
  const current = trees.find((tree) => tree.id === selected);
  if (!current) return;
  const allowed = new Map(trees.filter((tree) => (tree === current || (!!current.repository_root && tree.repository_root === current.repository_root)) && tree.id !== null).map((tree) => [tree.path, tree]));
  const sources: DiffSource[] = [];
  for (const session of sessions) {
    const tree = allowed.get(session.worktree);
    if (!(session.session_diff ?? session.codex_stdio) || !tree || tree.id === null) continue;
    sources.push({ id: session.id, name: session.name, worktree: tree.id, path: tree.path, branch: tree.branch ?? tree.path,
      peers: sessions.filter(({ worktree }) => worktree === tree.path).map(({ id, name }) => ({ id, name })) });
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
    return { path: file.path, status: file.status ?? entry?.status ?? "modified", sessions: entry?.sessions ?? [], verified: file };
  });
  for (const file of git.values()) {
    if (file.sessions.includes(id)) rows.push(file);
  }
  return rows.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
}

export function guessOf(row: SessionRow, peers: Peer[]) {
  if (row.verified || peers.length < 2) return;
  const names = row.sessions.map((id) => [peers.find((peer) => peer.id === id)?.name, "#" + id].filter(Boolean).join(" "));
  return "Ước đoán theo giờ sửa · " + names.join(", ");
}

export function detailStatus(listed: ChangedFile["status"], compared?: ChangedFile["status"]) {
  const status = compared ?? listed;
  return { status, changed: status !== listed };
}

type FileLines = { path: string; hunks: { lines: { kind: string }[] }[] };

export interface Counts {
  added: number;
  removed: number;
}

export function lineCounts(rows: SessionRow[], files: FileLines[]) {
  const byPath = new Map(files.map((file) => [file.path, file.hunks.flatMap((hunk) => hunk.lines)]));
  const countsOf = ({ path, verified }: SessionRow): Counts | undefined => {
    if (verified) return verified.problem ? undefined : { added: verified.added.length, removed: verified.removed.length };
    const lines = byPath.get(path);
    return lines && { added: lines.filter(({ kind }) => kind === "+").length, removed: lines.filter(({ kind }) => kind === "-").length };
  };
  return new Map(rows.map((row) => [row.path, countsOf(row)]));
}

export function sumCounts(counts: Map<string, Counts | undefined>): Counts | undefined {
  const total = { added: 0, removed: 0 };
  for (const item of counts.values()) {
    if (!item) return;
    total.added += item.added;
    total.removed += item.removed;
  }
  return total;
}

export function watchVisibleDiff<T>(visible: () => boolean, read: () => Promise<T>, receive: (value: T) => void, fail: (error: unknown) => void) {
  let cancelled = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const poll = async () => {
    if (visible()) {
      try {
        const value = await read();
        if (!cancelled) receive(value);
      } catch (error) {
        if (!cancelled) fail(error);
      }
    }
    if (!cancelled) timer = setTimeout(poll, 3000);
  };
  void poll();
  return () => { cancelled = true; clearTimeout(timer); };
}

export function shareDiffReads<T>(load: (worktree: string) => Promise<T>) {
  const pending = new Map<string, Promise<T>>();
  return (worktree: string, revision: string) => {
    const key = JSON.stringify([worktree, revision]);
    const existing = pending.get(key);
    if (existing) return existing;
    const request = load(worktree).finally(() => pending.delete(key));
    pending.set(key, request);
    return request;
  };
}
