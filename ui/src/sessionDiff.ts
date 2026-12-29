import type { AgentHookStatus, AgentSession, ChangedFile, OmittedFile, SessionDiff, WorktreeChoice } from "./core";
import { isLoadable } from "./omitted.ts";
import { labels, t } from "./language.ts";
import { sessionNumber } from "./format.ts";

type Session = Pick<AgentSession, "id" | "name" | "worktree" | "codex_stdio" | "session_diff"> & Partial<Pick<AgentSession, "family">>;
type Tree = Pick<WorktreeChoice, "id" | "path" | "repository_root" | "branch"> & Partial<Pick<WorktreeChoice, "kind">>;

export interface DiffSource {
  id: number;
  name: string;
  worktree: string;
  branch: string;
  path: string;
  peers: Peer[];
  isTracked: boolean;
}

export type Peer = Pick<AgentSession, "id" | "name"> & Partial<Pick<AgentSession, "family">> & { isTracked?: boolean };

const isTracked = (session: Session) => session.session_diff ?? session.codex_stdio ?? false;

export function diffSources(id: number, selected: string, sessions: Session[], trees: Tree[]) {
  const current = trees.find((tree) => tree.id === selected);
  if (!current) return;
  const allowed = new Map(trees.filter((tree) => tree.kind !== "folder" && (tree === current || (!!current.repository_root && tree.repository_root === current.repository_root)) && tree.id !== null).map((tree) => [tree.path, tree]));
  const sources: DiffSource[] = [];
  for (const session of sessions) {
    const tree = allowed.get(session.worktree);
    if (!tree || tree.id === null) continue;
    sources.push({ id: session.id, name: session.name, worktree: tree.id, path: tree.path, branch: tree.branch ?? tree.path,
      isTracked: isTracked(session),
      peers: sessions.filter(({ worktree }) => worktree === tree.path).map((peer) => ({ id: peer.id, name: peer.name, family: peer.family, isTracked: isTracked(peer) })) });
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
  changed_at?: number;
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

const nameOf = (id: number, peers: Peer[]) => [peers.find((peer) => peer.id === id)?.name, sessionNumber(id)].filter(Boolean).join(" ");

export function guessOf(row: SessionRow, { peers, isTracked }: Pick<DiffSource, "peers" | "isTracked">) {
  if (row.verified) return row.verified.outside > 0 ? t("countMoreChangedLinesOutsideThe", { count: row.verified.outside }) : undefined;
  if (peers.length < 2 && isTracked) return;
  return t("guessedFromEditTimesSessions", { sessions: row.sessions.map((id) => nameOf(id, peers)).join(", ") });
}

export function splitGuesses(rows: SessionRow[], source: Pick<DiffSource, "peers" | "isTracked">) {
  const isGuess = (row: SessionRow) => !row.verified && guessOf(row, source) !== undefined;
  return { own: rows.filter((row) => !isGuess(row)), guessed: rows.filter(isGuess) };
}

export type Tracking = "install" | "new_session" | "error" | "unsupported";

const TRACKING: Record<AgentHookStatus["status"], Tracking> = { missing: "install", installed: "new_session", error: "error" };

export function trackingOf({ id, peers, isTracked }: Pick<DiffSource, "id" | "peers" | "isTracked">, hooks: AgentHookStatus[] | undefined): Tracking | undefined {
  if (isTracked) return;
  if (peers.find((peer) => peer.id === id)?.family !== "claude") return "unsupported";
  const status = hooks?.find(({ agent }) => agent === "claude")?.status;
  return status && TRACKING[status];
}

export function sharedWith(id: number, row: SessionRow, peers: Peer[]) {
  const others = row.verified ? row.verified.others : row.sessions;
  return others.filter((other) => other !== id && peers.some((peer) => peer.id === other)).map((other) => ({ id: other, name: nameOf(other, peers) }));
}

const MISSED_REASONS: Record<string, string> = labels({
  Unsupported: "notLfTextEndingWithA",
  Sensitive: "someLinesMayContainSecrets",
  Path: "outsideTheWorktreeInsideGitOr",
  Limit: "overTheLimit",
  Unverified: "anotherSessionIsEditingTheSame",
  Incomplete: "noSnapshotFromBeforeTheEdit",
  Patch: "theEditDoesNotMatchThe",
});

export const missedText = ({ missed, missed_total }: Pick<SessionDiff, "missed" | "missed_total">) =>
  [...missed.map(({ path, reason }) => path + ": " + (MISSED_REASONS[reason] ?? t("cannotBeVerified"))),
    ...(missed_total > missed.length ? [t("countMore", { count: missed_total - missed.length })] : [])].join("\n");

export const seenMark = ({ status, changed_at, verified }: SessionRow) =>
  JSON.stringify(verified ? [status, verified.added, verified.removed, verified.added_total, verified.removed_total, verified.outside] : [status, changed_at]);

export const rowKey = (path: string, branch?: string) => JSON.stringify([branch ?? null, path]);

export function detailStatus(listed: ChangedFile["status"], compared?: ChangedFile["status"]) {
  const status = compared ?? listed;
  return { status, changed: status !== listed };
}

type FileLines = { path: string; hunks: { lines: { kind: string }[] }[] };

export interface Counts {
  added: number;
  removed: number;
}

export const unreadable = (row: SessionRow, file?: OmittedFile) => !row.verified && !!file && !isLoadable(file);

export function lineCounts(rows: SessionRow[], files: FileLines[], omitted: OmittedFile[] = []) {
  const hidden = new Map(omitted.map((file) => [file.path, file]));
  const byPath = new Map(files.map((file) => [file.path, file.hunks.flatMap((hunk) => hunk.lines)]));
  const countsOf = ({ path, verified }: SessionRow): Counts | undefined => {
    if (verified) return verified.problem && verified.problem !== "Limit" ? undefined : { added: verified.added_total, removed: verified.removed_total };
    const skipped = hidden.get(path);
    if (skipped) return skipped.added === null || skipped.removed === null ? undefined : { added: skipped.added, removed: skipped.removed };
    const lines = byPath.get(path);
    return lines && { added: lines.filter(({ kind }) => kind === "+").length, removed: lines.filter(({ kind }) => kind === "-").length };
  };
  return new Map(rows.filter((row) => !unreadable(row, hidden.get(row.path))).map((row) => [row.path, countsOf(row)]));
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

export function watchVisibleDiff<T>(visible: () => boolean, read: () => Promise<T>, receive: (value: T) => void, fail: (error: unknown) => void, restAfter: (spent: number) => number = () => 3000) {
  let cancelled = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const poll = async () => {
    const asked = Date.now();
    if (visible()) {
      try {
        const value = await read();
        if (!cancelled) receive(value);
      } catch (error) {
        if (!cancelled) fail(error);
      }
    }
    if (!cancelled) timer = setTimeout(poll, restAfter(Date.now() - asked));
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

export function shareInTick<T>(load: (worktree: string) => Promise<T>) {
  const asked = new Map<string, Promise<T>>();
  return (worktree: string) => {
    const existing = asked.get(worktree);
    if (existing) return existing;
    const request = load(worktree);
    asked.set(worktree, request);
    setTimeout(() => asked.delete(worktree));
    return request;
  };
}

export const seenKey = ({ id, path }: Pick<DiffSource, "id" | "path">, key: string) => JSON.stringify([path, id, key]);
export const isRowSeen = (seen: Record<string, string | undefined>, source: Pick<DiffSource, "id" | "path">, key: string, row: SessionRow) => seen[seenKey(source, key)] === seenMark(row);
