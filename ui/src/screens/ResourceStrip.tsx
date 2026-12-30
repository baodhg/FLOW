import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import type { Resources, ResourceSample, Span } from "../core";
import { Sparkline } from "../kit/LiveChart";
import { SegmentedControl } from "../kit/SegmentedControl";
import { FailureNotice } from "./FailureNotice";
import { COUNTER_STEPS, METRIC_LABELS, MISSING, ResourceDetails, metricValues } from "./ResourceDetails";
import type { ResourceMetric } from "./ResourceDetails";
import { useDismiss } from "./useDismiss";
import { useResources } from "./useResources";
import type { Answer } from "./useResources";
import { t } from "../language";

const SPARK_SECONDS = 60;
const SPANS: { value: Span; label: string }[] = [
  { value: "two_minutes", get label() { return t("n2Minutes"); } },
  { value: "quarter_hour", get label() { return t("n15Minutes"); } },
  { value: "hour", get label() { return t("n1Hour"); } },
  { value: "day", get label() { return t("n24Hours"); } },
];

interface Chip {
  id: ResourceMetric;
  part: (sample: ResourceSample) => number | null;
  cadence: number;
  isRate?: boolean;
}

const share = (used: number, total: number) => (total > 0 ? (100 * used) / total : 0);
const CHIPS: Chip[] = [
  { id: "cpu", part: ({ cpu }) => cpu && cpu.user + cpu.system, cadence: 1 },
  { id: "memory", part: ({ memory }) => memory && share(memory.used, memory.total), cadence: 1 },
  { id: "swap", part: ({ memory }) => (memory?.swap ? share(memory.swap.used, memory.swap.total) : null), cadence: 1 },
  { id: "gpu", part: ({ gpu }) => gpu && gpu.load, cadence: COUNTER_STEPS },
  { id: "disk", part: ({ disk }) => disk && disk.read + disk.written, cadence: COUNTER_STEPS, isRate: true },
  { id: "network", part: ({ network }) => network && network.received + network.sent, cadence: 1, isRate: true },
];
const QUIET_RATE = 1e6;

interface ResourceChipsProps {
  answer: Answer<Resources>;
  opened: ResourceMetric | null;
  onPick: (metric: ResourceMetric) => void;
  card?: ReactNode;
}

export function ResourceChips({ answer, opened, onPick, card }: ResourceChipsProps) {
  const { data, failure } = answer;
  const samples = data?.samples ?? [];
  const newest = samples.at(-1)?.age_seconds ?? 0;
  const recent = samples.filter(({ age_seconds }) => age_seconds - newest <= SPARK_SECONDS);
  const ages = recent.map(({ age_seconds }) => age_seconds - newest);
  const shown = metricValues(samples);
  return CHIPS.map(({ id, part, cadence, isRate }) => {
    const isMemory = id === "memory" || id === "swap";
    const values = recent.map(part);
    return (
      <div key={id} className="fl-status-slot">
        <button
          type="button"
          className="fl-status-segment resource-chip"
          data-metric={id}
          data-pressure={isMemory ? (data?.pressure ?? undefined) : undefined}
          aria-haspopup="dialog"
          aria-expanded={opened === id}
          onClick={() => onPick(id)}
        >
          <span>{METRIC_LABELS[id]}</span>
          <Sparkline
            values={values}
            ages={ages}
            newestAt={data?.newest_at ?? 0}
            limit={isRate ? Math.max(QUIET_RATE, ...values.map((value) => value ?? 0)) : 100}
            span={SPARK_SECONDS}
            step={cadence * (data?.interval_seconds ?? 2)}
          />
          <b>{failure ? MISSING : shown[id]}</b>
        </button>
        {opened === id && card}
      </div>
    );
  });
}

export function ResourceStrip() {
  const answer = useResources("two_minutes");
  const [metric, setMetric] = useState<ResourceMetric | null>(null);
  const root = useRef<HTMLDivElement>(null);
  useDismiss(root, metric !== null, () => setMetric(null));
  return (
    <div ref={root} className="resource-strip">
      <ResourceChips
        answer={answer}
        opened={metric}
        onPick={(next) => setMetric(next === metric ? null : next)}
        card={metric && <ResourceCard key={metric} metric={metric} recent={answer} />}
      />
    </div>
  );
}

export function ResourceCard({ metric, recent }: { metric: ResourceMetric; recent: Answer<Resources> }) {
  const [span, setSpan] = useState<Span>("two_minutes");
  const card = useRef<HTMLDivElement>(null);
  const answer = useResources(span);
  const { data, failure } = answer.data || answer.failure ? answer : recent;
  useEffect(() => card.current?.focus(), []);
  return (
    <div ref={card} className="resources resource-card" role="dialog" aria-label={METRIC_LABELS[metric]} tabIndex={-1}>
      <div className="resource-card-head">
        <h2 className="resource-title">{METRIC_LABELS[metric]}</h2>
        <SegmentedControl label={t("timeRange")} options={SPANS} value={span} onChange={setSpan} />
      </div>
      <section>
        {failure ? (
          <FailureNotice title={t("cannotReadMeasurements")} failure={failure} />
        ) : data?.samples.length ? (
          <ResourceDetails metric={metric} data={data} isLive />
        ) : (
          <p className="fl-note">{t("measuring")}</p>
        )}
      </section>
    </div>
  );
}
