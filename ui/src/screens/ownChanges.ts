import { readFileDiff, readSessionDiff } from "../core";
import type { DiffReport } from "../core";
import { ownPicks } from "../localChanges";
import type { AuthoredPath } from "../localChanges";
import { isLoadable, withLoaded } from "../omitted";
import type { DiffSource } from "../sessionDiff";
import { toReviewFile } from "./reviewFile";

async function authoredBy(id: number, worktree: string): Promise<AuthoredPath[]> {
  const { files } = await readSessionDiff(id, worktree);
  return files.map(({ path, added, removed, added_total, removed_total, problem }) => ({ id, path, added, removed, isPartial: problem !== null || added.length < added_total || removed.length < removed_total }));
}

async function withAuthored(worktree: string, report: DiffReport, paths: string[]) {
  const wanted = report.omitted.filter((item) => isLoadable(item) && paths.includes(item.path));
  const reads = await Promise.all(wanted.map(async ({ path }) => [path, (await readFileDiff(worktree, path, { kind: "staged" }, { kind: "worktree" })).data] as const));
  return withLoaded(report, new Map(reads));
}

export async function ownChanges({ id, worktree, peers }: DiffSource, unstaged: DiffReport, guessed: string[] = []) {
  const others = peers.filter((peer) => peer.isTracked && peer.id !== id);
  const authored = (await Promise.all([id, ...others.map((peer) => peer.id)].map((peer) => authoredBy(peer, worktree)))).flat();
  const own = authored.filter((entry) => entry.id === id).map(({ path }) => path);
  const { files, omitted } = await withAuthored(worktree, unstaged, own);
  return ownPicks(id, files.map((file) => toReviewFile(file)), authored, guessed, omitted.map(({ path }) => path));
}
