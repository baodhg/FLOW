import { useState } from "react";
import type { ReactNode } from "react";
import type { AppUsage, Metric, Resources, ResourceSample } from "../core";
import { diskSize, joined, memorySize, percent, transferRate } from "../format";
import type { Quantity } from "../format";
import { LiveChart } from "../kit/LiveChart";
import type { MetricTab } from "../kit/MetricTabs";
import { useReorder } from "../kit/motion";
import { RollingNumber } from "../kit/RollingNumber";
import { TrendChart } from "../kit/TrendChart";
import type { TrendArea } from "../kit/TrendChart";
import type { Series } from "../kit/trend";
import { FailureNotice } from "./FailureNotice";
import { useResourceApps } from "./useResources";

export type ResourceMetric = Metric | "swap" | "gpu" | "disk";
type Chart = (label: string, areas: TrendArea[], range: [number, number], limitLabel: string, cadence?: number) => ReactNode;

export const SLOTS = 60;
export const MISSING = "—";
const BUSY_RATE = 2e6;
const BUSY_DISK = 5e8;
const CORE_LABELS = { efficiency: "Tiết kiệm", performance: "Hiệu năng", super: "Siêu" };
const PRESSURE_LABELS = { normal: "Bình thường", warning: "Căng", critical: "Nguy cấp" };
const SPAN_STARTS: Record<number, string> = { 120: "2 phút trước", 900: "15 phút trước", 3600: "1 giờ trước", 86400: "24 giờ trước" };

const text = (quantity: Quantity | undefined) => (quantity ? joined(quantity) : MISSING);
const zeros = (series: Series): Series => series.map(() => 0);
const decimalText = (value: number) => value.toLocaleString("vi-VN", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const durationText = (seconds: number) => (seconds < 60 ? `${seconds} giây` : `${seconds / 60} phút`);
const clock = (at: number) => new Date(at).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" });
const ageText = (age: number, newestAt: number | null) => (age < 120 || newestAt === null ? `${Math.round(age)} giây trước` : clock(newestAt - 1000 * age));

function uptimeText(bootedAt: number): string {
  const hours = Math.max(0, Math.floor((Date.now() / 1000 - bootedAt) / 3600));
  return hours < 24 ? `${hours} giờ` : `${Math.floor(hours / 24)} ngày ${hours % 24} giờ`;
}

export function latest<T>(samples: ResourceSample[], sample: ResourceSample, part: (sample: ResourceSample) => T | null): T | null {
  const index = samples.indexOf(sample);
  return part(sample) ?? (index > 0 ? part(samples[index - 1]!) : null);
}

export function metricTabs({ samples }: Pick<Resources, "samples">): MetricTab<ResourceMetric>[] {
  const now = samples.at(-1);
  const load = now?.cpu ? now.cpu.user + now.cpu.system : undefined;
  const memory = now?.memory;
  const filled = memory ? (100 * memory.used) / memory.total : undefined;
  const swap = memory?.swap;
  const gpu = now && latest(samples, now, (sample) => sample.gpu);
  const disk = now && latest(samples, now, (sample) => sample.disk);
  const traffic = now?.network ? now.network.received + now.network.sent : undefined;
  const moved = disk ? disk.read + disk.written : undefined;
  const share = (value: number | undefined) => text(value === undefined ? undefined : percent(value));
  const speed = (value: number | undefined) => text(value === undefined ? undefined : transferRate(value));
  return [
    { id: "cpu", label: "CPU", value: share(load), level: load ?? 0 },
    { id: "memory", label: "RAM", value: share(filled), level: filled ?? 0 },
    { id: "swap", label: "Swap", value: text(swap ? memorySize(swap.used) : undefined), level: swap?.total ? (100 * swap.used) / swap.total : 0 },
    { id: "gpu", label: "GPU", value: share(gpu?.load), level: gpu?.load ?? 0 },
    { id: "disk", label: "Ổ đĩa", value: speed(moved), level: (100 * (moved ?? 0)) / BUSY_DISK },
    { id: "network", label: "Mạng", value: speed(traffic), level: (100 * (traffic ?? 0)) / BUSY_RATE },
  ];
}

export function ResourceDetails({ metric, data, isLive = false }: { metric: ResourceMetric; data: Resources; isLive?: boolean }) {
  const [selectedAge, setSelectedAge] = useState<number | null>(null);
  const { samples } = data;
  const index = selectedAge === null ? samples.length - 1 : Math.max(0, samples.length - 1 - selectedAge);
  const sample = samples[index]!;
  const selected = selectedAge === null ? null : index;
  const newest = samples.at(-1)!.age_seconds;
  const ages = samples.map(({ age_seconds }) => age_seconds - newest);
  const pointLabel = selected === null || index === samples.length - 1 ? "Bây giờ" : ageText(ages[index]!, data.newest_at);
  const chart: Chart = (label, areas, range, limitLabel, cadence = data.interval_seconds) =>
    isLive ? (
      <LiveChart
        label={label}
        areas={areas}
        ages={ages}
        newestAt={data.newest_at ?? 0}
        range={range}
        span={data.span_seconds}
        step={Math.max(cadence, data.step_seconds)}
        limitLabel={limitLabel}
        startLabel={SPAN_STARTS[data.span_seconds] ?? ""}
        stepLabel={data.step_seconds > data.interval_seconds ? `Trung bình ${durationText(data.step_seconds)}` : undefined}
        pointLabel={pointLabel}
        selected={selected}
        onSelect={(next) => setSelectedAge(next === null ? null : samples.length - 1 - next)}
      />
    ) : (
      <TrendChart
        label={label}
        areas={areas}
        range={range}
        slots={SLOTS}
        limitLabel={limitLabel}
        startLabel={`${(SLOTS - 1) * data.interval_seconds} giây trước`}
        pointLabel={pointLabel}
        selected={selected}
        onSelect={(next) => setSelectedAge(next === null ? null : samples.length - 1 - next)}
      />
    );

  if (metric === "cpu") return <CpuDetails data={data} sample={sample} chart={chart} />;
  if (metric === "memory") return <MemoryDetails data={data} sample={sample} chart={chart} />;
  if (metric === "swap") return <SwapDetails data={data} sample={sample} chart={chart} />;
  if (metric === "gpu") return <GpuDetails data={data} sample={sample} chart={chart} />;
  if (metric === "disk") return <DiskDetails data={data} sample={sample} chart={chart} />;
  return <NetworkDetails data={data} sample={sample} chart={chart} />;
}

interface DetailsProps {
  data: Resources;
  sample: ResourceSample;
  chart: Chart;
}

function CpuDetails({ data, sample, chart }: DetailsProps) {
  const system = data.samples.map(({ cpu }) => cpu?.system ?? null);
  const total = data.samples.map(({ cpu }) => (cpu ? cpu.user + cpu.system : null));
  const cpu = sample.cpu;
  const groups = data.core_groups.length ? data.core_groups : cpu ? [{ kind: null, cores: cpu.cores.map((_, core) => core) }] : [];
  return (
    <>
      <header>
        <Big quantity={cpu ? percent(cpu.user + cpu.system) : undefined} />
        <Fact tone="soft" label="Người dùng" value={text(cpu ? percent(cpu.user) : undefined)} />
        <Fact tone="strong" label="Hệ thống" value={text(cpu ? percent(cpu.system) : undefined)} />
      </header>
      {chart(
        "Tải CPU",
        [
          { from: system, to: total, tone: "soft" },
          { from: zeros(system), to: system, tone: "strong" },
        ],
        [0, 100],
        "100%",
      )}
      {cpu && (
        <div className="resource-cores">
          {groups.map(({ kind, cores }) => {
            const loads = cores.map((core) => cpu.cores[core] ?? 0);
            return (
              <div key={kind ?? "all"} data-core={kind ?? undefined} style={{ flex: cores.length }}>
                <div>
                  {loads.map((value, core) => (
                    <i key={core}>
                      <u style={{ height: `${Math.min(100, value)}%` }} />
                    </i>
                  ))}
                </div>
                <p>
                  <span>
                    <i />
                    {kind ? CORE_LABELS[kind] : "Các nhân"}
                  </span>
                  <b>{joined(percent(loads.reduce((sum, value) => sum + value, 0) / loads.length))}</b>
                </p>
              </div>
            );
          })}
        </div>
      )}
      <Facts
        rows={[
          ["Tải 1, 5, 15 phút", data.facts.load?.map((value) => decimalText(value)).join(" · ")],
          ["Bật máy", data.facts.booted_at === null ? undefined : uptimeText(data.facts.booted_at)],
        ]}
      />
      <Apps metric="cpu" unit="CPU" format={(value) => joined(percent(value, 1))} />
    </>
  );
}

function MemoryDetails({ data, sample, chart }: DetailsProps) {
  const used = data.samples.map(({ memory }) => memory?.used ?? null);
  const memory = sample.memory;
  const total = memory?.total ?? 1;
  const parts = memory
    ? [
        { label: "Ứng dụng", bytes: memory.app, tone: "strong" },
        { label: "Hệ thống giữ", bytes: memory.wired, tone: "soft" },
        { label: "Đã nén", bytes: memory.compressed, tone: "pale" },
        { label: "Còn lại", bytes: Math.max(0, memory.total - memory.used), tone: "empty" },
      ]
    : [];
  return (
    <>
      <header>
        <Big quantity={memory ? memorySize(memory.used) : undefined} suffix={memory ? `/ ${joined(memorySize(memory.total)).replace(",0", "")}` : undefined} />
        <Fact label="Swap" value={text(memory?.swap ? memorySize(memory.swap.used) : undefined)} />
        <PressureFact pressure={data.pressure} />
      </header>
      {chart("RAM đang dùng", [{ from: zeros(used), to: used, tone: "wash" }], [0, total], memory ? joined(memorySize(total)).replace(",0", "") : "")}
      <div className="resource-parts" aria-hidden="true">
        {parts.map((part) => (
          <u key={part.label} data-tone={part.tone} style={{ flex: part.bytes }} />
        ))}
      </div>
      <dl className="resource-legend">
        {parts.map((part) => (
          <div key={part.label}>
            <dt>{part.label}</dt>
            <dd>
              <i data-tone={part.tone} />
              {joined(memorySize(part.bytes))}
            </dd>
          </div>
        ))}
      </dl>
      <Apps metric="memory" unit="RAM" format={(value) => joined(memorySize(value))} />
    </>
  );
}

function SwapDetails({ data, sample, chart }: DetailsProps) {
  const used = data.samples.map(({ memory }) => memory?.swap?.used ?? null);
  const swap = sample.memory?.swap;
  const limit = Math.max(1, ...data.samples.map(({ memory }) => memory?.swap?.total ?? 0));
  return (
    <>
      <header>
        <Big quantity={swap ? memorySize(swap.used) : undefined} suffix={swap ? `/ ${joined(memorySize(swap.total)).replace(",0", "")}` : undefined} />
        <Fact label="Đã nén" value={text(sample.memory ? memorySize(sample.memory.compressed) : undefined)} />
        <PressureFact pressure={data.pressure} />
      </header>
      {chart("Swap đang dùng", [{ from: zeros(used), to: used, tone: "wash" }], [0, limit], joined(memorySize(limit)).replace(",0", ""))}
      <Apps metric="memory" unit="RAM" format={(value) => joined(memorySize(value))} />
    </>
  );
}

function GpuDetails({ data, sample, chart }: DetailsProps) {
  const load = data.samples.map(({ gpu }) => gpu?.load ?? null);
  const gpu = latest(data.samples, sample, ({ gpu }) => gpu);
  return (
    <>
      <header>
        <Big quantity={gpu ? percent(gpu.load) : undefined} />
        <Fact label="Bộ nhớ GPU" value={text(gpu ? memorySize(gpu.memory) : undefined)} />
      </header>
      {chart("Tải GPU", [{ from: zeros(load), to: load, tone: "wash" }], [0, 100], "100%", 2 * data.interval_seconds)}
    </>
  );
}

function DiskDetails({ data, sample, chart }: DetailsProps) {
  const rates = data.samples.map(({ disk }) => disk && { up: disk.read, down: disk.written });
  const disk = latest(data.samples, sample, ({ disk }) => disk);
  const { volume } = data.facts;
  return (
    <>
      <Flow labels={["Đọc", "Ghi"]} title="Tốc độ ổ đĩa" rates={rates} now={disk && { up: disk.read, down: disk.written }} chart={chart} cadence={2 * data.interval_seconds} />
      {volume && (
        <>
          <div className="resource-parts" aria-hidden="true">
            <u data-tone="strong" style={{ flex: volume.total - volume.free }} />
            <u data-tone="empty" style={{ flex: volume.free }} />
          </div>
          <Facts
            rows={[
              ["Đã dùng", joined(diskSize(volume.total - volume.free))],
              ["Còn trống", joined(diskSize(volume.free))],
              ["Tổng", joined(diskSize(volume.total))],
            ]}
          />
        </>
      )}
    </>
  );
}

function NetworkDetails({ data, sample, chart }: DetailsProps) {
  const rates = data.samples.map(({ network }) => network && { up: network.sent, down: network.received });
  const now = sample.network;
  return (
    <>
      <Flow labels={["↑ Tải lên", "↓ Tải xuống"]} title="Tốc độ mạng" rates={rates} now={now && { up: now.sent, down: now.received }} chart={chart} />
      <Apps metric="network" unit="" format={(value) => joined(transferRate(value))} />
    </>
  );
}

interface FlowRate {
  up: number;
  down: number;
}

function Flow({ labels, title, rates, now, chart, cadence }: { labels: [string, string]; title: string; rates: (FlowRate | null)[]; now: FlowRate | null; chart: Chart; cadence?: number }) {
  const up = rates.map((rate) => rate?.up ?? null);
  const down = rates.map((rate) => (rate ? -rate.down : null));
  const peak = Math.max(1000, ...rates.flatMap((rate) => (rate ? [rate.up, rate.down] : [])));
  return (
    <>
      <header className="resource-pair">
        {labels.map((label, index) => (
          <div key={label}>
            <span>
              <i data-tone={index === 0 ? "strong" : "soft"} />
              {label}
            </span>
            <Big quantity={now ? transferRate(index === 0 ? now.up : now.down) : undefined} />
          </div>
        ))}
      </header>
      {chart(
        title,
        [
          { from: zeros(up), to: up, tone: "strong" },
          { from: zeros(down), to: down, tone: "soft" },
        ],
        [-peak, peak],
        `±${joined(transferRate(peak))}`,
        cadence,
      )}
    </>
  );
}

function Facts({ rows }: { rows: [string, string | undefined][] }) {
  return (
    <dl className="resource-legend resource-facts">
      {rows.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>{value ?? MISSING}</dd>
        </div>
      ))}
    </dl>
  );
}

function PressureFact({ pressure }: { pressure: Resources["pressure"] }) {
  return (
    <div className="resource-fact">
      Áp lực
      <b>
        {pressure && pressure !== "normal" && <i className="resource-warning" />}
        {pressure ? PRESSURE_LABELS[pressure] : MISSING}
      </b>
    </div>
  );
}

function Big({ quantity, suffix }: { quantity?: Quantity; suffix?: string }) {
  return (
    <strong className="resource-big">
      {quantity ? <RollingNumber value={quantity.value} /> : MISSING}
      {quantity && <small>{suffix ?? quantity.unit}</small>}
    </strong>
  );
}

function Fact({ label, value, tone }: { label: string; value: string; tone?: string }) {
  return (
    <div className="resource-fact">
      <span>
        {tone && <i data-tone={tone} />}
        {label}
      </span>
      <b>{value}</b>
    </div>
  );
}

function Apps({ metric, unit, format }: { metric: Metric; unit: string; format: (value: number) => string }) {
  const { data, failure } = useResourceApps(metric);
  const [opened, setOpened] = useState<string[]>([]);
  const list = useReorder<HTMLDivElement>(data?.apps.map(({ name }) => name).join("\n") ?? "");
  if (failure) return <FailureNotice title="Chưa đọc được danh sách ứng dụng" failure={failure} />;
  const peak = data?.apps[0]?.value || 1;
  const toggle = (name: string) => setOpened(opened.includes(name) ? opened.filter((item) => item !== name) : [...opened, name]);
  return (
    <>
      <div className="resource-list-head">
        <span>
          Ứng dụng{data && !data.measuring && data.total > data.apps.length ? ` ${data.apps.length}/${data.total}` : ""}
        </span>
        {metric === "network" ? (
          <>
            <span>↑</span>
            <span>↓</span>
          </>
        ) : (
          <span>{unit}</span>
        )}
      </div>
      <div className="resource-list" ref={list}>
        {!data || data.measuring ? (
          <p className="fl-note">Đang đo…</p>
        ) : data.apps.length === 0 ? (
          <p className="fl-note">Không có ứng dụng nào đang truyền dữ liệu.</p>
        ) : (
          data.apps.map((app) => (
            <AppRow key={app.name} app={app} share={app.value / peak} format={format} isOpen={opened.includes(app.name)} onToggle={() => toggle(app.name)} />
          ))
        )}
      </div>
    </>
  );
}

function AppRow({ app, share, format, isOpen, onToggle }: { app: AppUsage; share: number; format: (value: number) => string; isOpen: boolean; onToggle: () => void }) {
  const hasMembers = app.processes > 1;
  const hidden = app.processes - app.members.length;
  return (
    <>
      <button type="button" className="resource-row" data-order={app.name} disabled={!hasMembers} aria-expanded={hasMembers ? isOpen : undefined} onClick={onToggle}>
        <i className="resource-share" style={{ width: `${100 * share}%` }} />
        <span className="resource-chevron">{hasMembers && "›"}</span>
        <span className="resource-name">{app.name}</span>
        {hasMembers && <small>{app.processes}</small>}
        {app.network ? (
          <>
            <b>{joined(transferRate(app.network.sent))}</b>
            <b>{joined(transferRate(app.network.received))}</b>
          </>
        ) : (
          <b>{format(app.value)}</b>
        )}
      </button>
      {isOpen &&
        app.members.map((member) => (
          <div key={member.pid} className="resource-row resource-member">
            <span className="resource-name">{member.name}</span>
            <small>{member.pid}</small>
            <b>{format(member.value)}</b>
          </div>
        ))}
      {isOpen && hidden > 0 && <div className="resource-row resource-member">và {hidden} tiến trình khác</div>}
    </>
  );
}
