import type { Failure, Success } from "./core.ts";
import type { Step, StepState } from "./kit/StepList.tsx";
import { labels, t } from "./language.ts";

export interface AskCitation {
  path: string;
  start_line: number;
  end_line: number;
  quote: string;
}

export function citationLine(citation: AskCitation, lines: string[]) {
  const { start_line: start, end_line: end, quote } = citation;
  if (start < 1 || end < start || end > lines.length) return undefined;
  const text = lines.slice(start - 1, end).map((line) => line.replaceAll("\t", " ").replace(/[\p{Cc}\u061c\u200e\u200f\u2028-\u202e\u2066-\u2069]/gu, "")).join("\n");
  return text === quote ? start : undefined;
}

export interface AskReport {
  status: "answered" | "insufficient";
  statements: { text: string; citations: AskCitation[] }[];
  missing: string[];
  limits: string[];
  read_steps: number;
  tool_errors: number;
  omitted_results: number;
  shortened_lines: number;
  unverified: string[];
  unverified_reasons: string[][];
  sources: string[];
  searched: string[];
  model: { name: string; runtime: string } | null;
}

export interface AskStep {
  tool: "search" | "grep" | "outline" | "read" | "answer" | "check";
  target: string;
}

export interface ProjectContext {
  rules: number;
  plans: number;
  memory: number;
}

export type AskEvent = { kind: "step"; step: AskStep } | { kind: "complete"; answer: Success<AskReport>; project: ProjectContext } | { kind: "cancelled" };

export interface AskEntry {
  id: string;
  question: string;
  worktree: string;
  place: string;
  startedAt: number;
  endedAt?: number;
  steps: (AskStep & { at: number })[];
  state: "running" | "answered" | "insufficient" | "failed" | "cancelled";
  answer?: Success<AskReport>;
  project?: ProjectContext;
  failure?: Failure;
}

const STEPS: Record<AskStep["tool"], string> = labels({
  search: "search",
  grep: "exactSearch",
  outline: "viewDeclaration",
  read: "read",
  answer: "writeTheAnswer",
  check: "verifyCitations",
});

const REASONS: Record<string, string> = labels({
  unknown_source: "fileIsNotInWhatWas",
  reversed_range: "lineRangeIsReversed",
  line_out_of_range: "lineIsOutsideWhatWasRead",
  range_too_long: "citationIsTooLong",
  empty_evidence: "citedLineIsEmpty",
  missing_evidence: "noCitation",
  not_answered: "modelReportedItCannotAnswer",
  check_budget: "notEnoughRoomToVerify",
  empty_reason: "verificationGaveNoReason",
  incomplete_statement: "sentenceIsCutOff",
  unsupported_claim: "citedLinesDoNotSupportThis",
});

const LIMITS: Record<string, string> = labels({
  read_limit: "outOfReads",
  turn_limit: "outOfModelCalls",
  context_budget: "contextIsFull",
  citation_repairs: "outOfCitationFixes",
  review_repair: "outOfFixesAfterVerification",
  audit_budget: "notEnoughRoomToVerify",
});

export const reasonNames = (codes: string[]): string => codes.map((code) => REASONS[code] ?? code).join(", ");
export const limitName = (code: string): string => LIMITS[code] ?? code;

export function elapsed(from: number, to: number): string {
  const seconds = Math.max(0, Math.round((to - from) / 1000));
  return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, "0")}s`;
}

export function applyEvent(entry: AskEntry, event: AskEvent, now: number): AskEntry {
  if (entry.state !== "running") return entry;
  if (event.kind === "step") return { ...entry, steps: [...entry.steps, { ...event.step, at: now }] };
  if (event.kind === "cancelled") return { ...entry, state: "cancelled", endedAt: now };
  return { ...entry, state: event.answer.data.status, answer: event.answer, project: event.project, endedAt: now };
}

export const projectFacts = (project?: ProjectContext): [string, number][] =>
  ([[t("projectRules"), project?.rules ?? 0], [t("plans"), project?.plans ?? 0], [t("memory"), project?.memory ?? 0]] satisfies [string, number][]).filter(([, amount]) => amount > 0);

const LAST_STEP: Record<AskEntry["state"], StepState> = { running: "current", answered: "done", insufficient: "done", failed: "failed", cancelled: "waiting" };

export const toSteps = ({ steps, state, startedAt, endedAt }: AskEntry): Step[] =>
  steps.length === 0
    ? [{ id: "0", label: t("readRepo"), state: LAST_STEP[state] }]
    : steps.map((step, index) => {
        const isFile = step.tool === "read" || step.tool === "outline";
        const end = steps[index + 1]?.at ?? endedAt;
        return {
          id: String(index),
          label: STEPS[step.tool],
          target: isFile ? step.target.split("/").at(-1) : step.target,
          targetTip: isFile ? step.target : undefined,
          detail: end === undefined ? undefined : elapsed(index === 0 ? startedAt : step.at, end),
          state: index === steps.length - 1 ? LAST_STEP[state] : "done",
        };
      });

export interface AskHistory {
  entries: AskEntry[];
  draft: string;
}

export const askScope = (root: string | undefined, worktree: string) => JSON.stringify([root, worktree]);

export function updateAsk(all: ReadonlyMap<string, AskHistory>, scope: string, change: (state: AskHistory) => AskHistory) {
  const next = change(all.get(scope) ?? { entries: [], draft: "" });
  const history = new Map(all);
  if (next.entries.length || next.draft) history.set(scope, next);
  else history.delete(scope);
  return history;
}

export function askActivity(all: ReadonlyMap<string, AskHistory>, scope: string) {
  for (const [key, { entries }] of all) {
    const active = entries.findLast((entry) => entry.state === "running");
    if (active) return key === scope
      ? { running: active, busyElsewhere: undefined }
      : { running: undefined, busyElsewhere: active.place };
  }
  return { running: undefined, busyElsewhere: undefined };
}
