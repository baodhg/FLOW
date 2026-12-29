import type { Failure } from "./core.ts";
import { t } from "./language.ts";

export type ModelState = { state: "ready" | "loading" } | { state: "unreachable" | "failed"; reason: string };

export type ModelMarkState = ModelState["state"] | "checking";

export interface ModelStatus {
  text: string;
  mark: ModelMarkState;
  reason?: string;
}

const STATES: Record<ModelState["state"], ModelStatus> = {
  ready: { get text() { return t("ready"); }, mark: "ready" },
  loading: { get text() { return t("loading"); }, mark: "loading" },
  unreachable: { get text() { return t("cannotConnect"); }, mark: "unreachable" },
  failed: { get text() { return t("error"); }, mark: "failed" },
};

export function modelStatus({ data, failure }: { data?: ModelState; failure?: Failure }): ModelStatus {
  if (failure) return { ...STATES.failed, reason: failure.error.message };
  if (!data) return { text: t("checking"), mark: "checking" };
  return "reason" in data ? { ...STATES[data.state], reason: data.reason } : { ...STATES[data.state] };
}

export const nextCheck = (data?: ModelState): number => (data?.state === "loading" ? 2000 : data?.state === "ready" ? 10_000 : 5000);
