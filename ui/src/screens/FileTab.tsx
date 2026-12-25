import { memo, useLayoutEffect, useMemo, useRef } from "react";
import type { ExactHit } from "../core";
import { count } from "../format";
import { ChevronDownIcon, IconButton, codeRows } from "../kit";
import { lineParts, nameIn } from "../searchHits";
import type { LineMark, LinePart } from "../searchHits";
import { FailureNotice } from "./FailureNotice";
import { useFile } from "./useFile";
import { useStepKeys } from "./useStepKeys";

export function Marked({ parts }: { parts: LinePart[] }) {
  return parts.map(({ text, mark }, index) =>
    mark ? (
      <mark key={index} data-current={mark === "current" || undefined}>
        {text}
      </mark>
    ) : (
      text
    ),
  );
}

interface FileTabProps {
  path: string;
  worktree: string;
  line: number | undefined;
  version: string;
  hits: ExactHit[];
  current: number;
  step: (delta: number) => void;
}

export const FileTab = memo(function FileTab({ path, worktree, line, version, hits, current, step }: FileTabProps) {
  const { file, failure } = useFile(path, version);
  const root = useRef<HTMLDivElement>(null);
  const revealed = useRef<string>(undefined);
  const indexes = useMemo(() => hits.flatMap((hit, index) => (hit.path === path ? [index] : [])), [hits, path]);
  const position = indexes.indexOf(current);
  const shown = position >= 0 ? hits[current] : undefined;
  const wanted = line ?? shown?.start_line;
  useStepKeys(step, root);

  const marks = useMemo(() => {
    const byLine = new Map<number, LineMark[]>();
    for (const index of indexes) {
      const { start_line, start_column, end_column } = hits[index]!;
      byLine.set(start_line, [...(byLine.get(start_line) ?? []), { start: start_column, end: end_column, isCurrent: index === current }]);
    }
    return byLine;
  }, [hits, indexes, current]);
  const rows = useMemo(() => (file ? codeRows(file.lines.join("\n"), 1) : []), [file]);
  const hasMoved = file !== undefined && indexes.some((index) => file.lines[hits[index]!.start_line - 1] !== hits[index]!.text);

  useLayoutEffect(() => {
    const target = `${wanted}:${current}`;
    if (!file || wanted === undefined || revealed.current === target) return;
    revealed.current = target;
    root.current?.querySelector(`[data-line="${wanted}"]`)?.scrollIntoView({ block: "center" });
  }, [file, wanted, current]);

  return (
    <div ref={root} className="ws-file">
      <header className="ws-bar">
        <code data-tip-overflow="">{nameIn(worktree, path)}</code>
        <i />
        {file && file.redacted_lines > 0 && <small>{count(file.redacted_lines)} dòng đã che</small>}
        {hasMoved && (
          <span className="rv-warn" data-tip="Tệp đã đổi sau lần tìm, chỗ đánh dấu có thể lệch">
            Đã đổi
          </span>
        )}
        {indexes.length > 0 && (
          <>
            <span role="status" aria-label={`Chỗ khớp ${position + 1} trong ${indexes.length} của tệp này`}>
              {position >= 0 ? count(position + 1) : "–"}/{count(indexes.length)}
            </span>
            <IconButton label="Chỗ khớp trước" shortcut="⇧⌘G" className="rv-prev" onClick={() => step(-1)}>
              <ChevronDownIcon />
            </IconButton>
            <IconButton label="Chỗ khớp sau" shortcut="⌘G" onClick={() => step(1)}>
              <ChevronDownIcon />
            </IconButton>
          </>
        )}
      </header>
      {failure && <FailureNotice title="Chưa mở được tệp" failure={failure} />}
      {file && (
        <div className="fl-code cs-file-view" role="region" tabIndex={0} aria-label={file.path}>
          {rows.map((row) => {
            if (row.kind === "redacted") {
              return (
                <p key={row.first} className="fl-code-redacted">
                  {row.first === row.last ? `Dòng ${row.first} đã che` : `Dòng ${row.first}-${row.last} đã che`}
                </p>
              );
            }
            const onLine = marks.get(row.number);
            return (
              <div key={row.number} className="fl-code-line" data-line={row.number} data-current-line={row.number === wanted || undefined}>
                <i>{row.number}</i>
                <span>{onLine ? <Marked parts={lineParts(row.text, onLine)} /> : row.text || " "}</span>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
});
