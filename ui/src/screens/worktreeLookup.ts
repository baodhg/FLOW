import type { BranchStatus, WorktreeChoice } from "../core";
import { branchName } from "./ReviewContext";
import { worktreeId } from "./worktrees";

export const ROOT = ".";

interface LookupInput {
  root: string | undefined;
  name: string | undefined;
  choices: WorktreeChoice[];
  branches: BranchStatus[];
}

export function worktreeLookup({ root, name, choices, branches }: LookupInput) {
  const find = (worktree: string | undefined) => choices.find(({ id }) => id !== null && id === worktree);
  const idAt = (path: string) => choices.find((item) => item.id !== null && item.path === path)?.id ?? worktreeId(root ?? "", path);
  return {
    choices,
    find,
    idAt,
    idOf: (session: { worktree: string }) => idAt(session.worktree),
    isFolder: (worktree: string | undefined) => find(worktree)?.kind === "folder",
    statusOf: (worktree: string | undefined) => {
      const path = find(worktree)?.path;
      return branches.find((status) => status.worktree === path);
    },
    branchOf: (worktree: string) => {
      const found = find(worktree);
      return found ? branchName(found) : worktree === ROOT ? (name ?? "") : worktree.split("/").at(-1)!;
    },
    branchHere: (session: { worktree: string; branch: string }) => choices.find(({ path }) => path === session.worktree)?.branch ?? session.branch,
  };
}

export type WorktreeLookup = ReturnType<typeof worktreeLookup>;
