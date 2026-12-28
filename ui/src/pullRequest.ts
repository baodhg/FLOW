import type { Check, CheckState, LocalChanges, MergeMethod, PullRequest, PullRequests } from "./core";

export const METHOD_LABELS: Record<MergeMethod, string> = { squash: "Squash và merge", merge: "Tạo commit merge", rebase: "Rebase và merge" };
export const CHECK_LABELS: Record<Check["state"], string> = { failed: "Hỏng", running: "Đang chạy", queued: "Đang chờ", cancelled: "Đã huỷ", passed: "Đạt", skipped: "Bỏ qua" };
export const VERDICT_LABELS: Record<string, string> = { approved: "Đã duyệt", changes_requested: "Yêu cầu sửa", dismissed: "Đã gỡ duyệt", pending: "Chưa gửi" };
export const REVIEW_LABELS: Record<string, string> = { commented: "đã review", approved: "đã duyệt", changes_requested: "yêu cầu sửa", dismissed: "review đã gỡ", pending: "review chưa gửi" };
export type PullPhase = PullRequest["state"] | "draft";
export const STATE_LABELS: Record<PullPhase, string> = { draft: "Nháp", open: "Đang mở", merged: "Đã merge", closed: "Đã đóng" };

export const BLOCK_LABELS: Record<string, string> = { dirty: "Xung đột", behind: "Sau nhánh nhận", blocked: "Chưa đủ điều kiện", unknown: "GitHub đang tính" };

const ORDER = Object.keys(CHECK_LABELS);
const BLOCKERS: Record<string, string> = { blocked: "GitHub chưa cho merge: thiếu duyệt hoặc check bắt buộc", unknown: "GitHub đang tính, hãy đọc lại" };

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
  if (is_draft || merge_state === "draft") return "PR còn là bản nháp";
  if (merge_state === "dirty") return `Xung đột với ${base}`;
  if (merge_state === "behind") return `Nhánh chưa có commit mới của ${base}`;
  return BLOCKERS[merge_state];
}

export function mergeWarnings(pull: PullRequest, local: string | null | undefined): string[] {
  const count = (state: Check["state"]) => pull.checks.filter((check) => check.state === state).length;
  const failed = count("failed");
  const running = pull.checks.filter(isUnfinished).length;
  return [
    ...(failed > 0 ? [`${failed} check hỏng`] : []),
    ...(running > 0 ? [`${running} check đang chạy`] : []),
    ...(pull.review === "changes_requested" ? ["có yêu cầu sửa"] : []),
    ...(local && local !== pull.head ? ["commit tại máy khác PR"] : []),
  ];
}

export function draftOf({ branch, subjects }: Pick<PullRequests, "branch" | "subjects">): { title: string; body: string } {
  return { title: subjects[0] ?? branch, body: subjects.length > 1 ? subjects.map((subject) => `- ${subject}`).join("\n") : "" };
}

export function createBlocker(data: Pick<LocalChanges, "branch" | "upstream" | "ahead"> | undefined, { default_base, branch }: PullRequests, title: string): string | undefined {
  if (!data || data.branch !== branch) return "Nhánh vừa đổi, hãy đọc lại";
  if (branch === default_base) return `Đang đứng ở ${branch}, hãy tạo nhánh trước`;
  if (!data.upstream || data.ahead > 0) return "Push nhánh trước khi tạo PR";
  return title.trim() ? undefined : "Chưa có tiêu đề";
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
