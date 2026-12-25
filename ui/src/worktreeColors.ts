export const TREE_COLORS = 6;

export function colorOf(worktree: string, order: string[]): number {
  const at = order.indexOf(worktree);
  if (at >= 0) return (at % TREE_COLORS) + 1;
  const hash = [...worktree].reduce((sum, letter) => (sum * 31 + letter.codePointAt(0)!) >>> 0, 7);
  return (hash % TREE_COLORS) + 1;
}

export interface Run<T> {
  key: string;
  items: { item: T; index: number }[];
}

export function runsOf<T>(items: T[], keyOf: (item: T) => string): Run<T>[] {
  const runs: Run<T>[] = [];
  items.forEach((item, index) => {
    const key = keyOf(item);
    const last = runs.at(-1);
    if (last?.key === key) last.items.push({ item, index });
    else runs.push({ key, items: [{ item, index }] });
  });
  return runs;
}

export function crowdedOf<T>(items: T[], keyOf: (item: T) => string, isAgent: (item: T) => boolean): Set<string> {
  const agents = new Map<string, number>();
  for (const item of items) if (isAgent(item)) agents.set(keyOf(item), (agents.get(keyOf(item)) ?? 0) + 1);
  return new Set([...agents].filter(([, count]) => count > 1).map(([key]) => key));
}
