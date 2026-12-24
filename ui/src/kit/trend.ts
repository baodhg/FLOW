export type Series = (number | null)[];

export const CHART_WIDTH = 340;
export const CHART_HEIGHT = 92;

export const xOf = (index: number, length: number, slots: number) => ((slots - length + index) / (slots - 1)) * CHART_WIDTH;

export const slotAt = (ratio: number, length: number, slots: number) => {
  const index = Math.round(Math.min(1, Math.max(0, ratio)) * (slots - 1)) - (slots - length);
  return index >= 0 && index < length ? index : null;
};

export function areaPaths(from: Series, to: Series, y: (value: number) => number, slots: number): string[] {
  const paths: string[] = [];
  let run: number[] = [];
  const close = () => {
    if (run.length > 1) {
      const point = (series: Series) => (index: number) => `${xOf(index, to.length, slots).toFixed(1)} ${y(series[index]!).toFixed(1)}`;
      paths.push(`M${run.map(point(to)).join("L")}L${[...run].reverse().map(point(from)).join("L")}Z`);
    }
    run = [];
  };
  to.forEach((value, index) => {
    if (value == null || from[index] == null) close();
    else run.push(index);
  });
  close();
  return paths;
}
