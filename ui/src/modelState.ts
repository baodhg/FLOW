import type { Failure } from "./core.ts";
import type { StatusIconState } from "./kit/StatusIcon.tsx";

export type ModelState = { state: "ready" | "loading" } | { state: "unreachable" | "failed"; reason: string };

export interface ModelStatus {
  text: string;
  icon: StatusIconState;
  reason?: string;
}

const STATES: Record<ModelState["state"], ModelStatus> = {
  ready: { text: "Sẵn sàng", icon: "done" },
  loading: { text: "Đang nạp", icon: "current" },
  unreachable: { text: "Không kết nối được", icon: "failed" },
  failed: { text: "Lỗi", icon: "failed" },
};

export function modelStatus({ data, failure }: { data?: ModelState; failure?: Failure }): ModelStatus {
  if (failure) return { ...STATES.failed, reason: failure.error.message };
  if (!data) return { text: "Đang kiểm tra", icon: "idle" };
  return "reason" in data ? { ...STATES[data.state], reason: data.reason } : { ...STATES[data.state] };
}

export const nextCheck = (data?: ModelState): number => (data?.state === "loading" ? 2000 : data?.state === "ready" ? 10_000 : 5000);
