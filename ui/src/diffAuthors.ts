import type { SessionFile } from "./core";
import type { DiffRow } from "./kit/diffRows";
import type { Counts } from "./sessionDiff";

export type AuthoredFile = Pick<SessionFile, "added" | "removed"> & { id: number };

export interface Authorship {
  owners: Map<number, number>;
  counts: Map<number | undefined, Counts>;
}

const keyOf = (kind: DiffRow["kind"], line: number | undefined, text: string | null) => JSON.stringify([kind, line, text]);

export function authorsOf(rows: DiffRow[], files: AuthoredFile[]): Authorship {
  const known = new Map<string, number>();
  for (const { id, added, removed } of files) {
    for (const [line, text] of added) known.set(keyOf("added", line, text), id);
    for (const [line, text] of removed) known.set(keyOf("removed", line, text), id);
  }
  const owners = new Map<number, number>();
  const counts: Authorship["counts"] = new Map();
  rows.forEach(({ kind, oldNumber, newNumber, text }, index) => {
    if (kind === "context") return;
    const id = known.get(keyOf(kind, kind === "added" ? newNumber : oldNumber, text));
    if (id !== undefined) owners.set(index, id);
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
