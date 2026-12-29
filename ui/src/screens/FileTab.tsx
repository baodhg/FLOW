import { citationLine, type AskCitation } from "../ask";
import { memo, useCallback, useLayoutEffect, useMemo, useRef, useState } from "react";
import { selectedRange } from "../agentWorkflow";
import { readBlame } from "../core";
import type { Commit, ExactHit } from "../core";
import { count } from "../format";
import { AttachIcon, ChevronDownIcon, CommitIcon, IconButton, codeRows } from "../kit";
import type { DiffMode } from "../kit";
import { lineParts, nameIn } from "../searchHits";
import type { LineMark, LinePart } from "../searchHits";
import { AttachSelection } from "./AttachSelection";
import { BlameMark, BlamedHistory } from "./BlameColumn";
import { FailureNotice } from "./FailureNotice";
import { useFile } from "./useFile";
import { useAnswer } from "./useReview";
import { useStepKeys } from "./useStepKeys";
import { t, useLanguage } from "../language";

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

export interface LineGoal {
  citation?: AskCitation;
  line: number;
}

interface FileTabProps {
  path: string;
  worktree: string;
  revision?: "HEAD";
  goal: LineGoal | undefined;
  version: string;
  hits: ExactHit[];
  current: number;
  step: (delta: number) => void;
  mode: DiffMode;
  onMode: (mode: DiffMode) => void;
  onContext: (first: number, lines: string[], isWhole?: true) => void;
}

export const FileTab = memo(function FileTab({ path, worktree, revision, goal, version, hits, current, step, mode, onMode, onContext }: FileTabProps) {
  useLanguage();
  const name = nameIn(worktree, path);
  const { file, failure } = useFile(revision ? name : path, version, goal?.citation ? goal : undefined, revision && worktree);
  const root = useRef<HTMLDivElement>(null);
  const [isBlamed, setBlamed] = useState(false);
  const [opened, setOpened] = useState<Commit>();
  const askBlame = useCallback(() => readBlame(worktree, name), [worktree, name, file]);
  const { data: blame, failure: blameFailure } = useAnswer(isBlamed && file ? askBlame : undefined);
  const isMismatched = blame !== undefined && file !== undefined && blame.lines.length !== file.lines.length;
  const shownBlame = isBlamed && !isMismatched ? blame : undefined;
  const selectedContext = () => {
    const selection = window.getSelection();
    const at = (node: Node | null | undefined) => {
      const element = node instanceof Element ? node : node?.parentElement;
      const row = element?.closest<HTMLElement>("[data-line]");
      if (!row || !root.current?.contains(row)) return undefined;
      const first = Number(row.dataset.line);
      return { first, last: Number(row.dataset.lastLine ?? first) };
    };
    const anchor = at(selection?.anchorNode);
    const focus = at(selection?.focusNode);
    if (!file || !selection || selection.isCollapsed || anchor === undefined || focus === undefined) return undefined;
    const { first, last } = selectedRange(anchor, focus);
    return { first, lines: file.lines.slice(first - 1, last) };
  };
  const revealed = useRef<{ goal: LineGoal | undefined; line: number; current: number }>(undefined);
  const indexes = useMemo(() => hits.flatMap((hit, index) => (hit.path === path ? [index] : [])), [hits, path]);
  const position = indexes.indexOf(current);
  const shown = position >= 0 ? hits[current] : undefined;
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
  const wanted = goal && file ? goal.citation ? citationLine(goal.citation, file.lines) : Math.min(goal.line, file.lines.length) : shown?.start_line;
  const staleCitation = file && goal?.citation && wanted === undefined;
  const hasMoved = file !== undefined && indexes.some((index) => file.lines[hits[index]!.start_line - 1] !== hits[index]!.text);

  useLayoutEffect(() => {
    const last = revealed.current;
    if (!file || wanted === undefined || (last?.goal === goal && last?.line === wanted && last.current === current)) return;
    revealed.current = { goal, line: wanted, current };
    [...(root.current?.querySelectorAll<HTMLElement>("[data-line]") ?? [])].findLast((row) => Number(row.dataset.line) <= wanted)?.scrollIntoView({ block: "center" });
  }, [file, goal, wanted, current]);

  return (
    <div ref={root} className="ws-file">
      <header className="ws-bar">
        <code data-tip-overflow="">{name}</code>
        {revision && <small className="rv-tag">{revision}</small>}
        <i />
        {file && file.redacted_lines > 0 && <small>{t("countRedactedLines", { count: count(file.redacted_lines) })}</small>}
        {staleCitation && <span role="status" className="rv-warn" data-tip={t("theCitedLinesNoLongerMatch")}>{t("citationIsOutdated")}</span>}
        {hasMoved && (
          <span className="rv-warn" data-tip={t("fileChangedAfterTheSearchHighlights")}>
            {t("changed")}
          </span>
        )}
        {indexes.length > 0 && (
          <>
            <span role="status" aria-label={t("matchPositionOfTotalInThis", { position: position + 1, total: indexes.length })}>
              {position >= 0 ? count(position + 1) : "–"}/{count(indexes.length)}
            </span>
            <IconButton label={t("previousMatch")} shortcut="⇧⌘G" className="rv-prev" onClick={() => step(-1)}>
              <ChevronDownIcon />
            </IconButton>
            <IconButton label={t("nextMatch")} shortcut="⌘G" onClick={() => step(1)}>
              <ChevronDownIcon />
            </IconButton>
          </>
        )}
        {isBlamed && isMismatched && <span className="rv-warn" role="status">{t("fileJustChangedNoBlameYet")}</span>}
        {!revision && <IconButton label="Blame" aria-pressed={isBlamed} className="ws-blame-toggle" disabled={!file || !!failure} onClick={() => setBlamed(!isBlamed)}>
          <CommitIcon />
        </IconButton>}
        <IconButton label={t("assignTaskWithFile")} disabled={!file || !!failure} onClick={() => file && onContext(1, file.lines, true)}>
          <AttachIcon />
        </IconButton>
        <AttachSelection disabled={!file || !!failure} read={selectedContext} onAttach={({ first, lines }) => onContext(first, lines)} />
      </header>
      {failure && <FailureNotice title={t("cannotOpenTheFile")} failure={failure} />}
      {isBlamed && blameFailure && <FailureNotice title={t("cannotReadBlame")} failure={blameFailure} />}
      {opened && <BlamedHistory worktree={worktree} path={name} commit={opened} mode={mode} onMode={onMode} onClose={() => setOpened(undefined)} />}
      {file && (
        <div className="fl-code cs-file-view" role="region" tabIndex={0} aria-label={file.path}>
          {rows.map((row) => {
            if (row.kind === "redacted") {
              return (
                <p key={row.first} className="fl-code-redacted" data-line={row.first} data-last-line={row.last}>
                  {row.first === row.last ? t("lineLineRedacted", { line: row.first }) : t("linesFirstLastRedacted", { first: row.first, last: row.last })}
                </p>
              );
            }
            const onLine = marks.get(row.number);
            return (
              <div key={row.number} className="fl-code-line" data-line={row.number} data-current-line={row.number === wanted || undefined}>
                {shownBlame && <BlameMark blame={shownBlame} line={row.number} onOpen={setOpened} />}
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
