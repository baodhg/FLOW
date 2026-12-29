import { EXCERPT_LINES } from "./agentWorkflow.ts";
import type { ContextAttachment } from "./agentWorkflow.ts";
import type { Check, CheckLog, LogLine } from "./core";
import { count } from "./format.ts";
import { t } from "./language.ts";
import { isUnfinished } from "./pullRequest.ts";

export const hasLog = (check: Check): check is Check & { page: string } => check.page !== null && check.steps.length > 0 && !isUnfinished(check);

export const lineText = ({ kind, text, omitted }: LogLine): string => (kind === "redacted" ? `[${t("redacted")}]` : omitted > 0 ? `${text} … ${t("countMoreCharacters", { count: count(omitted) })}` : text);

export function logText({ lines, omitted_before, omitted_after }: CheckLog): string {
  return [
    ...(omitted_before > 0 ? [t("countEarlierLinesNotShown", { count: count(omitted_before) })] : []),
    ...lines.map(lineText),
    ...(omitted_after > 0 ? [t("countLaterLinesNotShown", { count: count(omitted_after) })] : []),
  ].join("\n");
}

export const lastError = ({ lines }: CheckLog): number => lines.findLastIndex(({ kind }) => kind === "error");

const sentText = ({ kind, text, omitted }: LogLine): string => (kind === "redacted" ? "[redacted]" : omitted > 0 ? `${text} … ${omitted} more characters` : text);

export function logContext(worktree: string, check: Check, head: string, log: CheckLog): ContextAttachment {
  const end = lastError(log) + 1 || log.lines.length;
  const start = Math.max(0, end - EXCERPT_LINES);
  return {
    worktree,
    label: `CI log ${check.workflow ? `${check.workflow} / ` : ""}${check.name} @ ${head.slice(0, 7)}`,
    first: log.omitted_before + start + 1,
    lines: log.lines.slice(start, end).map(sentText),
    omitted: log.omitted_before + start + (log.lines.length - end) + log.omitted_after,
  };
}
