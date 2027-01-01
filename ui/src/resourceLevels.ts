import type { Resources } from "./core.ts";

export type Level = "good" | "high" | "danger";

const rising = (high: number, danger: number) => (value: number | null | undefined): Level | undefined => {
  if (value == null) return undefined;
  if (value >= danger) return "danger";
  return value >= high ? "high" : "good";
};

export const processorLevel = rising(60, 85);
export const loadLevel = (load: number, cores: number) => (cores > 0 ? rising(1, 2)(load / cores) : undefined);
export const processorHeatLevel = rising(80, 95);
export const driveHeatLevel = rising(60, 70);
export const volumeLevel = (used: number, total: number) => (total > 0 ? rising(80, 90)((100 * used) / total) : undefined);
export const swapLevel = (used: number, memory: number) => (memory > 0 ? rising(25, 50)((100 * used) / memory) : undefined);
export const latencyLevel = rising(100, 300);
export const jitterLevel = rising(30, 100);

export function driveHealthLevel(health: number | null | undefined, isVerified: boolean | null | undefined): Level | undefined {
  if (isVerified === false) return "danger";
  return health == null ? undefined : rising(80, 90)(100 - health);
}

const PRESSURE: Record<NonNullable<Resources["pressure"]>, Level> = { normal: "good", warning: "high", critical: "danger" };
export const pressureLevel = (pressure: Resources["pressure"]) => (pressure ? PRESSURE[pressure] : undefined);
