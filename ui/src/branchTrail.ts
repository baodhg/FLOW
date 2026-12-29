import type { BranchStatus, CompareMode, LabeledDiff, WorktreeChoice } from "./core";
import { labels, t } from "./language.ts";

export interface ListedBranch {
  name: string;
  isNew: boolean;
}

export interface BranchGroups {
  passed: ListedBranch[];
  others: ListedBranch[];
}

const DETACHED = "HEAD";
export const SHA = /^[0-9a-f]{40}([0-9a-f]{24})?$/;

export const COMPARE_LABELS: Record<CompareMode, string> = labels({ since_start: "sinceStart", against_base: "compareWithBaseBranch", uncommitted: "uncommitted" });

export const pendingCount = (worktree: WorktreeChoice, status: BranchStatus | undefined): number =>
  status?.current ? status.changed_files : worktree.changed + worktree.untracked;

const named = (branch: string | null): string => branch ?? DETACHED;
const target = (name: string): string => (SHA.test(name) ? name.slice(0, 7) : name);
const counted = (name: string, commits: number): string => (commits === 0 ? name : `${name} (${commits < 0 ? "−" : ""}${Math.abs(commits)})`);

export function trailSteps({ start, current, trail }: BranchStatus, shorten = (branch: string) => branch): string[] {
  if (!start) return [];
  const first = shorten(named(start.branch));
  if (!trail) {
    const now = current && shorten(named(current.branch));
    return now && now !== first ? [first, now] : [first];
  }
  const shown: string[] = [];
  let name = first;
  for (const step of trail.steps) {
    const to = shorten(named(step.to_branch));
    const isStill = step.operation === "checkout" && step.from_branch === step.to_branch && step.commits_on_from === 0;
    if (isStill) continue;
    shown.push(counted(name, step.commits_on_from));
    name = step.operation === "rebase" ? (step.onto === null ? "rebase" : t("rebaseOntoTarget", { target: target(step.onto) })) : to;
  }
  return [...shown, counted(name, trail.current_branch_commits)];
}

export const trailText = (status: BranchStatus, shorten?: (branch: string) => string): string => trailSteps(status, shorten).join(" → ");
export const hasMoved = (status: BranchStatus): boolean => trailSteps(status).length > 1;
export const needsTrail = (status: BranchStatus): boolean => hasMoved(status) || status.error !== null || (status.trail?.unrecognized_entries ?? 0) > 0;

export function listedBranches({ start, current, trail }: BranchStatus): BranchGroups {
  if (!trail) return { passed: [], others: [] };
  const passed = new Set([start?.branch, current?.branch, ...trail.steps.flatMap((step) => [step.from_branch, step.to_branch])]);
  const branches = [...trail.new_branches.map(({ name }) => ({ name, isNew: true })), ...trail.changed_branches.map(({ name }) => ({ name, isNew: false }))];
  return { passed: branches.filter(({ name }) => passed.has(name)), others: branches.filter(({ name }) => !passed.has(name)) };
}

export function versionOf(status: BranchStatus | undefined, branch?: string): string {
  if (!status) return "";
  if (branch === undefined) return `${status.current?.head}:${status.changed_files}`;
  const heads = [...(status.trail?.new_branches ?? []), ...(status.trail?.changed_branches ?? [])];
  return heads.find(({ name }) => name === branch)?.head ?? "";
}

export const compareModes = (hasStart: boolean, branch?: string): CompareMode[] => [
  ...(hasStart ? (["since_start"] as const) : []),
  "against_base",
  ...(branch === undefined ? (["uncommitted"] as const) : []),
];

export function baseName({ mode, fallback_reason, report }: LabeledDiff): string {
  if (mode !== "since_start") return report.base_branch;
  return fallback_reason === null ? t("atStart") : "merge-base";
}
