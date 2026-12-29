import type { Check, CheckState, LocalChanges, MergeMethod, PullRequest, PullRequests } from "./core";
import { labels, t } from "./language.ts";

export const METHOD_LABELS: Record<MergeMethod, string> = labels({ squash: "squashAndMerge", merge: "createAMergeCommit", rebase: "rebaseAndMerge" });
export const CHECK_LABELS: Record<Check["state"], string> = labels({ failed: "failed", running: "running", queued: "waiting", cancelled: "cancelled", passed: "passed", skipped: "skipped" });
export const VERDICT_LABELS: Record<string, string> = labels({ approved: "approved", changes_requested: "changesRequested", dismissed: "dismissed", pending: "pending" });
export const REVIEW_LABELS: Record<string, string> = labels({ commented: "reviewed", approved: "approvedPullRequest", changes_requested: "requestedChanges", dismissed: "reviewDismissed", pending: "reviewPending" });
export type PullPhase = PullRequest["state"] | "draft";
export const STATE_LABELS: Record<PullPhase, string> = labels({ draft: "draft", open: "openPullRequest", merged: "merged", closed: "closedPullRequest" });

export const BLOCK_LABELS: Record<string, string> = labels({ dirty: "conflicts", behind: "behindBase", blocked: "blocked", unknown: "githubIsComputing" });

const ORDER = Object.keys(CHECK_LABELS);
const BLOCKERS: Record<string, string> = labels({ blocked: "githubBlocksThisMergeMissingApproval", unknown: "githubIsStillComputingReload" });

export const phaseOf = ({ state, is_draft }: PullRequest): PullPhase => (state === "open" && is_draft ? "draft" : state);

export const sortChecks = (checks: Check[]) => [...checks].sort((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state) || a.name.localeCompare(b.name));

export const isUnfinished = ({ state }: Pick<Check, "state">) => state === "running" || state === "queued";

export function checkProgress(checks: Check[]): { state: Check["state"]; text: string } | undefined {
  const states = new Set(checks.map(({ state }) => state));
  const state = (Object.keys(CHECK_LABELS) as CheckState[]).find((state) => states.has(state));
  const done = checks.filter(({ state }) => state === "passed" || state === "skipped").length;
  return state && { state: state === "queued" ? "running" : state, text: `${done}/${checks.length}` };
}

export function mergeBlocker({ is_draft, merge_state, base }: PullRequest): string | undefined {
  if (is_draft || merge_state === "draft") return t("prIsStillADraft");
  if (merge_state === "dirty") return t("conflictsWithBase", { base });
  if (merge_state === "behind") return t("branchIsMissingNewCommitsFrom", { base });
  return BLOCKERS[merge_state];
}

export function mergeWarnings(pull: PullRequest, local: string | null | undefined): string[] {
  const count = (state: Check["state"]) => pull.checks.filter((check) => check.state === state).length;
  const failed = count("failed");
  const running = pull.checks.filter(isUnfinished).length;
  return [
    ...(failed > 0 ? [t("countChecksFailed", { count: failed })] : []),
    ...(running > 0 ? [t("countChecksRunning", { count: running })] : []),
    ...(pull.review === "changes_requested" ? [t("changesRequestedPullRequest")] : []),
    ...(local && local !== pull.head ? [t("localCommitDiffersFromThePr")] : []),
  ];
}

export function draftOf({ branch, subjects }: Pick<PullRequests, "branch" | "subjects">): { title: string; body: string } {
  return { title: subjects[0] ?? branch, body: subjects.length > 1 ? subjects.map((subject) => `- ${subject}`).join("\n") : "" };
}

export function createBlocker(data: Pick<LocalChanges, "branch" | "upstream" | "ahead"> | undefined, { default_base, branch }: PullRequests, title: string): string | undefined {
  if (!data || data.branch !== branch) return t("branchJustChangedReload");
  if (branch === default_base) return t("youAreOnBranchCreateA", { branch });
  if (!data.upstream || data.ahead > 0) return t("pushTheBranchBeforeCreatingA");
  return title.trim() ? undefined : t("titleIsMissing");
}

export function byWorkflow(checks: Check[]): { workflow: string | null; checks: Check[] }[] {
  const groups = new Map<string | null, Check[]>();
  for (const check of sortChecks(checks)) groups.set(check.workflow, [...(groups.get(check.workflow) ?? []), check]);
  return [...groups].map(([workflow, checks]) => ({ workflow, checks }));
}

export const secondsOf = ({ started_at, completed_at }: Pick<Check, "started_at" | "completed_at">): number | undefined => {
  const taken = Date.parse(completed_at ?? "") - Date.parse(started_at ?? "");
  return taken >= 0 ? Math.round(taken / 1000) : undefined;
};
