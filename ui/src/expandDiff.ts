import type { DiffFile, DiffLine } from "./core";
import { REDACTED } from "./review.ts";

export type FoldEdge = "up" | "down" | "all";
export const FOLD_STEP = 20;
export const UNKNOWN = -1;
const CONTEXT = 3;

export interface Expansion {
  lines: string[];
  opened: Set<number>;
}

export interface UnfoldedFile {
  file: DiffFile;
  hidden: number[];
}

interface Gap {
  first: number;
  end: number;
  offset: number;
}

function startsOf(header: string): { old: number; new: number } {
  const [, old = "0", oldCount = "1", now = "0", newCount = "1"] = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/.exec(header) ?? [];
  return { old: Number(old) + (oldCount === "0" ? 1 : 0), new: Number(now) + (newCount === "0" ? 1 : 0) };
}

const hasGaps = ({ status }: DiffFile) => status === "modified" || status === "renamed";

function gapsOf({ hunks }: DiffFile, total: number | undefined): Gap[] {
  let [old, now] = [1, 1];
  const gaps = hunks.map(({ header, lines }): Gap => {
    const start = startsOf(header);
    const gap = { first: now, end: start.new, offset: start.old - start.new };
    old = start.old + lines.filter(({ kind }) => kind !== "+").length;
    now = start.new + lines.filter(({ kind }) => kind !== "-").length;
    return gap;
  });
  return total === undefined ? gaps : [...gaps, { first: now, end: total + 1, offset: old - now }];
}

function endsAtLastHunk({ hunks }: DiffFile): boolean {
  return hunks.at(-1)?.lines.slice(-CONTEXT).filter(({ kind }) => kind === " ").length !== CONTEXT;
}

const headerOf = (lines: DiffLine[]) => {
  const side = (key: "old_line" | "new_line") => lines.flatMap((line) => line[key] ?? []);
  const range = (numbers: number[]) => `${numbers[0] ?? 0}${numbers.length === 1 ? "" : `,${numbers.length}`}`;
  return `@@ -${range(side("old_line"))} +${range(side("new_line"))} @@`;
};

export function unfold(file: DiffFile, expansion: Expansion | undefined): UnfoldedFile {
  if (!hasGaps(file) || file.hunks.length === 0) return { file, hidden: [] };
  if (!expansion) return { file, hidden: [...gapsOf(file, undefined).map(({ first, end }) => end - first), endsAtLastHunk(file) ? 0 : UNKNOWN] };
  const pieces: DiffLine[][] = [];
  const hidden: number[] = [];
  let skipped = 0;
  const add = (line: DiffLine) => {
    if (pieces.length === 0 || skipped > 0) {
      pieces.push([]);
      hidden.push(skipped);
      skipped = 0;
    }
    pieces.at(-1)!.push(line);
  };
  gapsOf(file, expansion.lines.length).forEach(({ first, end, offset }, index) => {
    for (let number = first; number < end; number += 1) {
      if (expansion.opened.has(number)) add({ kind: " ", old_line: number + offset, new_line: number, text: expansion.lines[number - 1]! });
      else skipped += 1;
    }
    file.hunks[index]?.lines.forEach(add);
  });
  return { file: { ...file, hunks: pieces.map((lines) => ({ header: headerOf(lines), lines })) }, hidden: [...hidden, skipped] };
}

export function reveal(file: DiffFile, expansion: Expansion, fold: number, edge: FoldEdge): Expansion {
  const { first, end } = gapsOf(unfold(file, expansion).file, expansion.lines.length)[fold]!;
  const from = edge === "up" ? Math.max(first, end - FOLD_STEP) : first;
  const to = edge === "down" ? Math.min(end, first + FOLD_STEP) : end;
  return { ...expansion, opened: new Set([...expansion.opened, ...Array.from({ length: Math.max(0, to - from) }, (_, index) => from + index)]) };
}

export function fitsFile({ hunks }: DiffFile, lines: string[]): boolean {
  return hunks.every((hunk) => hunk.lines.every(({ new_line, text }) => {
    if (new_line === null) return true;
    const now = lines[new_line - 1];
    return now === text || (now !== undefined && (now === REDACTED || text === REDACTED));
  }));
}
