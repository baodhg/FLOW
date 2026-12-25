import type { BranchStatus, WorktreeChoice } from "../core";
import { nameIn } from "../searchHits";
import type { ShownAgent } from "./useAgents";

export interface RepositoryGroup {
  name: string;
  worktrees: WorktreeChoice[];
}

export function byRepository(worktrees: WorktreeChoice[]): RepositoryGroup[] {
  const groups = new Map<string, WorktreeChoice[]>();
  for (const item of worktrees) groups.set(item.repository, [...(groups.get(item.repository) ?? []), item]);
  return [...groups].map(([name, items]) => ({ name, worktrees: items }));
}

export const worktreeId = (folder: string, path: string): string => (path === folder ? "." : nameIn(folder, path));

export const agentsIn = (worktree: WorktreeChoice, sessions: ShownAgent[]): ShownAgent[] => sessions.filter((session) => session.worktree === worktree.path);

export const pendingIn = ({ changed, untracked }: WorktreeChoice): number => changed + untracked;

export const ownTrail = (session: ShownAgent, sessions: ShownAgent[], branches: BranchStatus[]): BranchStatus | undefined =>
  sessions.some((other) => other.id !== session.id && other.worktree === session.worktree) ? undefined : branches.find(({ worktree }) => worktree === session.worktree);

export function placeLabel(worktree: string, path: string): { name: string; folder: string } {
  const inside = nameIn(worktree, path);
  const slash = inside.lastIndexOf("/");
  return { name: inside.slice(slash + 1), folder: inside.slice(0, Math.max(0, slash)) };
}
