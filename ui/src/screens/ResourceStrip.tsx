import { useEffect, useRef, useState } from "react";
import type { Resources, ResourceSample, Span } from "../core";
import { Sparkline } from "../kit/LiveChart";
import { MetricTabs } from "../kit/MetricTabs";
import { SegmentedControl } from "../kit/SegmentedControl";
import { FailureNotice } from "./FailureNotice";
import { MISSING, ResourceDetails, metricTabs } from "./ResourceDetails";
import type { ResourceMetric } from "./ResourceDetails";
import { useDismiss } from "./useDismiss";
import { useResources } from "./useResources";
import type { Answer } from "./useResources";

const PANEL_ID = "machine-resources";
const SPARK_SECONDS = 60;
const SPANS: { value: Span; label: string }[] = [
  { value: "two_minutes", label: "2 phút" },
  { value: "quarter_hour", label: "15 phút" },
  { value: "hour", label: "1 giờ" },
  { value: "day", label: "24 giờ" },
];

interface Chip {
  id: ResourceMetric;
  part: (sample: ResourceSample) => number | null;
  cadence: number;
}

const share = (used: number, total: number) => (total > 0 ? (100 * used) / total : 0);
const CHIPS: Chip[] = [
  { id: "cpu", part: ({ cpu }) => cpu && cpu.user + cpu.system, cadence: 1 },
  { id: "memory", part: ({ memory }) => memory && share(memory.used, memory.total), cadence: 1 },
  { id: "swap", part: ({ memory }) => (memory?.swap ? share(memory.swap.used, memory.swap.total) : null), cadence: 1 },
  { id: "gpu", part: ({ gpu }) => gpu && gpu.load, cadence: 2 },
];

export function ResourceChips({ answer, opened, onPick }: { answer: Answer<Resources>; opened: ResourceMetric | null; onPick: (metric: ResourceMetric) => void }) {
  const { data, failure } = answer;
  const samples = data?.samples ?? [];
  const newest = samples.at(-1)?.age_seconds ?? 0;
  const recent = samples.filter(({ age_seconds }) => age_seconds - newest <= SPARK_SECONDS);
  const ages = recent.map(({ age_seconds }) => age_seconds - newest);
  const tabs = metricTabs({ samples });
  return CHIPS.map(({ id, part, cadence }) => {
    const tab = tabs.find((item) => item.id === id)!;
    const isMemory = id === "memory" || id === "swap";
    return (
      <button
        key={id}
        type="button"
        className="fl-status-segment resource-chip"
        data-metric={id}
        data-pressure={isMemory ? (data?.pressure ?? undefined) : undefined}
        aria-haspopup="dialog"
        aria-expanded={opened === id}
        onClick={() => onPick(id)}
      >
        <span>{tab.label}</span>
        <Sparkline values={recent.map(part)} ages={ages} newestAt={data?.newest_at ?? 0} limit={100} span={SPARK_SECONDS} step={cadence * (data?.interval_seconds ?? 2)} />
        <b>{failure ? MISSING : tab.value}</b>
      </button>
    );
  });
}

export function ResourceStrip() {
  const answer = useResources("two_minutes");
  const [metric, setMetric] = useState<ResourceMetric | null>(null);
  const root = useRef<HTMLDivElement>(null);
  const close = () => setMetric(null);
  useDismiss(root, metric !== null, close);
  return (
    <div ref={root} className="resource-strip">
      <ResourceChips answer={answer} opened={metric} onPick={(next) => setMetric(next === metric ? null : next)} />
      {metric && <ResourcePopover metric={metric} recent={answer} onMetric={setMetric} />}
    </div>
  );
}

function ResourcePopover({ metric, recent, onMetric }: { metric: ResourceMetric; recent: Answer<Resources>; onMetric: (metric: ResourceMetric) => void }) {
  const [span, setSpan] = useState<Span>("two_minutes");
  const panel = useRef<HTMLDivElement>(null);
  const answer = useResources(span);
  const { data, failure } = answer.data || answer.failure ? answer : recent;
  useEffect(() => panel.current?.focus(), []);
  const tabs = metricTabs({ samples: recent.data?.samples ?? [] });
  return (
    <div ref={panel} className="resources resource-popover" role="dialog" aria-label="Tài nguyên máy" tabIndex={-1}>
      <MetricTabs label="Chỉ số" tabs={tabs} value={metric} panelId={PANEL_ID} onChange={onMetric} />
      <div className="resource-span">
        <SegmentedControl label="Khoảng thời gian" options={SPANS} value={span} onChange={setSpan} />
      </div>
      <section id={PANEL_ID} role="tabpanel" aria-label={tabs.find((tab) => tab.id === metric)?.label}>
        {failure ? (
          <FailureNotice title="Chưa đọc được số đo" failure={failure} />
        ) : data?.samples.length ? (
          <ResourceDetails key={metric} metric={metric} data={data} isLive />
        ) : (
          <p className="fl-note">Đang đo…</p>
        )}
      </section>
    </div>
  );
}
