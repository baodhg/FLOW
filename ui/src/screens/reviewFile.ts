import type { DiffFile } from "../core";
import { unfold } from "../expandDiff";
import type { Expansion } from "../expandDiff";
import { markChanges } from "../kit/diffRows";
import type { DiffRow } from "../kit/diffRows";
import { REDACTED, changeBlocks, linesOf } from "../review";
import type { LineRange, ReviewLine } from "../review";

export interface ReviewFile {
  file: DiffFile;
  lines: ReviewLine[];
  rows: DiffRow[];
  headers: string[];
  hidden: number[];
  source: DiffFile;
  blocks: LineRange[];
  added: number;
  removed: number;
  redacted: number;
}

const KINDS = { "+": "added", "-": "removed", " ": "context" } as const;

export const toRow = (line: ReviewLine): DiffRow => ({
  kind: KINDS[line.kind],
  hunk: line.hunk,
  oldNumber: line.old_line ?? undefined,
  newNumber: line.new_line ?? undefined,
  text: line.text === REDACTED ? null : line.text,
});

export function toReviewFile(source: DiffFile, expansion?: Expansion): ReviewFile {
  const { file, hidden } = unfold(source, expansion);
  const lines = linesOf(file);
  const rows = lines.map(toRow);
  return {
    file,
    lines,
    rows: markChanges(rows),
    headers: file.hunks.map((hunk) => hunk.header),
    hidden,
    source,
    blocks: changeBlocks(lines),
    added: rows.filter((row) => row.kind === "added").length,
    removed: rows.filter((row) => row.kind === "removed").length,
    redacted: rows.filter((row) => row.text === null).length,
  };
}
