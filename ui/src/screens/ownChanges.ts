import { readFileDiff, readSessionDiff } from "../core";
import type { DiffReport, FileVersion, LocalChanges } from "../core";
import { foreignStaged, ownPicks } from "../localChanges";
import type { AuthoredPath } from "../localChanges";
import { isLoadable, withLoaded } from "../omitted";
import type { DiffSource } from "../sessionDiff";
import { toReviewFile } from "./reviewFile";

async function authoredBy(id: number, worktree: string): Promise<AuthoredPath[]> {
  const { files } = await readSessionDiff(id, worktree);
  return files.map(({ path, added, removed, added_total, removed_total, problem }) => ({ id, path, added, removed, isPartial: problem !== null || added.length < added_total || removed.length < removed_total }));
}

async function readSide(worktree: string, report: DiffReport, paths: string[], before: FileVersion, after: FileVersion) {
  const wanted = report.omitted.filter((item) => isLoadable(item) && paths.includes(item.path));
  const reads = await Promise.all(wanted.map(async ({ path }) => [path, (await readFileDiff(worktree, path, before, after)).data] as const));
  const { files, omitted } = withLoaded(report, new Map(reads));
  return { files: files.map((file) => toReviewFile(file)), unread: omitted.map(({ path }) => path) };
}

export async function ownChanges({ id, worktree, peers }: DiffSource, { staged, unstaged, stamps, head }: Pick<LocalChanges, "staged" | "unstaged" | "stamps" | "head">, guessed: string[] = []) {
  const others = peers.filter((peer) => peer.isTracked && peer.id !== id);
  const authored = (await Promise.all([id, ...others.map((peer) => peer.id)].map((peer) => authoredBy(peer, worktree)))).flat();
  const own = authored.filter((entry) => entry.id === id).map(({ path }) => path);
  const [index, disk] = await Promise.all([
    readSide(worktree, staged, head === null ? [] : own, { kind: "commit", commit: head ?? "" }, { kind: "staged" }),
    readSide(worktree, unstaged, own, { kind: "staged" }, { kind: "worktree" }),
  ]);
  return { ...ownPicks(id, disk.files, authored, stamps, guessed, disk.unread), foreign: foreignStaged(id, index.files, disk.files, authored, index.unread) };
}
