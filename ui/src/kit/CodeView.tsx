import type { ReactNode } from "react";
import { classes } from "./classes";

const REDACTED = "[redacted]";

export type CodeRow =
  | { kind: "line"; number: number; text: string }
  | { kind: "redacted"; first: number; last: number };

export function codeRows(text: string, startLine: number): CodeRow[] {
  const rows: CodeRow[] = [];
  text.split("\n").forEach((line, index) => {
    const number = startLine + index;
    if (line.trim() !== REDACTED) {
      rows.push({ kind: "line", number, text: line });
      return;
    }
    const previous = rows.at(-1);
    if (previous?.kind === "redacted") previous.last = number;
    else rows.push({ kind: "redacted", first: number, last: number });
  });
  return rows;
}

interface CodeViewProps {
  label: string;
  text: string;
  startLine: number;
  citedLines?: { first: number; last: number };
  terms?: string[];
  redactedLabel: (first: number, last: number) => string;
}

export function CodeView({ label, text, startLine, citedLines, terms = [], redactedLabel }: CodeViewProps) {
  const pattern = termPattern(terms);
  return (
    <div className="fl-code" role="region" aria-label={label} tabIndex={0}>
      {codeRows(text, startLine).map((row) => {
        if (row.kind === "redacted") {
          return (
            <p key={row.first} className="fl-code-redacted">
              {redactedLabel(row.first, row.last)}
            </p>
          );
        }
        const cited = citedLines && row.number >= citedLines.first && row.number <= citedLines.last;
        return (
          <div key={row.number} className={classes("fl-code-line", cited && "fl-code-cited")}>
            <i>{row.number}</i>
            <span>{pattern ? highlight(row.text, pattern) : row.text}</span>
          </div>
        );
      })}
    </div>
  );
}

export interface DiffLine {
  kind: "added" | "removed" | "context";
  oldNumber?: number;
  newNumber?: number;
  text: string;
}

const DIFF_SIGN = { added: "+", removed: "-", context: " " } as const;

export function DiffView({ label, lines }: { label: string; lines: DiffLine[] }) {
  return (
    <div className="fl-code" role="region" aria-label={label} tabIndex={0}>
      {lines.map((line, index) => (
        <div key={index} className={`fl-code-line fl-code-${line.kind}`}>
          <i>{line.oldNumber}</i>
          <i>{line.newNumber}</i>
          <span>{`${DIFF_SIGN[line.kind]} ${line.text}`}</span>
        </div>
      ))}
    </div>
  );
}

function termPattern(terms: string[]): RegExp | null {
  const escaped = terms.filter(Boolean).map((term) => term.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  return escaped.length > 0 ? new RegExp(`(${escaped.join("|")})`, "gi") : null;
}

function highlight(text: string, pattern: RegExp): ReactNode[] {
  return text.split(pattern).map((part, index) => (index % 2 === 1 ? <mark key={index}>{part}</mark> : part));
}
