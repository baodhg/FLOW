import { Fragment, memo, useCallback, useLayoutEffect, useMemo, useRef } from "react";
import type { CSSProperties, KeyboardEvent, PointerEvent, ReactNode } from "react";
import { clamp, classes } from "./classes";

export interface DiffRow {
  kind: "added" | "removed" | "context";
  hunk: number;
  oldNumber?: number;
  newNumber?: number;
  text: string | null;
}

export interface DiffSelection {
  anchor: number;
  head: number;
}

const CHUNK_ROWS = 100;
const SIGN = { added: "+", removed: "-", context: " " } as const;

interface DiffViewProps {
  label: string;
  rows: DiffRow[];
  headers: string[];
  redactedLabel: string;
  selection: DiffSelection | undefined;
  onSelect: (selection: DiffSelection) => void;
  onOpen: () => void;
  cards: Map<number, ReactNode>;
  scrollKey: unknown;
}

export function DiffView({ label, rows, headers, redactedLabel, selection, onSelect, onOpen, cards, scrollKey }: DiffViewProps) {
  const root = useRef<HTMLDivElement>(null);
  const latest = useRef({ rows, selection, onSelect });
  latest.current = { rows, selection, onSelect };
  const chunks = useMemo(() => chunksOf(rows, headers), [rows, headers]);
  const first = selection && Math.min(selection.anchor, selection.head);
  const last = selection && Math.max(selection.anchor, selection.head);

  useLayoutEffect(() => {
    root.current?.querySelector("[data-head]")?.scrollIntoView({ block: "nearest" });
  }, [selection?.head, rows, scrollKey]);

  const extend = useCallback((index: number) => {
    const { rows, selection, onSelect } = latest.current;
    const anchor = selection?.anchor ?? index;
    onSelect(rows[anchor]?.hunk === rows[index]?.hunk ? { anchor, head: index } : { anchor: index, head: index });
  }, []);
  const pick = useCallback(
    (index: number, keepAnchor: boolean) => (keepAnchor ? extend(index) : latest.current.onSelect({ anchor: index, head: index })),
    [extend],
  );

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.target !== event.currentTarget || event.metaKey || event.ctrlKey || event.altKey) return;
    const delta = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (delta !== undefined && rows.length > 0) {
      event.preventDefault();
      const next = selection ? clamp(selection.head + delta, 0, rows.length - 1) : 0;
      if (event.shiftKey && rows[next]!.hunk !== rows[selection?.anchor ?? next]!.hunk) return;
      pick(next, event.shiftKey);
    } else if (event.key === "Enter" && selection) {
      event.preventDefault();
      onOpen();
    }
  };

  return (
    <div ref={root} className="fl-code fl-diff" role="region" aria-label={label} tabIndex={0} onKeyDown={onKeyDown}>
      <div className="fl-diff-body">
        {chunks.map((chunk) => {
          const end = chunk.start + chunk.rows.length - 1;
          const touches = first !== undefined && last !== undefined && first <= end && last >= chunk.start;
          return (
            <Chunk
              key={chunk.start}
              rows={chunk.rows}
              start={chunk.start}
              header={chunk.header}
              redactedLabel={redactedLabel}
              first={touches ? first : undefined}
              last={touches ? last : undefined}
              head={touches ? selection?.head : undefined}
              cards={cards.size > 0 && chunk.rows.some((_, index) => cards.has(chunk.start + index)) ? cards : undefined}
              onPick={pick}
              onExtend={extend}
            />
          );
        })}
      </div>
    </div>
  );
}

interface ChunkProps {
  rows: DiffRow[];
  start: number;
  header: string | undefined;
  redactedLabel: string;
  first: number | undefined;
  last: number | undefined;
  head: number | undefined;
  cards: Map<number, ReactNode> | undefined;
  onPick: RowProps["onPick"];
  onExtend: RowProps["onExtend"];
}

const Chunk = memo(function Chunk({ rows, start, header, redactedLabel, first, last, head, cards, onPick, onExtend }: ChunkProps) {
  return (
    <div className="fl-diff-chunk" style={{ "--fl-rows": rows.length } as CSSProperties}>
      {header !== undefined && <p className="fl-diff-hunk">{header}</p>}
      {rows.map((row, offset) => {
        const index = start + offset;
        return (
          <Fragment key={index}>
            <Row
              row={row}
              index={index}
              redactedLabel={redactedLabel}
              isSelected={first !== undefined && last !== undefined && index >= first && index <= last}
              isHead={index === head}
              onPick={onPick}
              onExtend={onExtend}
            />
            {cards?.get(index)}
          </Fragment>
        );
      })}
    </div>
  );
});

function chunksOf(rows: DiffRow[], headers: string[]) {
  const chunks: { start: number; rows: DiffRow[]; header: string | undefined }[] = [];
  rows.forEach((row, index) => {
    const current = chunks.at(-1);
    const isNewHunk = rows[index - 1]?.hunk !== row.hunk;
    if (!current || isNewHunk || current.rows.length === CHUNK_ROWS) chunks.push({ start: index, rows: [row], header: isNewHunk ? headers[row.hunk] : undefined });
    else current.rows.push(row);
  });
  return chunks;
}

interface RowProps {
  row: DiffRow;
  index: number;
  redactedLabel: string;
  isSelected: boolean;
  isHead: boolean;
  onPick: (index: number, keepAnchor: boolean) => void;
  onExtend: (index: number) => void;
}

const Row = memo(function Row({ row, index, redactedLabel, isSelected, isHead, onPick, onExtend }: RowProps) {
  const startRange = (event: PointerEvent) => {
    if (event.button !== 0) return;
    event.preventDefault();
    onPick(index, event.shiftKey);
  };
  return (
    <div
      className={classes("fl-code-line", `fl-code-${row.kind}`)}
      data-selected={isSelected || undefined}
      data-head={isHead || undefined}
      onClick={(event) => getSelection()?.isCollapsed && !(event.target as Element).closest(".fl-diff-gutter") && onPick(index, event.shiftKey)}
    >
      <span className="fl-diff-gutter" onPointerDown={startRange} onPointerEnter={(event) => event.buttons === 1 && onExtend(index)}>
        <i>{row.oldNumber}</i>
        <i>{row.newNumber}</i>
      </span>
      <b className="fl-diff-sign">{SIGN[row.kind]}</b>
      {row.text === null ? <span className="fl-diff-redacted">{redactedLabel}</span> : <span className="fl-diff-text">{row.text || " "}</span>}
    </div>
  );
});
