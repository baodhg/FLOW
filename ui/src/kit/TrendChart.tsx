import type { PointerEvent } from "react";
import { CHART_HEIGHT, CHART_WIDTH, areaPaths, slotAt, xOf } from "./trend";
import type { Series } from "./trend";

export interface TrendArea {
  from: Series;
  to: Series;
  tone: "strong" | "soft" | "second" | "wash";
}

interface TrendChartProps {
  label: string;
  areas: TrendArea[];
  range: [number, number];
  slots: number;
  limitLabel: string;
  lowLabel?: string;
  startLabel: string;
  pointLabel: string;
  selected: number | null;
  onSelect: (index: number | null) => void;
}

export function TrendChart({ label, areas, range, slots, limitLabel, lowLabel, startLabel, pointLabel, selected, onSelect }: TrendChartProps) {
  const [low, high] = range;
  const length = areas[0]?.to.length ?? 0;
  const y = (value: number) => CHART_HEIGHT - 2 - ((value - low) / (high - low)) * (CHART_HEIGHT - 6);
  const follow = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    onSelect(slotAt((event.clientX - box.left) / box.width, length, slots));
  };
  return (
    <figure className="fl-trend" aria-label={label}>
      <div className="fl-trend-plot" onPointerMove={follow} onPointerLeave={() => onSelect(null)}>
        <svg viewBox={`0 0 ${CHART_WIDTH} ${CHART_HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
          {areas.flatMap((area, index) =>
            areaPaths(area.from, area.to, y, slots).map((path, part) => <path key={`${index}-${part}`} d={path} data-tone={area.tone} />),
          )}
          {low < 0 && <line x1={0} x2={CHART_WIDTH} y1={y(0)} y2={y(0)} />}
          {selected !== null && <line data-cursor="" x1={xOf(selected, length, slots)} x2={xOf(selected, length, slots)} y1={0} y2={CHART_HEIGHT} />}
        </svg>
        <span>{limitLabel}</span>
        {lowLabel && <span data-limit="low">{lowLabel}</span>}
      </div>
      <figcaption>
        <span>{startLabel}</span>
        <span>{pointLabel}</span>
      </figcaption>
    </figure>
  );
}
