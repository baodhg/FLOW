import type { Commit } from "./core";

export interface GraphEdge {
  from: number;
  to: number;
  part: "top" | "bottom" | "through";
}

export interface GraphRow {
  lane: number;
  width: number;
  edges: GraphEdge[];
}

export function commitGraph(commits: Pick<Commit, "id" | "parents">[]): GraphRow[] {
  let lanes: (string | undefined)[] = [];
  return commits.map(({ id, parents }) => {
    const before = lanes;
    const free = (all: (string | undefined)[]) => (all.includes(undefined) ? all.indexOf(undefined) : all.length);
    const lane = before.includes(id) ? before.indexOf(id) : free(before);
    const after = before.map((wanted) => (wanted === id ? undefined : wanted));
    const edges: GraphEdge[] = before.flatMap((wanted, from): GraphEdge[] =>
      wanted === undefined ? [] : [wanted === id ? { from, to: lane, part: "top" } : { from, to: from, part: "through" }]);
    parents.forEach((parent, order) => {
      if (!after.includes(parent)) after[order === 0 && after[lane] === undefined ? lane : free(after)] = parent;
      edges.push({ from: lane, to: after.indexOf(parent), part: "bottom" });
    });
    const width = Math.max(before.length, after.length, lane + 1);
    lanes = after.slice(0, after.findLastIndex((wanted) => wanted !== undefined) + 1);
    return { lane, width, edges };
  });
}
