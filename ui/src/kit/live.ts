import type { Series } from "./trend";

export const LIVE_WIDTH = 1000;
export const LIVE_HEIGHT = 100;
const GAP_STEPS = 1.9;

export interface LiveShape {
  fill: string;
  edge: string;
}

export const liveX = (age: number, span: number) => LIVE_WIDTH * (1 - age / span);

export function liveShapes(ages: number[], from: Series, to: Series, y: (value: number) => number, span: number, step: number): LiveShape[] {
  const shapes: LiveShape[] = [];
  let run: number[] = [];
  const close = () => {
    if (run.length > 1) {
      const line = (series: Series, order: number[]) => order.map((index) => `${liveX(ages[index]!, span).toFixed(2)} ${y(series[index]!).toFixed(2)}`).join("L");
      const edge = `M${line(to, run)}`;
      shapes.push({ edge, fill: `${edge}L${line(from, [...run].reverse())}Z` });
    }
    run = [];
  };
  ages.forEach((age, index) => {
    if (to[index] == null || from[index] == null) return;
    const before = run.at(-1);
    if (before !== undefined && ages[before]! - age > GAP_STEPS * step) close();
    run.push(index);
  });
  close();
  return shapes;
}

export function nearestAge(ages: number[], ratio: number, span: number, step: number): number | null {
  const wanted = (1 - ratio) * span;
  let best: number | null = null;
  ages.forEach((age, index) => {
    if (best === null || Math.abs(age - wanted) < Math.abs(ages[best]! - wanted)) best = index;
  });
  return best !== null && Math.abs(ages[best]! - wanted) <= GAP_STEPS * step ? best : null;
}

export const slideOf = (before: number | undefined, now: number, span: number): { percent: number; seconds: number } | undefined => {
  const seconds = before === undefined ? 0 : (now - before) / 1000;
  const percent = (100 * seconds) / span;
  return seconds > 0 && percent <= 10 ? { percent, seconds } : undefined;
};
