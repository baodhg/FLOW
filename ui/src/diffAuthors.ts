import type { SessionFile } from "./core";
import type { DiffRow } from "./kit/diffRows";
import type { Counts } from "./sessionDiff";

export type AuthoredFile = Pick<SessionFile, "added" | "removed"> & { id: number };

export interface Authorship {
  owners: Map<number, number>;
  counts: Map<number | undefined, Counts>;
}

const keyOf = (kind: DiffRow["kind"], line: number | undefined, text: string | null) => JSON.stringify([kind, line, text]);

const only = <T>(values: T[]): T | undefined => (values.length === 1 ? values[0] : undefined);

function ownersOf(rows: DiffRow[], known: Map<string, number>, files: AuthoredFile[]): Map<number, number> {
  const owners = new Map<number, number>();
  const usedRemovals = new Set<string>();
  rows.forEach(({ kind, oldNumber, newNumber, text }, index) => {
    if (kind === "context") return;
    const key = keyOf(kind, kind === "added" ? newNumber : oldNumber, text);
    const id = known.get(key);
    if (id === undefined) return;
    owners.set(index, id);
    if (kind === "removed") usedRemovals.add(key);
  });
  const moved = files.flatMap(({ id, removed }) => removed.filter(([line, text]) => !usedRemovals.has(keyOf("removed", line, text))).map(([, text]) => ({ id, text })));
  for (const { first, last } of blocksOf(rows, () => true)) {
    const block = Array.from({ length: last - first + 1 }, (_, offset) => first + offset);
    const near = new Set(block.map((index) => owners.get(index)));
    for (const index of block) {
      const { kind, text } = rows[index]!;
      if (kind !== "removed" || owners.has(index)) continue;
      const owner = only(moved.filter((line) => line.text === text));
      const isAlone = only(rows.filter((row, at) => row.kind === "removed" && row.text === text && !owners.has(at))) !== undefined;
      if (owner && isAlone && near.has(owner.id)) owners.set(index, owner.id);
    }
  }
  return owners;
}

export function authorsOf(rows: DiffRow[], files: AuthoredFile[]): Authorship {
  const known = new Map<string, number>();
  for (const { id, added, removed } of files) {
    for (const [line, text] of added) known.set(keyOf("added", line, text), id);
    for (const [line, text] of removed) known.set(keyOf("removed", line, text), id);
  }
  const owners = ownersOf(rows, known, files);
  const counts: Authorship["counts"] = new Map();
  rows.forEach(({ kind }, index) => {
    if (kind === "context") return;
    const id = owners.get(index);
    const count = counts.get(id) ?? { added: 0, removed: 0 };
    count[kind] += 1;
    counts.set(id, count);
  });
  return { owners, counts };
}

export interface RowBlock {
  first: number;
  last: number;
}

export function blocksOf(rows: DiffRow[], includes: (index: number) => boolean): RowBlock[] {
  const blocks: RowBlock[] = [];
  let isOpen = false;
  let hunk: number | undefined;
  rows.forEach((row, index) => {
    if (row.kind === "context" || row.hunk !== hunk) isOpen = false;
    hunk = row.hunk;
    if (row.kind === "context" || !includes(index)) return;
    if (isOpen) blocks.at(-1)!.last = index;
    else blocks.push({ first: index, last: index });
    isOpen = true;
  });
  return blocks;
}

export function journalRows({ added, removed }: Pick<SessionFile, "added" | "removed">): DiffRow[] {
  return [
    ...removed.map(([oldNumber, text]): DiffRow => ({ kind: "removed", hunk: 0, oldNumber, text })),
    ...added.map(([newNumber, text]): DiffRow => ({ kind: "added", hunk: 0, newNumber, text })),
  ];
}
