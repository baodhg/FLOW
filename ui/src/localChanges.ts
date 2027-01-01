import type { ChangePick, DiffFile, DiffReport, LocalChanges, OmittedFile } from "./core";
import { authorsOf } from "./diffAuthors.ts";
import type { AuthoredFile } from "./diffAuthors";
import type { FileMenuInput } from "./contextMenus";
import { isSubmodule } from "./diffKinds.ts";
import type { DiffRow } from "./kit/diffRows";
import { t } from "./language.ts";

export type ChangeSide = "staged" | "unstaged";

export interface ChangeEntry {
  key: string;
  side: ChangeSide;
  path: string;
  file?: DiffFile;
  omitted?: OmittedFile;
  seen?: string;
}

export const entryKey = (side: ChangeSide, path: string) => JSON.stringify([side, path]);

export function entriesOf(side: ChangeSide, { files, omitted }: DiffReport, stamps: LocalChanges["stamps"] = {}): ChangeEntry[] {
  const entries: ChangeEntry[] = [
    ...files.map((file) => ({ key: entryKey(side, file.path), side, path: file.path, file, seen: stamps[file.path] })),
    ...omitted.map((item) => ({ key: entryKey(side, item.path), side, path: item.path, omitted: item, seen: stamps[item.path] })),
  ];
  return entries.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
}

export const isSecret = ({ omitted }: ChangeEntry) => omitted?.reason === "sensitive_path";
export const isUntracked = ({ file, omitted }: ChangeEntry) => (file ?? omitted)?.status === "untracked";
export const canIgnore = (entry: ChangeEntry) => entry.path !== ".gitignore" && (isUntracked(entry) || (isSecret(entry) && entry.omitted?.status !== "deleted"));
export const wholePick = ({ path, file, seen }: ChangeEntry): ChangePick => ({ path, old_path: file?.old_path ?? null, seen: seen ?? null, lines: null });

const statusOf = ({ file, omitted }: ChangeEntry) => (file ?? omitted)?.status ?? undefined;
export const canDiscard = (entry: ChangeEntry) => entry.side === "unstaged" && !entry.file?.old_path && !isSubmodule(entry.file);

interface MenuSource {
  path: string;
  status?: DiffFile["status"];
  hidden?: OmittedFile;
  owner?: string;
  hasNoOwnLines?: boolean;
}

export function menuInputOf(entries: ChangeEntry[], { path, status, hidden, owner, hasNoOwnLines }: MenuSource): FileMenuInput {
  const unstaged = entries.find((entry) => entry.side === "unstaged" && entry.path === path);
  const staged = entries.find((entry) => entry.side === "staged" && entry.path === path);
  const known = [unstaged, staged].filter((entry) => entry !== undefined);
  const omitted = hidden ?? known.find((entry) => entry.omitted)?.omitted;
  const states = known.map(statusOf);
  const isNew = states.includes("untracked") || states.includes("added");
  const isDeleted = (unstaged ? statusOf(unstaged) : (staged && statusOf(staged)) ?? status) === "deleted";
  return {
    canStage: unstaged !== undefined && !hasNoOwnLines,
    canUnstage: staged !== undefined,
    canDiscard: unstaged !== undefined && !hasNoOwnLines && canDiscard(unstaged),
    canIgnore: known.some(canIgnore),
    isDeleted,
    isHidden: omitted !== undefined,
    isSecret: omitted?.reason === "sensitive_path",
    headPath: isNew ? undefined : (staged?.file?.old_path ?? unstaged?.file?.old_path ?? path),
    owner,
  };
}

export function linesPick(path: string, rows: DiffRow[], includes: (index: number) => boolean): ChangePick | undefined {
  const lines: NonNullable<ChangePick["lines"]> = { removed: [], added: [] };
  rows.forEach(({ kind, oldNumber, newNumber, text }, index) => {
    if (kind === "context" || text === null || !includes(index)) return;
    lines[kind].push([(kind === "added" ? newNumber : oldNumber)!, text]);
  });
  return lines.removed.length + lines.added.length > 0 ? { path, old_path: null, seen: null, lines } : undefined;
}

export interface AuthoredPath extends AuthoredFile {
  path: string;
  isPartial: boolean;
}

export function ownPicks(id: number, files: { file: DiffFile; rows: DiffRow[] }[], authored: AuthoredPath[], stamps: LocalChanges["stamps"], guessed: string[] = [], unread: string[] = []) {
  const picks: ChangePick[] = [];
  const left = unread.filter((path) => guessed.includes(path) || authored.some((entry) => entry.id === id && entry.path === path));
  for (const { file, rows } of files) {
    const known = authored.filter(({ path }) => path === file.path);
    const own = known.find((entry) => entry.id === id);
    if (!own) {
      if (guessed.includes(file.path)) left.push(file.path);
      continue;
    }
    const { owners } = authorsOf(rows, known);
    const pick = linesPick(file.path, rows, (index) => owners.get(index) === id);
    const changed = rows.filter(({ kind }) => kind !== "context").length;
    const isWholeNew = (file.status === "untracked" || file.status === "added") && pick?.lines?.added.length === changed;
    if (pick) picks.push(isWholeNew ? { ...pick, seen: stamps[file.path] ?? null, lines: null } : pick);
    if (own.isPartial || rows.some(({ text }) => text === null)) left.push(file.path);
  }
  return { picks, left };
}

interface ReadFile {
  file: DiffFile;
  rows: DiffRow[];
}

const onDisk = (line: number, rows: DiffRow[]) => {
  const gone = rows.filter(({ kind, oldNumber }) => kind === "removed" && oldNumber! < line).length;
  let place = line - gone;
  for (const { kind, newNumber } of rows) if (kind === "added" && newNumber! <= place) place += 1;
  return place;
};

export function foreignStaged(id: number, staged: ReadFile[], unstaged: ReadFile[], authored: AuthoredPath[], unread: string[] = []): string[] {
  const foreign = staged.filter(({ file, rows }) => {
    const later = unstaged.find((entry) => entry.file.path === file.path)?.rows ?? [];
    const shifted = rows.map((row) => (row.kind === "added" ? { ...row, newNumber: onDisk(row.newNumber!, later) } : row));
    const { owners } = authorsOf(shifted, authored.filter(({ path }) => path === file.path));
    return shifted.some(({ kind }, index) => kind !== "context" && owners.get(index) !== id);
  });
  return [...foreign.map(({ file }) => file.path), ...unread];
}

export function commitBlocker({ staged, staged_revision, conflicts, is_settled }: LocalChanges, message: string, isOwn = false): string | undefined {
  if (conflicts.length > 0) return t("filesStillInConflict");
  if (is_settled === false && staged_revision === null) return t("filesStillChanging");
  if (staged_revision === null || (!isOwn && staged.files.length + staged.omitted.length === 0)) return t("noStagedFiles");
  if (!message.trim()) return t("noCommitMessage");
}

export function continueBlocker({ staged, conflicts, pending }: Pick<LocalChanges, "staged" | "conflicts" | "pending">): { reason: string; isEmpty: boolean } | undefined {
  if (conflicts.length > 0) return { reason: t("filesStillInConflict"), isEmpty: false };
  const isEmpty = (pending === "cherry_pick" || pending === "revert") && !staged.truncated && staged.files.length + staged.omitted.length === 0;
  return isEmpty ? { reason: t("nothingToCommitUseSkip"), isEmpty } : undefined;
}

export type CommitNext = "push" | "sync" | "pull_request";
export interface CommitPlan {
  amend?: boolean;
  next?: CommitNext;
}

export interface CommitChoice {
  id: "amend" | CommitNext;
  label: string;
  blocker?: string;
}

const amendBlocker = ({ staged, conflicts, head, pending, is_pushed, is_settled, staged_revision }: LocalChanges, message: string, isOwn: boolean) => {
  if (conflicts.length > 0) return t("filesStillInConflict");
  if (is_settled === false && staged_revision === null) return t("filesStillChanging");
  if (pending) return t("mergeOrRebaseInProgress");
  if (head === null) return t("branchHasNoCommits");
  if (is_pushed) return t("lastCommitIsPushed");
  if (!isOwn && !message.trim() && staged.files.length + staged.omitted.length === 0) return t("nothingToAmend");
};

export function commitChoices(data: LocalChanges, message: string, isOwn: boolean, place: string | undefined): CommitChoice[] {
  const remote = commitBlocker(data, message, isOwn) ?? (data.pending ? t("mergeOrRebaseInProgress") : place === undefined ? t("repoHasNoRemote") : data.branch === null ? "detached HEAD" : undefined);
  return [
    { id: "amend", label: "Commit (Amend)", blocker: amendBlocker(data, message, isOwn) },
    { id: "push", label: `Commit & Push${place ? ` → ${place}` : ""}`, blocker: remote },
    { id: "sync", label: `Commit & Sync${place ? ` ↔ ${place}` : ""}`, blocker: remote ?? (data.upstream === null ? t("noUpstream") : undefined) },
    { id: "pull_request", label: t("commitAndCreatePr"), blocker: remote },
  ];
}

export function nearestKey(entries: ChangeEntry[], side: ChangeSide, at: number): string | undefined {
  const same = entries.filter((entry) => entry.side === side);
  return (same[Math.min(at, same.length - 1)] ?? entries[0])?.key;
}
