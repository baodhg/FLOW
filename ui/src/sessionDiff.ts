import type { AgentSession, WorktreeChoice } from "./core";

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
