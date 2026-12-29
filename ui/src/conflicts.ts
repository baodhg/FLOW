import type { ConflictEnd, ConflictHunk, PendingOperation, ShownConflicts, Solution, Take } from "./core";
import { t } from "./language.ts";

const NAMES: Record<PendingOperation, string> = { merge: "Merge", rebase: "Rebase", cherry_pick: "Cherry-pick", revert: "Revert" };

export const shortCommit = (commit: string | null) => commit?.slice(0, 7);

const nameOf = ({ branch, commit }: ConflictEnd, fallback: string) => branch ?? shortCommit(commit) ?? fallback;

export const headline = ({ operation, current, incoming }: ShownConflicts) => ({ name: operation ? NAMES[operation] : "Stash", from: nameOf(incoming, "stash"), to: nameOf(current, "HEAD") });

export function takenText({ current, incoming }: ConflictHunk, take: Take | undefined) {
  if (!take) return "";
  if (take.kind === "text") return take.text;
  const lines = [...(take.kind === "incoming" ? [] : current.lines), ...(take.kind === "current" ? [] : incoming.lines)];
  return lines.join("\n");
}

export function takenSource({ current, incoming }: ConflictHunk, take: Take | undefined) {
  if (take?.kind !== "both") return take?.kind;
  if (current.lines.length === 0) return "incoming";
  return incoming.lines.length === 0 ? "current" : "both";
}

export function solutionOf(total: number, takes: (Take | undefined)[]): Solution | undefined {
  const chosen = Array.from({ length: total }, (_, index) => takes[index]);
  return chosen.every((take) => take !== undefined) ? { kind: "hunks", takes: chosen } : undefined;
}

export function conflictRequest(list: ShownConflicts, paths: string[]) {
  const { name } = headline(list);
  const side = (end: ConflictEnd) => [end.branch ?? t("branchUnknown"), end.commit && `(${shortCommit(end.commit)})`].filter(Boolean).join(" ");
  return t("resolveConflictsRequest", { operation: name.toLowerCase(), files: paths.map((path) => `- ${path}`).join("\n"), current: side(list.current), incoming: side(list.incoming) });
}
