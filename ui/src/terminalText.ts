import { currentLocale, t } from "./language.ts";

const MUTED = "\x1b[0;90m";
const RED = "\x1b[0;31m";
const RESET = "\x1b[0m";
const UNITS = ["B", "KB", "MB", "GB"];

export function tabNames(processes: string[]): string[] {
  const used = new Map<string, number>();
  return processes.map((process) => {
    const count = (used.get(process) ?? 0) + 1;
    used.set(process, count);
    return count === 1 ? process : `${process} ${count}`;
  });
}

export function exitText(code: number | null, signal: string | null): string {
  if (signal) return t("processStoppedSignalSignal", { signal: printable(signal) });
  return t("processExitedCode", { code: code === null ? t("unknownCode") : t("codeCode", { code }) });
}

export function exitLine(code: number | null, signal: string | null): string {
  return `${MUTED}${exitText(code, signal)}${RESET}`;
}

export function failureLine(message: string, causes: string[]): string {
  return `${RED}${[message, ...causes].map(printable).join(" → ")}${RESET}`;
}

export function byteSize(bytes: number): string {
  const power = Math.min(UNITS.length - 1, Math.floor(Math.log2(Math.max(1, bytes)) / 10));
  return `${(bytes / 1024 ** power).toLocaleString(currentLocale(), { maximumFractionDigits: 1 })} ${UNITS[power]}`;
}

function printable(text: string): string {
  return text.replace(/\p{Cc}+/gu, " ");
}
