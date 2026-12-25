export type PlaceKind = "new_worktree" | "here";

export interface PlaceTarget {
  path: string;
  branch: string | null;
  kind?: "git" | "folder";
}

export interface PlacePlan {
  kind: PlaceKind;
  path: string | null;
  branch: string | null;
  base: string | null;
  sharing: string[];
}

interface PlanInput {
  worktree: PlaceTarget;
  kind: PlaceKind;
  name: string;
  directory: string | undefined;
  sharing: string[];
}

export function planOf({ worktree, kind, name, directory, sharing }: PlanInput): PlacePlan {
  if (kind === "here" || worktree.kind === "folder") return { kind: "here", path: worktree.path, branch: worktree.branch, base: null, sharing };
  return { kind, path: directory === undefined ? null : `${directory}/${name}`, branch: `agent/${name}`, base: worktree.branch ?? "HEAD", sharing: [] };
}
