import type { Branches, GitAction, PushTarget, UnrestoredFile } from "./core";
import { count } from "./format.ts";
import { labels, t } from "./language.ts";

export type BranchPurpose = "switch" | "merge" | "rebase" | "delete";

export interface BranchOption {
  key: string;
  label: string;
  isNew?: boolean;
  isRemote?: boolean;
  heldBy?: string;
  commit?: string;
  action: GitAction;
}

const localNameOf = (remote: string) => remote.slice(remote.indexOf("/") + 1);
const matches = (name: string, query: string) => query.toLowerCase().split(/\s+/).every((part) => name.toLowerCase().includes(part));

export function branchOptions({ local, remote }: Branches, current: string | null, purpose: BranchPurpose, text: string): BranchOption[] {
  const query = text.trim();
  const names = new Set(local.map(({ name }) => name));
  const actionOf = (branch: string, commit: string): GitAction => {
    if (purpose === "rebase") return { kind: "rebase", onto: branch, commit };
    if (purpose === "merge") return { kind: "merge", branch, commit };
    return purpose === "delete" ? { kind: "delete_branch", branch, commit, loses_commits: false } : { kind: "switch", branch };
  };
  const shownCommit = (commit: string) => (purpose === "switch" ? undefined : commit);
  const here = local.filter(({ name }) => name !== current && matches(name, query))
    .map(({ name, commit, worktree }): BranchOption => ({ key: name, label: name, heldBy: purpose === "switch" || purpose === "delete" ? worktree ?? undefined : undefined, commit: shownCommit(commit), action: actionOf(name, commit) }));
  const far = remote.filter(({ name }) => purpose !== "delete" && matches(name, query) && (purpose !== "switch" || !names.has(localNameOf(name))))
    .map(({ name, commit }): BranchOption => ({ key: `remote:${name}`, label: name, isRemote: true, commit: shownCommit(commit), action: purpose === "switch" ? { kind: "create_branch", name: localNameOf(name), from: name } : actionOf(name, commit) }));
  const isNew = purpose === "switch" && query !== "" && !/\s/.test(query) && !names.has(query);
  return [...here, ...far, ...(isNew ? [{ key: "new:", label: query, isNew: true, action: { kind: "create_branch", name: query, from: null } } satisfies BranchOption] : [])];
}

export const moreText = (action: GitAction, commits: number) =>
  action.kind === "merge" || action.kind === "rebase" ? t("newerCommitsNotTaken", { branch: action.kind === "merge" ? action.branch : action.onto, count: count(commits) }) : t("pulledButNotPushed", { count: count(commits) });

export const remotePlace = (address: string) =>
  address.replace(/^[a-z+]+:\/\//, "").replace(/^[^@/\s]+@/, "").replace(/^([^/:]+):(?!\d+\/)/, "$1/").replace(/\.git$/, "");

export const pushPlace = ({ addresses }: PushTarget) => addresses.map(remotePlace).join(", ");
export const outgoingCount = ({ outgoing }: Pick<Branches, "outgoing">) => (outgoing ? outgoing.commits.length + outgoing.omitted : 0);

export function sendTo(kind: "push" | "sync", known: Pick<Branches, "push_target" | "outgoing"> | undefined, made?: { branch: string; commit: string }): GitAction | undefined {
  const shown = made ?? known?.outgoing;
  if (!known?.push_target || !shown) return;
  return { kind, branch: shown.branch, commit: shown.commit, to: known.push_target.addresses };
}

export interface Restore {
  label: string;
  action: GitAction;
}

export type Undoable = { id: number; paths: string[]; isResolve?: boolean } | Restore;

export function afterUndo(undoables: Undoable[], left: UnrestoredFile[]): { undoables: Undoable[]; notice?: string } {
  const last = undoables.at(-1);
  const others = undoables.slice(0, -1);
  if (!last || !("id" in last) || left.length === 0) return { undoables: others };
  const restored = last.paths.length - left.length;
  const reasons = left.map(({ reason }) => reason).join("; ");
  return {
    undoables: [{ ...last, paths: left.map(({ path }) => path) }, ...others],
    notice: restored > 0 ? t("restoredFilesButReasons", { files: t("countFiles", { count: count(restored) }), reasons }) : reasons,
  };
}

export const stashName = (message: string) => message.replace(/^(WIP on|On) [^:]+: /, "");

export function restoreOf(action: GitAction, { local, stashes }: Branches): Restore | undefined {
  if (action.kind === "delete_branch") {
    const upstream = local.find(({ name }) => name === action.branch)?.upstream ?? null;
    return { label: t("branchBranch", { branch: action.branch }), action: { kind: "restore_branch", branch: action.branch, commit: action.commit, upstream } };
  }
  const stash = action.kind === "drop_stash" && stashes.find(({ commit }) => commit === action.commit);
  return stash ? { label: `stash ${stashName(stash.message)}`, action: { kind: "restore_stash", commit: stash.commit, message: stash.message } } : undefined;
}

const DOING: Record<GitAction["kind"], string> = labels({
  switch: "switchingBranch", create_branch: "creatingBranch", merge: "merging", rebase: "rebasing", cherry_pick: "cherryPicking", revert: "reverting", continue: "continuing", skip: "skipping", abort: "aborting",
  stash: "stashing", unstash: "poppingStash", fetch: "fetching", pull: "pulling", push: "pushing", sync: "syncing",
  delete_branch: "deletingBranch", restore_branch: "restoringBranch", drop_stash: "droppingStash", restore_stash: "restoringStash",
});
export const doingLabel = ({ kind }: GitAction) => DOING[kind];
