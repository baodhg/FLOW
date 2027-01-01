import { useLayoutEffect, useRef } from "react";
import type { PointerEvent } from "react";
import { animate } from "motion/mini";
import { LIVE_HEIGHT, LIVE_WIDTH, liveShapes, liveX, nearestAge, slideOf } from "./live";
import { isMotionReduced } from "./motion";
import type { Series } from "./trend";

export interface LiveArea {
  from: Series;
  to: Series;
  tone: "strong" | "soft" | "second" | "wash";
}

interface LiveChartProps {
  label: string;
  areas: LiveArea[];
  ages: number[];
  newestAt: number;
  range: [number, number];
  span: number;
  step: number;
  limitLabel: string;
  lowLabel?: string;
  startLabel: string;
  stepLabel?: string;
  pointLabel: string;
  selected: number | null;
  onSelect: (index: number | null) => void;
}

function useSlide(newestAt: number, span: number) {
  const layer = useRef<HTMLDivElement>(null);
  const shown = useRef<{ at: number; span: number }>(undefined);
  useLayoutEffect(() => {
    const before = shown.current;
    shown.current = { at: newestAt, span };
    const slide = before?.span === span ? slideOf(before.at, newestAt, span) : undefined;
    const node = layer.current;
    if (!node || !slide || isMotionReduced(node)) return;
    const moving = animate(node, { transform: [`translateX(${slide.percent}%)`, "translateX(0%)"] }, { duration: slide.seconds, ease: "linear" });
    return () => moving.cancel();
  }, [newestAt, span]);
  return layer;
}

export function LiveChart({ label, areas, ages, newestAt, range, span, step, limitLabel, lowLabel, startLabel, stepLabel, pointLabel, selected, onSelect }: LiveChartProps) {
  const layer = useSlide(newestAt, span);
  const [low, high] = range;
  const y = (value: number) => LIVE_HEIGHT - ((value - low) / (high - low || 1)) * (LIVE_HEIGHT - 6);
  const follow = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    onSelect(nearestAge(ages, (event.clientX - box.left) / box.width, span, step));
  };
  return (
    <figure className="fl-live" aria-label={label}>
      <div className="fl-live-plot" onPointerMove={follow} onPointerLeave={() => onSelect(null)}>
        <div className="fl-live-grid" aria-hidden="true">
          <i />
          <i />
          <i />
        </div>
        <div ref={layer} className="fl-live-layer">
          <svg viewBox={`0 0 ${LIVE_WIDTH} ${LIVE_HEIGHT}`} preserveAspectRatio="none" aria-hidden="true">
            {areas.flatMap((area, index) =>
              liveShapes(ages, area.from, area.to, y, span, step).map(({ fill, edge }, part) => (
                <g key={`${index}-${part}`} data-tone={area.tone}>
                  <path d={fill} />
                  <path d={edge} data-edge="" />
                </g>
              )),
            )}
            {low < 0 && <line x1={0} x2={LIVE_WIDTH} y1={y(0)} y2={y(0)} />}
          </svg>
          {selected !== null && <u className="fl-live-cursor" style={{ left: `${(100 * liveX(ages[selected] ?? 0, span)) / LIVE_WIDTH}%` }} />}
        </div>
        <span>{limitLabel}</span>
        {lowLabel && <span data-limit="low">{lowLabel}</span>}
      </div>
      <figcaption>
        <span>{startLabel}</span>
        {stepLabel && <span>{stepLabel}</span>}
        <span>{pointLabel}</span>
      </figcaption>
    </figure>
  );
}

export function Sparkline({ values, ages, newestAt, limit, span, step }: { values: Series; ages: number[]; newestAt: number; limit: number; span: number; step: number }) {
  const layer = useSlide(newestAt, span);
  const y = (value: number) => LIVE_HEIGHT - (Math.min(limit, value) / (limit || 1)) * (LIVE_HEIGHT - 8);
  const zeros = values.map(() => 0);
  return (
    <span className="fl-spark" aria-hidden="true">
      <span ref={layer}>
        <svg viewBox={`0 0 ${LIVE_WIDTH} ${LIVE_HEIGHT}`} preserveAspectRatio="none">
          {liveShapes(ages, zeros, values, y, span, step).map(({ fill, edge }, part) => (
            <g key={part}>
              <path d={fill} />
              <path d={edge} data-edge="" />
            </g>
          ))}
        </svg>
      </span>
    </span>
  );
}
