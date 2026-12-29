import { Fragment, memo, useCallback, useMemo, useRef, useState } from "react";
import type { CSSProperties, PointerEvent, ReactNode, WheelEvent } from "react";
import { classes } from "./classes";
import { columnsOf, sideBySide } from "./diffRows";
import type { DiffPair, DiffRow } from "./diffRows";
import { FoldAllIcon, FoldDownIcon, FoldUpIcon, PlusIcon } from "./icons";
import { useLanguage } from "../language";

export type DiffMode = "inline" | "split";
type Side = "both" | "left" | "right";

export interface DiffSpan {
  first: number;
  last: number;
  head: number;
}

export interface DiffLabels {
  comment: string;
  redacted: string;
  redactedReason: string;
}

export interface DiffFolds {
  hidden: number[];
  step: number;
  label: (lines: number, edge: "up" | "down" | "all") => string;
  onOpen: (fold: number, edge: "up" | "down" | "all") => void;
}

export interface DiffOwner {
  tone: string;
  isMuted: boolean;
  badge?: ReactNode;
}

const CHUNK_ROWS = 100;
const SIGN = { added: "+", removed: "-", context: " " } as const;
const lineOf = (target: EventTarget) => {
  const cell = (target as Element).closest<HTMLElement>("[data-line]");
  return cell && { index: Number(cell.dataset.line), side: cell.dataset.side as Side };
};

interface DiffViewProps {
  rows: DiffRow[];
  headers: string[];
  mode: DiffMode;
  labels: DiffLabels;
  span: DiffSpan | undefined;
  cards: Map<number, ReactNode>;
  owners?: Map<number, DiffOwner>;
  onPick: (index: number, keepAnchor: boolean) => void;
  onComment?: (index: number) => void;
  folds?: DiffFolds;
}

export function DiffView({ rows, headers, mode, labels, span, cards, owners, onPick, onComment, folds }: DiffViewProps) {
  const [hovered, setHovered] = useState<{ index: number; side: Side }>();
  const isDragging = useRef(false);
  const chunks = useMemo(() => chunksOf(rows, headers, mode), [rows, headers, mode]);
  const columns = useMemo(() => (mode === "split" ? rows.reduce((most, row) => Math.max(most, columnsOf(row.text ?? "")), 0) : 0), [rows, mode]);
  const root = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const comment = useRef(onComment);
  comment.current = onComment;
  const fold = useRef(folds);
  fold.current = folds;
  const openFold = useCallback<DiffFolds["onOpen"]>((at, edge) => fold.current?.onOpen(at, edge), []);
  const startComment = useCallback((index: number) => comment.current?.(index), []);

  const onPointerDown = (event: PointerEvent) => {
    const target = event.target as Element;
    const line = lineOf(target);
    isDragging.current = event.button === 0 && Boolean(target.closest(".fl-diff-gutter")) && !target.closest("button");
    if (!line || !isDragging.current) return;
    event.preventDefault();
    event.currentTarget.closest<HTMLElement>("[tabindex]")?.focus({ preventScroll: true });
    onPick(line.index, event.shiftKey);
  };
  const onPointerOver = (event: PointerEvent) => {
    if (event.pointerType === "touch") return;
    const line = lineOf(event.target);
    if (line?.index === hovered?.index && line?.side === hovered?.side) return;
    setHovered(line ?? undefined);
    if (line && event.buttons === 1 && isDragging.current) onPick(line.index, true);
  };

  const onWheel = (event: WheelEvent) => {
    if (scroller.current && Math.abs(event.deltaX) > Math.abs(event.deltaY)) scroller.current.scrollLeft += event.deltaX;
  };

  return (
    <div
      ref={root}
      className="fl-diff"
      onWheel={onWheel}
      data-mode={mode}
      onPointerDown={onPointerDown}
      onPointerOver={onPointerOver}
      onPointerLeave={() => setHovered(undefined)}
      onClick={(event) => {
        const line = lineOf(event.target);
        const target = event.target as Element;
        if (line && !target.closest("button, .fl-diff-gutter") && getSelection()?.isCollapsed) onPick(line.index, event.shiftKey);
      }}
    >
      {chunks.map((chunk) => {
        const has = (index: number | undefined) => index !== undefined && index >= chunk.first && index <= chunk.last;
        const touches = span !== undefined && span.first <= chunk.last && span.last >= chunk.first;
        return (
          <Chunk
            key={chunk.first}
            rows={rows}
            pairs={chunk.pairs}
            header={chunk.header}
            fold={chunk.hunk}
            hidden={chunk.header === undefined ? undefined : folds?.hidden[chunk.hunk]}
            foldLabel={folds?.label}
            foldStep={folds?.step}
            onFold={openFold}
            mode={mode}
            labels={labels}
            first={touches ? span.first : undefined}
            last={touches ? span.last : undefined}
            head={touches ? span.head : undefined}
            hovered={has(hovered?.index) ? hovered : undefined}
            cards={[...cards.keys()].some(has) ? cards : undefined}
            owners={owners}
            onComment={onComment && startComment}
          />
        );
      })}
      {folds && !!folds.hidden[headers.length] && <p className="fl-diff-hunk"><Fold at={headers.length} lines={folds.hidden[headers.length]!} step={folds.step} label={folds.label} edges={["down"]} onFold={openFold} /></p>}
      {mode === "split" && (
        <div ref={scroller} className="fl-diff-scroll" onScroll={(event) => root.current?.style.setProperty("--fl-shift", `${-event.currentTarget.scrollLeft}px`)}>
          <div style={{ "--fl-columns": columns } as CSSProperties} />
        </div>
      )}
    </div>
  );
}

interface CellContext {
  rows: DiffRow[];
  labels: DiffLabels;
  first: number | undefined;
  last: number | undefined;
  head: number | undefined;
  hovered: { index: number; side: Side } | undefined;
  owners: Map<number, DiffOwner> | undefined;
  onComment: ((index: number) => void) | undefined;
}

interface ChunkProps extends CellContext {
  pairs: DiffPair[];
  header: string | undefined;
  mode: DiffMode;
  cards: Map<number, ReactNode> | undefined;
  fold: number;
  hidden: number | undefined;
  foldStep: number | undefined;
  foldLabel: DiffFolds["label"] | undefined;
  onFold: DiffFolds["onOpen"];
}

const Chunk = memo(function Chunk({ pairs, header, mode, cards, fold, hidden, foldStep, foldLabel, onFold, ...context }: ChunkProps) {
  useLanguage();
  return (
    <div className="fl-diff-chunk" style={{ "--fl-rows": pairs.length } as CSSProperties}>
      {header !== undefined && <p className="fl-diff-hunk"><span>{header}</span>{!!hidden && foldLabel && foldStep && <Fold at={fold} lines={hidden} step={foldStep} label={foldLabel} edges={fold === 0 ? ["up"] : ["down", "up"]} onFold={onFold} />}</p>}
      {pairs.map(({ left, right }) => {
        const places = [...new Set([left, right])].filter((index) => index !== undefined);
        return (
          <Fragment key={places[0]}>
            {mode === "inline" ? (
              <Cell index={right} side="both" {...context} />
            ) : (
              <div className="fl-diff-pair">
                <Cell index={left} side="left" {...context} />
                <Cell index={right} side="right" {...context} />
              </div>
            )}
            {places.map((index) => cards?.has(index) && <Fragment key={`card-${index}`}>{cards.get(index)}</Fragment>)}
          </Fragment>
        );
      })}
    </div>
  );
});

function Fold({ at, lines, step, label, edges, onFold }: { at: number; lines: number; step: number; label: DiffFolds["label"]; edges: ("up" | "down")[]; onFold: DiffFolds["onOpen"] }) {
  const isShort = lines > 0 && lines <= step;
  return (isShort ? (["all"] as const) : edges).map((edge) => {
    const tip = label(isShort ? lines : step, edge);
    return (
      <button key={edge} type="button" className="fl-diff-fold" aria-label={tip} data-tip={tip} onClick={() => onFold(at, edge)}>
        {edge === "all" ? <FoldAllIcon /> : edge === "up" ? <FoldUpIcon /> : <FoldDownIcon />}
        {isShort ? lines : step}
      </button>
    );
  });
}

function Cell({ index, side, rows, labels, first, last, head, hovered, owners, onComment }: CellContext & { index: number | undefined; side: Side }) {
  if (index === undefined) return <div className="fl-code-line fl-diff-blank" />;
  const row = rows[index]!;
  const owner = owners?.get(index);
  const isHovered = hovered?.index === index && hovered.side === side;
  return (
    <div
      className={classes("fl-code-line", `fl-code-${row.kind}`)}
      data-line={index}
      data-side={side}
      data-owned={owner ? (owner.isMuted ? "muted" : "") : undefined}
      style={owner && ({ "--owner": owner.tone } as CSSProperties)}
      data-selected={(first !== undefined && last !== undefined && index >= first && index <= last) || undefined}
      data-head={index === head || undefined}
    >
      <span className="fl-diff-gutter">
        {side !== "right" && <i>{row.oldNumber}</i>}
        {side !== "left" && <i>{row.newNumber}</i>}
        {isHovered && onComment && (
          <button type="button" className="fl-diff-plus" tabIndex={-1} aria-label={labels.comment} data-tip-key="↵" onClick={() => onComment(index)}>
            <PlusIcon />
          </button>
        )}
      </span>
      <b className="fl-diff-sign">{SIGN[row.kind]}</b>
      {row.text === null ? (
        <span className="fl-diff-redacted" data-tip={labels.redactedReason}>{labels.redacted}</span>
      ) : (
        <span className="fl-diff-text">{row.marks?.length ? withMarks(row.text, row.marks) : row.text || " "}</span>
      )}
      {owner?.badge}
    </div>
  );
}

function withMarks(text: string, marks: [number, number][]): ReactNode[] {
  const parts: ReactNode[] = [];
  let at = 0;
  for (const [start, end] of marks) {
    parts.push(text.slice(at, start), <mark key={start}>{text.slice(start, end)}</mark>);
    at = end;
  }
  parts.push(text.slice(at));
  return parts;
}

interface DiffChunk {
  first: number;
  last: number;
  pairs: DiffPair[];
  header: string | undefined;
  hunk: number;
}

function chunksOf(rows: DiffRow[], headers: string[], mode: DiffMode): DiffChunk[] {
  const pairs = mode === "split" ? sideBySide(rows) : rows.map((_, index): DiffPair => ({ left: index, right: index }));
  const chunks: DiffChunk[] = [];
  let hunk: number | undefined;
  for (const pair of pairs) {
    const lowest = Math.min(pair.left ?? Infinity, pair.right ?? Infinity);
    const highest = Math.max(pair.left ?? 0, pair.right ?? 0);
    const current = chunks.at(-1);
    const isNewHunk = rows[lowest]!.hunk !== hunk;
    hunk = rows[lowest]!.hunk;
    if (!current || isNewHunk || current.pairs.length >= CHUNK_ROWS) chunks.push({ first: lowest, last: highest, pairs: [pair], header: isNewHunk ? headers[hunk] : undefined, hunk });
    else {
      current.pairs.push(pair);
      current.first = Math.min(current.first, lowest);
      current.last = Math.max(current.last, highest);
    }
  }
  return chunks;
}
