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
