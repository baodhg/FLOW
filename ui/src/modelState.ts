import type { Failure } from "./core.ts";

export type ModelState = { state: "ready" | "loading" } | { state: "unreachable" | "failed"; reason: string };

export type ModelMarkState = ModelState["state"] | "checking";

export interface ModelStatus {
  text: string;
  mark: ModelMarkState;
  reason?: string;
}

const STATES: Record<ModelState["state"], ModelStatus> = {
  ready: { text: "Sẵn sàng", mark: "ready" },
  loading: { text: "Đang nạp", mark: "loading" },
  unreachable: { text: "Không kết nối được", mark: "unreachable" },
  failed: { text: "Lỗi", mark: "failed" },
};

export function modelStatus({ data, failure }: { data?: ModelState; failure?: Failure }): ModelStatus {
  if (failure) return { ...STATES.failed, reason: failure.error.message };
  if (!data) return { text: "Đang kiểm tra", mark: "checking" };
  return "reason" in data ? { ...STATES[data.state], reason: data.reason } : { ...STATES[data.state] };
}

export const nextCheck = (data?: ModelState): number => (data?.state === "loading" ? 2000 : data?.state === "ready" ? 10_000 : 5000);
