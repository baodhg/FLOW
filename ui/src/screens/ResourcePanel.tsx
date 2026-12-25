import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { closeResources } from "../core";
import type { AppUsage, Metric, Resources, ResourceSample } from "../core";
import { joined, memorySize, percent, transferRate } from "../format";
import type { Quantity } from "../format";
import { usePersistentState } from "../kit/usePersistentState";
import { MetricTabs } from "../kit/MetricTabs";
import { TrendChart } from "../kit/TrendChart";
import type { TrendArea } from "../kit/TrendChart";
import type { Series } from "../kit/trend";
import { useTheme } from "../theme";
import { FailureNotice } from "./FailureNotice";
import { isOverrides, valueOf } from "./settingsCatalog";
import { useResourceApps, useResources } from "./useResources";

const SLOTS = 60;
const MISSING = "—";
const BUSY_RATE = 2e6;
const PANEL_ID = "resource-details";
const CORE_LABELS = { efficiency: "Tiết kiệm", performance: "Hiệu năng", super: "Siêu" };
const PRESSURE_LABELS = { normal: "Bình thường", warning: "Căng", critical: "Nguy cấp" };

const isMetric = (value: string): value is Metric => value === "cpu" || value === "memory" || value === "network";
const requestedMetric = () => {
  const requested = location.hash.slice(1);
  return isMetric(requested) ? requested : undefined;
};
const text = (quantity: Quantity | undefined) => (quantity ? joined(quantity) : MISSING);
const zeros = (series: Series): Series => series.map(() => 0);

export function ResourcePanel() {
  const [overrides] = usePersistentState("settings", {}, isOverrides);
  const theme = useTheme(valueOf(overrides, "appearance.theme"));
  const [metric, setMetric] = useState<Metric>(() => requestedMetric() ?? "cpu");
  const { data, failure } = useResources();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") void closeResources();
    };
    const onRequest = () => {
      const requested = requestedMetric();
      if (!requested) return;
      setMetric(requested);
      history.replaceState(null, "", location.pathname);
    };
    onRequest();
    window.addEventListener("keydown", onKey);
    window.addEventListener("hashchange", onRequest);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("hashchange", onRequest);
    };
  }, []);

  const now = data?.samples.at(-1);
  const load = now?.cpu ? now.cpu.user + now.cpu.system : undefined;
  const filled = now?.memory ? (100 * now.memory.used) / now.memory.total : undefined;
  const traffic = now?.network ? now.network.received + now.network.sent : undefined;
  const tabs = [
    { id: "cpu" as const, label: "CPU", value: text(load === undefined ? undefined : percent(load)), level: load ?? 0 },
    { id: "memory" as const, label: "RAM", value: text(filled === undefined ? undefined : percent(filled)), level: filled ?? 0 },
    {
      id: "network" as const,
      label: "Mạng",
      value: text(traffic === undefined ? undefined : transferRate(traffic)),
      level: (100 * (traffic ?? 0)) / BUSY_RATE,
    },
  ];

  return (
    <main className="fl-root resources" data-theme={theme} data-motion={valueOf(overrides, "appearance.motion") === "reduce" ? "reduce" : undefined}>
      <MetricTabs label="Chỉ số" tabs={tabs} value={metric} panelId={PANEL_ID} onChange={setMetric} />
      <section id={PANEL_ID} role="tabpanel" aria-label={tabs.find((tab) => tab.id === metric)?.label}>
        {failure ? <FailureNotice title="Chưa đọc được số đo" failure={failure} /> : data && now ? <Details key={metric} metric={metric} data={data} /> : <p className="fl-note">Đang đo…</p>}
      </section>
    </main>
  );
}

function Details({ metric, data }: { metric: Metric; data: Resources }) {
  const [selectedAge, setSelectedAge] = useState<number | null>(null);
  const { samples } = data;
  const index = selectedAge === null ? samples.length - 1 : Math.max(0, samples.length - 1 - selectedAge);
  const sample = samples[index]!;
  const selected = selectedAge === null ? null : index;
  const chart = (label: string, areas: TrendArea[], range: [number, number], limitLabel: string) => (
    <TrendChart
      label={label}
      areas={areas}
      range={range}
      slots={SLOTS}
      limitLabel={limitLabel}
      startLabel={`${(SLOTS - 1) * data.interval_seconds} giây trước`}
      pointLabel={selected === null || index === samples.length - 1 ? "Bây giờ" : `${Math.round(sample.age_seconds)} giây trước`}
      selected={selected}
      onSelect={(next) => setSelectedAge(next === null ? null : samples.length - 1 - next)}
    />
  );

  if (metric === "cpu") return <CpuDetails data={data} sample={sample} chart={chart} />;
  if (metric === "memory") return <MemoryDetails data={data} sample={sample} chart={chart} />;
  return <NetworkDetails data={data} sample={sample} chart={chart} />;
}

interface DetailsProps {
  data: Resources;
  sample: ResourceSample;
  chart: (label: string, areas: TrendArea[], range: [number, number], limitLabel: string) => ReactNode;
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
        <Fact label="Swap" value={text(memory?.swap == null ? undefined : memorySize(memory.swap))} />
        <div className="resource-fact">
          Áp lực
          <b>
            {data.pressure && data.pressure !== "normal" && <i className="resource-warning" />}
            {data.pressure ? PRESSURE_LABELS[data.pressure] : MISSING}
          </b>
        </div>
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

function NetworkDetails({ data, sample, chart }: DetailsProps) {
  const sent = data.samples.map(({ network }) => network?.sent ?? null);
  const received = data.samples.map(({ network }) => (network ? -network.received : null));
  const peak = Math.max(1000, ...data.samples.flatMap(({ network }) => (network ? [network.sent, network.received] : [])));
  const network = sample.network;
  return (
    <>
      <header className="resource-pair">
        <div>
          <span>
            <i data-tone="strong" />↑ Tải lên
          </span>
          <Big quantity={network ? transferRate(network.sent) : undefined} />
        </div>
        <div>
          <span>
            <i data-tone="soft" />↓ Tải xuống
          </span>
          <Big quantity={network ? transferRate(network.received) : undefined} />
        </div>
      </header>
      {chart(
        "Tốc độ mạng",
        [
          { from: zeros(sent), to: sent, tone: "strong" },
          { from: received, to: zeros(received).map((value, index) => (received[index] == null ? null : value)), tone: "soft" },
        ],
        [-peak, peak],
        `±${joined(transferRate(peak))}`,
      )}
      <Apps metric="network" unit="" format={(value) => joined(transferRate(value))} />
    </>
  );
}

function Big({ quantity, suffix }: { quantity?: Quantity; suffix?: string }) {
  return (
    <strong className="resource-big">
      {quantity?.value ?? MISSING}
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
      <div className="resource-list">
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
      <button type="button" className="resource-row" disabled={!hasMembers} aria-expanded={hasMembers ? isOpen : undefined} onClick={onToggle}>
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
