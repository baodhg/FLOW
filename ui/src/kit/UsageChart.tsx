import { useId, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { clamp } from "./classes";

export type UsageShape = "dots" | "columns" | "waves";

export interface UsageSlot {
  label: string;
  name: string;
  values: number[];
  total: number;
  before: number | null;
  isAhead: boolean;
}

interface UsageChartProps {
  label: string;
  shape: UsageShape;
  slots: UsageSlot[];
  parts: { id: string; label: string }[];
  now?: { at: number; label: string };
  format: (value: number) => string;
  step: (most: number, count: number) => number;
  dots: (values: number[], unit: number) => number[];
  beforeLabel: string;
  totalLabel: string;
  height?: number;
}

const TOP = 60;
const FOOT = 24;
const LEFT = 40;
const RIGHT = 12;
const TIP = 176;

export const toneOf = (index: number, count: number) => (count === 1 ? 2 : count === 2 ? [2, 4][index]! : index + 1);

export function UsageChart({ label, shape, slots, parts, now, format, step, dots, beforeLabel, totalLabel, height = 288 }: UsageChartProps) {
  const root = useRef<HTMLDivElement>(null);
  const id = useId();
  const [width, setWidth] = useState(0);
  const [picked, setPicked] = useState<number | null>(null);

  useLayoutEffect(() => {
    const node = root.current;
    if (!node) return;
    const measure = () => setWidth(node.clientWidth);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);

  const floor = height - FOOT;
  const band = Math.max(0, width - LEFT - RIGHT) / slots.length;
  const most = Math.max(1, ...slots.map((slot) => Math.max(slot.total, slot.isAhead ? (slot.before ?? 0) : 0)));
  const plot = floor - TOP;
  const middle = (index: number) => LEFT + band * (index + 0.5);

  const dotGap = Math.max(3, Math.min(band * 0.8, 8.5));
  const across = Math.max(1, Math.min(4, Math.floor((band * 0.8) / dotGap)));
  const unit = most / (Math.max(1, Math.floor(plot / dotGap)) * across);
  const tick = step(most, 4);
  const y = (value: number) => floor - (value / most) * plot;
  const ticks = Array.from({ length: Math.floor(most / tick) }, (_, index) => (index + 1) * tick).filter((value) => y(value) >= TOP - 1);
  const peak = slots.reduce((best, slot, index) => (slot.total > (slots[best]?.total ?? 0) ? index : best), 0);

  const labelEvery = Math.ceil(slots.length / Math.max(1, Math.floor((width - LEFT) / 46)));
  const every = slots.length === 24 ? [3, 6, 12].find((size) => size >= labelEvery) ?? 12 : labelEvery;

  const pick = (index: number) => setPicked(clamp(index, 0, slots.length - 1));
  const follow = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    pick(Math.floor((event.clientX - box.left - LEFT) / band));
  };
  const move = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") setPicked(null);
    const next = { ArrowRight: (picked ?? -1) + 1, ArrowLeft: (picked ?? slots.length) - 1, Home: 0, End: slots.length - 1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    pick(next);
  };

  const active = picked === null ? undefined : slots[picked];
  const describe = (slot: UsageSlot) =>
    slot.isAhead ? `${slot.name}: ${beforeLabel} ${format(slot.before ?? 0)}` : `${slot.name}: ${totalLabel} ${format(slot.total)}, ${parts.map((part, index) => `${part.label} ${format(slot.values[index] ?? 0)}`).join(", ")}`;

  const nowX = now && LEFT + band * now.at;
  const peakSlot = slots[peak];
  const showsPeak = picked === null && peakSlot && peakSlot.total > 0 && width > 0;
  const peakX = clamp(middle(peak), LEFT + 46, Math.max(LEFT + 46, (nowX !== undefined && nowX > middle(peak) ? nowX - 8 : width - RIGHT) - 46));

  return (
    <div className="fl-usage-chart">
      <div
        ref={root}
        className="fl-usage-plot"
        role="group"
        tabIndex={0}
        aria-label={label}
        aria-describedby={`${id}-value`}
        style={{ height }}
        onPointerMove={follow}
        onPointerDown={follow}
        onPointerLeave={() => setPicked(null)}
        onBlur={() => setPicked(null)}
        onKeyDown={move}
      >
        {width > 0 && (
          <svg width={width} height={height} aria-hidden="true">
            <defs>
              <pattern id={`${id}-hatch`} width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                <path className="fl-usage-hatch" d="M0 0V5" />
              </pattern>
            </defs>
            {ticks.map((value) => (
              <g key={value} className="fl-usage-tick">
                <line x1={LEFT} x2={width - RIGHT} y1={y(value)} y2={y(value)} />
                <text x={LEFT - 8} y={y(value) + 4} textAnchor="end">{format(value)}</text>
              </g>
            ))}
            {picked !== null && <rect className="fl-usage-band" x={LEFT + band * picked} width={band} y={26} height={floor - 26} rx={Math.min(6, band / 2)} />}
            <g key={`${shape}-${slots.length}-${parts.map((part) => part.id).join()}`} data-shape={shape}>
              {shape === "dots" && <Dots {...{ slots, parts, dots, unit, dotGap, across, floor, middle }} />}
              {shape === "columns" && <Columns {...{ slots, parts, y, floor, band, middle, hatch: `url(#${id}-hatch)` }} />}
              {shape === "waves" && <Waves {...{ slots, parts, y, floor, middle }} />}
            </g>
            <line className="fl-usage-floor" x1={LEFT} x2={width - RIGHT} y1={floor + 0.5} y2={floor + 0.5} />
            {slots.map((slot, index) =>
              index % every === 0 ? (
                <text key={slot.name} className="fl-usage-label" x={middle(index)} y={height - 5} textAnchor="middle">{slot.label}</text>
              ) : null,
            )}
            {nowX !== undefined && <line className="fl-usage-now" x1={nowX} x2={nowX} y1={24} y2={floor} />}
          </svg>
        )}
        {now && nowX !== undefined && width > 0 && (
          <span className="fl-usage-chip" data-now="" style={{ left: clamp(nowX, LEFT + 26, width - 34) }}>
            {now.label}
          </span>
        )}
        {showsPeak && (
          <span className="fl-usage-chip" style={{ left: peakX, top: y(peakSlot.total) - 34 }}>
            {peakSlot.name} <b>{format(peakSlot.total)}</b>
          </span>
        )}
        {active && (
          <div className="fl-usage-tip" style={{ left: middle(picked!) + TIP + 18 > width ? Math.max(0, middle(picked!) - TIP - 14) : middle(picked!) + 14, width: TIP }}>
            <header>
              {active.name}
              <b>{format(active.isAhead ? (active.before ?? 0) : active.total)}</b>
            </header>
            {active.isAhead ? (
              <p><span>{beforeLabel}</span></p>
            ) : (
              parts.map((part, index) => (
                <p key={part.id}>
                  <i data-tone={toneOf(index, parts.length)} />
                  <span>{part.label}</span>
                  <b>{format(active.values[index] ?? 0)}</b>
                </p>
              ))
            )}
          </div>
        )}
        <span id={`${id}-value`} className="fl-hidden" aria-live="polite">{active ? describe(active) : ""}</span>
      </div>
    </div>
  );
}

interface ShapeProps {
  slots: UsageSlot[];
  parts: { id: string }[];
  floor: number;
  middle: (index: number) => number;
}

function Dots({ slots, parts, dots, unit, dotGap, across, floor, middle }: ShapeProps & { dots: UsageChartProps["dots"]; unit: number; dotGap: number; across: number }) {
  const radius = dotGap * 0.39;
  return slots.map((slot, index) => {
    const tones = slot.isAhead
      ? Array.from({ length: Math.round((slot.before ?? 0) / unit) }, () => 0)
      : dots(slot.values, unit).flatMap((amount, part) => Array.from({ length: Math.max(0, amount) }, () => toneOf(part, parts.length)));
    return (
      <g key={slot.name} data-grow="" style={{ animationDelay: `${index * 9}ms` }}>
        {tones.length === 0 && <circle data-tone="none" cx={middle(index)} cy={floor - dotGap / 2} r={Math.min(1.5, radius)} />}
        {tones.map((tone, order) => (
          <circle key={order} data-tone={tone || "before"} cx={middle(index) + ((order % across) - (across - 1) / 2) * dotGap} cy={floor - dotGap * (Math.floor(order / across) + 0.5)} r={tone ? radius : radius - 0.4} />
        ))}
      </g>
    );
  });
}

function Columns({ slots, parts, y, floor, band, middle, hatch }: ShapeProps & { y: (value: number) => number; band: number; hatch: string }) {
  const front = Math.min(22, band * 0.6);
  const depth = Math.min(8, band * 0.26);
  const rise = depth * 0.62;
  const block = (left: number, high: number, low: number, tone: number | "before") => {
    const right = left + front;
    const face = `M${left} ${low}V${high}H${right}V${low}Z`;
    return (
      <g key={`${tone}-${high}`} data-tone={tone}>
        <path data-side="" d={`M${right} ${low}V${high}l${depth} ${-rise}V${low - rise}Z`} />
        <path data-cap="" d={`M${left} ${high}l${depth} ${-rise}h${front}l${-depth} ${rise}Z`} />
        <path data-face="" d={face} />
        {tone === "before" && <path d={face} style={{ fill: hatch, stroke: "none" }} />}
      </g>
    );
  };
  return slots.map((slot, index) => {
    const left = middle(index) - (front + depth) / 2;
    if (slot.isAhead) {
      const high = y(slot.before ?? 0);
      return (
        <g key={slot.name} data-grow="" style={{ animationDelay: `${index * 9}ms` }}>
          {floor - high > 0.5 && block(left, high, floor, "before")}
        </g>
      );
    }
    let below = 0;
    return (
      <g key={slot.name} data-grow="" style={{ animationDelay: `${index * 9}ms` }}>
        {slot.values.map((value, part) => {
          const low = y(below);
          below += value;
          return value > 0 ? block(left, y(below), low, toneOf(part, parts.length)) : null;
        })}
      </g>
    );
  });
}

function Waves({ slots, parts, y, floor, middle }: ShapeProps & { y: (value: number) => number }) {
  const known = slots.filter((slot) => !slot.isAhead);
  const curve = (points: [number, number][]) =>
    points.map(([x, high], index) => {
      const last = points[index - 1];
      if (!last) return `M${x} ${high}`;
      const half = (x - last[0]) / 2;
      return `C${last[0] + half} ${last[1]} ${x - half} ${high} ${x} ${high}`;
    }).join("");
  const layers = parts.map((_, part) => known.map((slot, index): [number, number] => [middle(index), y(slot.values.slice(0, part + 1).reduce((total, value) => total + value, 0))]));
  const before = slots.some((slot) => slot.before !== null) ? slots.map((slot, index): [number, number] => [middle(index), y(slot.before ?? 0)]) : undefined;
  return (
    <g data-reveal="">
      {layers.map((points, part) => {
        const under = part === 0 ? points.map(([x]): [number, number] => [x, floor]) : layers[part - 1]!;
        const back = curve([...under].reverse()).replace("M", "L");
        return <path key={parts[part]!.id} data-wash="" data-tone={toneOf(part, parts.length)} d={`${curve(points)}${back}Z`} />;
      })}
      {before && <path data-before="" d={curve(before)} />}
      {layers.map((points, part) => (
        <path key={parts[part]!.id} data-line="" data-tone={toneOf(part, parts.length)} d={curve(points)} />
      ))}
    </g>
  );
}
