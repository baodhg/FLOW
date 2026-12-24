export type MarkRange = [start: number, end: number];

export interface DiffRow {
  kind: "added" | "removed" | "context";
  hunk: number;
  oldNumber?: number;
  newNumber?: number;
  text: string | null;
  marks?: MarkRange[];
}

export interface DiffPair {
  left: number | undefined;
  right: number | undefined;
}

const MAX_TOKENS = 400;
const MIN_SHARED = 0.4;

export function sideBySide(rows: DiffRow[]): DiffPair[] {
  const pairs: DiffPair[] = [];
  let index = 0;
  while (index < rows.length) {
    const row = rows[index]!;
    if (row.kind === "context") {
      pairs.push({ left: index, right: index });
      index += 1;
      continue;
    }
    const collect = (kind: DiffRow["kind"]) => {
      const found: number[] = [];
      while (rows[index]?.kind === kind && rows[index]!.hunk === row.hunk) found.push(index++);
      return found;
    };
    const removed = collect("removed");
    const added = collect("added");
    for (let at = 0; at < Math.max(removed.length, added.length); at += 1) pairs.push({ left: removed[at], right: added[at] });
  }
  return pairs;
}

export function markChanges(rows: DiffRow[]): DiffRow[] {
  const marked = [...rows];
  for (const { left, right } of sideBySide(rows)) {
    if (left === undefined || right === undefined || left === right) continue;
    const [before, after] = [rows[left]!, rows[right]!];
    const changed = before.text !== null && after.text !== null ? changedRanges(before.text, after.text) : undefined;
    if (!changed) continue;
    marked[left] = { ...before, marks: changed.before };
    marked[right] = { ...after, marks: changed.after };
  }
  return marked;
}

function changedRanges(before: string, after: string): { before: MarkRange[]; after: MarkRange[] } | undefined {
  const [old, now] = [tokens(before), tokens(after)];
  if (!old || !now) return undefined;
  const lengths = Array.from({ length: old.length + 1 }, () => new Uint16Array(now.length + 1));
  for (let i = old.length - 1; i >= 0; i -= 1) {
    for (let j = now.length - 1; j >= 0; j -= 1) {
      lengths[i]![j] = old[i] === now[j] ? lengths[i + 1]![j + 1]! + 1 : Math.max(lengths[i + 1]![j]!, lengths[i]![j + 1]!);
    }
  }
  const [oldKept, nowKept] = [new Set<number>(), new Set<number>()];
  let [i, j] = [0, 0];
  while (i < old.length && j < now.length) {
    if (old[i] === now[j]) {
      oldKept.add(i++);
      nowKept.add(j++);
    } else if (lengths[i + 1]![j]! >= lengths[i]![j + 1]!) i += 1;
    else j += 1;
  }
  const size = (parts: string[], kept?: Set<number>) => parts.reduce((sum, part, at) => sum + (!kept || kept.has(at) ? part.trim().length : 0), 0);
  if (size(old, oldKept) < MIN_SHARED * Math.min(size(old), size(now))) return undefined;
  return { before: rangesOutside(old, oldKept), after: rangesOutside(now, nowKept) };
}

function tokens(text: string): string[] | undefined {
  if (text.length > MAX_TOKENS * 10) return undefined;
  const parts = text.match(/[\p{L}\p{M}\p{N}_]+|\s+|[^\p{L}\p{M}\p{N}_\s]/gu) ?? [];
  return parts.length <= MAX_TOKENS ? parts : undefined;
}

function rangesOutside(parts: string[], kept: Set<number>): MarkRange[] {
  const ranges: MarkRange[] = [];
  let at = 0;
  parts.forEach((part, index) => {
    const end = at + part.length;
    const previous = ranges.at(-1);
    const isGap = kept.has(index) && !part.trim() && previous?.[1] === at && !kept.has(index + 1) && index + 1 < parts.length;
    if (!kept.has(index) || isGap) {
      if (previous?.[1] === at) previous[1] = end;
      else ranges.push([at, end]);
    }
    at = end;
  });
  return ranges;
}

const TAB = 8;
const COMBINING = /\p{M}/u;
const WIDE = /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{1f300}-\u{1faff}]/u;

export function columnsOf(text: string): number {
  let columns = 0;
  for (const character of text) {
    if (character === "\t") columns += TAB - (columns % TAB);
    else if (character > "\u02ff") columns += COMBINING.test(character) ? 0 : WIDE.test(character) ? 2 : 1;
    else columns += 1;
  }
  return columns;
}
