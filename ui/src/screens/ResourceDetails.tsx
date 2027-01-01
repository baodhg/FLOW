import { useState } from "react";
import type { ReactNode } from "react";
import type { AppUsage, Connection, Metric, ResourceDevice, Resources, ResourceSample } from "../core";
import { diskSize, joined, memorySize, percent, totalSize, transferRate } from "../format";
import type { Quantity } from "../format";
import { LiveChart } from "../kit/LiveChart";
import { useReorder } from "../kit/motion";
import { TrendChart } from "../kit/TrendChart";
import type { TrendArea } from "../kit/TrendChart";
import type { Series } from "../kit/trend";
import { FailureNotice } from "./FailureNotice";
import { useConnection, useResourceApps, useResourceDevice } from "./useResources";
import { currentLocale, labels, t } from "../language";
import { driveHealthLevel, driveHeatLevel, jitterLevel, latencyLevel, loadLevel, pressureLevel, processorHeatLevel, processorLevel, swapLevel, volumeLevel } from "../resourceLevels";
import type { Level } from "../resourceLevels";

export type ResourceMetric = Metric | "swap" | "gpu";
type Limits = string | [high: string, low: string];
type Chart = (label: string, areas: TrendArea[], range: [number, number], limits: Limits, cadence?: number) => ReactNode;

export const SLOTS = 60;
export const MISSING = "—";
export const COUNTER_STEPS = 5;
const COUNTER_SECONDS = 11;
const LEVEL_LABELS = labels({ high: "levelHigh", danger: "levelDanger" });
const LOAD_MINUTES = [1, 5, 15];
const CORE_LABELS = labels({ efficiency: "lowPower", performance: "performance", super: "super" });
const PRESSURE_LABELS = labels({ normal: "normal", warning: "elevated", critical: "critical" });
const SPAN_STARTS: Record<number, string> = labels({ 120: "n2MinutesAgo", 900: "n15MinutesAgo", 3600: "n1HourAgo", 86400: "n24HoursAgo" });

const text = (quantity: Quantity | undefined) => (quantity ? joined(quantity) : MISSING);
const zeros = (series: Series): Series => series.map(() => 0);
const roundMemory = (bytes: number) => joined(memorySize(bytes)).replace(/[.,]0 /, " ");
const decimalText = (value: number) => value.toLocaleString(currentLocale(), { minimumFractionDigits: 1, maximumFractionDigits: 1 });
const durationText = (seconds: number) => (seconds < 60 ? t("countSeconds", { count: seconds }) : t("countMinutes", { count: seconds / 60 }));
const clock = (at: number) => new Date(at).toLocaleTimeString(currentLocale(), { hour: "2-digit", minute: "2-digit" });
const ageText = (age: number, newestAt: number | null) => (age < 120 || newestAt === null ? t("countSecondsAgo", { count: Math.round(age) }) : clock(newestAt - 1000 * age));

function uptimeText(bootedAt: number): string {
  const hours = Math.max(0, Math.floor((Date.now() / 1000 - bootedAt) / 3600));
  return hours < 24 ? t("countHours", { count: hours }) : t("daysDaysHoursHours", { days: Math.floor(hours / 24), hours: hours % 24 });
}

export function latest<T>(samples: ResourceSample[], sample: ResourceSample, part: (sample: ResourceSample) => T | null): T | null {
  const index = samples.indexOf(sample);
  for (let at = index; at >= 0; at -= 1) {
    if (at < index - 1 && samples[at]!.age_seconds - sample.age_seconds > COUNTER_SECONDS) return null;
    const found = part(samples[at]!);
    if (found !== null) return found;
  }
  return null;
}

export const METRIC_LABELS: Record<ResourceMetric, string> = { cpu: "CPU", memory: "RAM", swap: "Swap", gpu: "GPU", get disk() { return t("disk"); }, get network() { return t("network"); } };

export const panelTitle = (metric: Metric) => (metric === "disk" ? "SSD" : METRIC_LABELS[metric]);

export function metricValues(samples: ResourceSample[]): Record<ResourceMetric, string> {
  const now = samples.at(-1);
  const memory = now?.memory;
  const gpu = now && latest(samples, now, (sample) => sample.gpu);
  const disk = now && latest(samples, now, (sample) => sample.disk);
  return {
    cpu: text(now?.cpu ? percent(now.cpu.user + now.cpu.system) : undefined),
    memory: text(memory ? percent((100 * memory.used) / memory.total) : undefined),
    swap: text(memory?.swap ? memorySize(memory.swap.used) : undefined),
    gpu: text(gpu ? percent(gpu.load) : undefined),
    disk: text(disk ? transferRate(disk.read + disk.written) : undefined),
    network: text(now?.network ? transferRate(now.network.received + now.network.sent) : undefined),
  };
}

export function ResourceDetails({ metric, data, isLive = false }: { metric: ResourceMetric; data: Resources; isLive?: boolean }) {
  const [selectedAge, setSelectedAge] = useState<number | null>(null);
  const { samples } = data;
  const index = selectedAge === null ? samples.length - 1 : Math.max(0, samples.length - 1 - selectedAge);
  const sample = selectedAge === null ? (data.current ?? samples[index]!) : samples[index]!;
  const selected = selectedAge === null ? null : index;
  const newest = samples.at(-1)!.age_seconds;
  const ages = samples.map(({ age_seconds }) => age_seconds - newest);
  const pointLabel = selected === null || index === samples.length - 1 ? t("nowResourceDetails") : ageText(ages[index]!, data.newest_at);
  const chart: Chart = (label, areas, range, limits, cadence = data.interval_seconds) => {
    const [limitLabel, lowLabel] = typeof limits === "string" ? [limits] : limits;
    return isLive ? (
      <LiveChart
        label={label}
        areas={areas}
        ages={ages}
        newestAt={data.newest_at ?? 0}
        range={range}
        span={data.span_seconds}
        step={Math.max(cadence, data.step_seconds)}
        limitLabel={limitLabel}
        lowLabel={lowLabel}
        startLabel={SPAN_STARTS[data.span_seconds] ?? ""}
        stepLabel={data.step_seconds > data.interval_seconds ? t("durationAverage", { duration: durationText(data.step_seconds) }) : undefined}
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
        lowLabel={lowLabel}
        startLabel={t("countSecondsAgoResourceDetails", { count: (SLOTS - 1) * data.interval_seconds })}
        pointLabel={pointLabel}
        selected={selected}
        onSelect={(next) => setSelectedAge(next === null ? null : samples.length - 1 - next)}
      />
    );
  };

  if (metric === "cpu") return <CpuDetails data={data} sample={sample} chart={chart} />;
  if (metric === "memory") return <MemoryDetails data={data} sample={sample} chart={chart} hasSwap={!isLive} />;
  if (metric === "swap") return <SwapDetails data={data} sample={sample} chart={chart} />;
  if (metric === "gpu") return <GpuDetails data={data} sample={sample} chart={chart} />;
  if (metric === "disk") return <DiskDetails data={data} sample={sample} chart={chart} isLive={isLive} />;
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
  const device = useResourceDevice("cpu");
  const groups = data.core_groups.length ? data.core_groups : cpu ? [{ kind: null, cores: cpu.cores.map((_, core) => core) }] : [];
  return (
    <>
      <header>
        <Big quantity={cpu ? percent(cpu.user + cpu.system) : undefined} level={processorLevel(cpu && cpu.user + cpu.system)} />
        <Fact tone="soft" label={t("user")} value={text(cpu ? percent(cpu.user) : undefined)} />
        <Fact tone="strong" label={t("system")} value={text(cpu ? percent(cpu.system) : undefined)} />
      </header>
      {chart(
        t("cpuLoad"),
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
            const average = loads.reduce((sum, value) => sum + value, 0) / loads.length;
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
                    {kind ? CORE_LABELS[kind] : t("cores")}
                  </span>
                  <b data-level={processorLevel(average)}>{joined(percent(average))}</b>
                </p>
              </div>
            );
          })}
        </div>
      )}
      <p className="resource-group">
        {t("systemLoad")}
        {cpu && <span>{t("countCores", { count: cpu.cores.length })}</span>}
      </p>
      <Tiles
        tiles={LOAD_MINUTES.map((minutes, index) => {
          const load = data.facts.load?.[index];
          return { label: t("countMinutes", { count: minutes }), value: load === undefined ? undefined : decimalText(load), level: load === undefined || !cpu ? undefined : loadLevel(load, cpu.cores.length) };
        })}
      />
      <Tiles
        tiles={[
          { label: t("temperature"), value: degrees(device.data?.processor_temperature), level: processorHeatLevel(device.data?.processor_temperature) },
          { label: t("uptime"), value: data.facts.booted_at === null ? undefined : uptimeText(data.facts.booted_at) },
        ]}
      />
      <Apps metric="cpu" unit="CPU" format={(value) => joined(percent(value, 1))} />
    </>
  );
}

function MemoryDetails({ data, sample, chart, hasSwap }: DetailsProps & { hasSwap: boolean }) {
  const used = data.samples.map(({ memory }) => memory?.used ?? null);
  const memory = sample.memory;
  const total = memory?.total ?? 1;
  const parts = memory
    ? [
        { label: t("apps"), bytes: memory.app, tone: "strong" },
        { label: t("wired"), bytes: memory.wired, tone: "second" },
        { label: t("compressed"), bytes: memory.compressed, tone: "third" },
        { label: t("remaining"), bytes: Math.max(0, memory.total - memory.used), tone: "empty" },
      ]
    : [];
  const pressure = pressureLevel(data.pressure);
  const level = sample === (data.current ?? data.samples.at(-1)) ? pressure : undefined;
  const swap: Tile = { label: "Swap", value: memory?.swap ? joined(memorySize(memory.swap.used)) : undefined, level: memory?.swap ? swapLevel(memory.swap.used, memory.total) : undefined };
  return (
    <>
      <header>
        <Big quantity={memory ? memorySize(memory.used) : undefined} suffix={memory ? `/ ${roundMemory(memory.total)}` : undefined} level={level} />
        <Fact label={t("ramShare")} value={text(memory ? percent((100 * memory.used) / memory.total) : undefined)} level={level} />
      </header>
      {chart(t("ramInUse"), [{ from: zeros(used), to: used, tone: "wash" }], [0, total], memory ? roundMemory(total) : "")}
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
      <Tiles
        tiles={[
          { label: t("pressure"), value: data.pressure ? PRESSURE_LABELS[data.pressure] : undefined, level: pressure },
          { label: t("pressureShare"), value: data.pressure_percent === null ? undefined : joined(percent(data.pressure_percent)), level: pressure },
          ...(hasSwap ? [swap] : []),
        ]}
      />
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
        <Big quantity={swap ? memorySize(swap.used) : undefined} suffix={swap ? `/ ${roundMemory(swap.total)}` : undefined} level={swap && sample.memory ? swapLevel(swap.used, sample.memory.total) : undefined} />
        <Fact label={t("compressed")} value={text(sample.memory ? memorySize(sample.memory.compressed) : undefined)} />
        <Fact label={t("pressure")} value={data.pressure ? PRESSURE_LABELS[data.pressure] : MISSING} level={pressureLevel(data.pressure)} />
      </header>
      {chart(t("swapInUse"), [{ from: zeros(used), to: used, tone: "wash" }], [0, limit], roundMemory(limit))}
    </>
  );
}

const lastRead = <T,>({ samples }: Resources, sample: ResourceSample, part: (sample: ResourceSample) => T | null) =>
  part(sample) ?? latest(samples, samples.includes(sample) ? sample : samples.at(-1)!, part);

function GpuDetails({ data, sample, chart }: DetailsProps) {
  const load = data.samples.map(({ gpu }) => gpu?.load ?? null);
  const gpu = lastRead(data, sample, ({ gpu }) => gpu);
  return (
    <>
      <header>
        <Big quantity={gpu ? percent(gpu.load) : undefined} level={processorLevel(gpu?.load)} />
        <Fact label={t("gpuMemory")} value={text(gpu ? memorySize(gpu.memory) : undefined)} />
      </header>
      {chart(t("gpuLoad"), [{ from: zeros(load), to: load, tone: "wash" }], [0, 100], "100%", COUNTER_STEPS * data.interval_seconds)}
    </>
  );
}

function DiskDetails({ data, sample, chart, isLive }: DetailsProps & { isLive: boolean }) {
  const measured = isLive ? data.samples.map(({ disk }) => disk) : data.samples.map((point) => latest(data.samples, point, ({ disk }) => disk));
  const rates = measured.map((disk) => disk && { up: disk.read, down: disk.written });
  const disk = lastRead(data, sample, ({ disk }) => disk);
  const { volume } = data.facts;
  const device = useResourceDevice("disk");
  return (
    <>
      <Flow labels={[t("read"), t("write")]} title={t("diskSpeed")} rates={rates} now={disk && { up: disk.read, down: disk.written }} chart={chart} cadence={COUNTER_STEPS * data.interval_seconds} />
      {volume && (
        <>
          <div className="resource-parts" aria-hidden="true">
            <u data-tone="strong" style={{ flex: volume.total - volume.free }} />
            <u data-tone="empty" style={{ flex: volume.free }} />
          </div>
          <Tiles
            tiles={[
              { label: t("used"), value: joined(diskSize(volume.total - volume.free)), level: volumeLevel(volume.total - volume.free, volume.total) },
              { label: t("free"), value: joined(diskSize(volume.free)) },
              { label: t("total"), value: joined(diskSize(volume.total)) },
            ]}
          />
        </>
      )}
      {device.failure ? <FailureNotice title={t("cannotReadTheDevice")} failure={device.failure} /> : <Tiles columns={2} tiles={driveTiles(device.data?.drive)} />}
      <Apps metric="disk" unit="" format={(value) => joined(transferRate(value))} />
    </>
  );
}

function NetworkDetails({ data, sample, chart }: DetailsProps) {
  const rates = data.samples.map(({ network }) => network && { up: network.sent, down: network.received });
  const now = sample.network;
  const device = useResourceDevice("network");
  const connection = useConnection();
  return (
    <>
      <Flow labels={[t("upload"), t("download")]} title={t("networkSpeed")} rates={rates} now={now && { up: now.sent, down: now.received }} chart={chart} />
      {device.failure ? (
        <FailureNotice title={t("cannotReadTheDevice")} failure={device.failure} />
      ) : device.data && !device.data.link ? (
        <p className="fl-note">{t("noActiveConnection")}</p>
      ) : (
        <LinkDetails link={device.data?.link} />
      )}
      {connection.failure ? <FailureNotice title={t("cannotReadTheConnection")} failure={connection.failure} /> : <ConnectionDetails connection={connection.data} />}
      <Apps metric="network" unit="" format={(value) => joined(transferRate(value))} />
    </>
  );
}

interface FlowRate {
  up: number;
  down: number;
}

function Flow({ labels, title, rates, now, chart, cadence }: { labels: [string, string]; title: string; rates: (FlowRate | null)[]; now: FlowRate | null; chart: Chart; cadence?: number }) {
  const peak = (side: keyof FlowRate) => Math.max(1000, ...rates.map((rate) => rate?.[side] ?? 0));
  const [upPeak, downPeak] = [peak("up"), peak("down")];
  const up = rates.map((rate) => (rate ? rate.up / upPeak : null));
  const down = rates.map((rate) => (rate ? -rate.down / downPeak : null));
  return (
    <>
      <header className="resource-pair">
        {labels.map((label, index) => (
          <div key={label}>
            <span>
              <i data-tone={index === 0 ? "strong" : "second"} />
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
          { from: zeros(down), to: down, tone: "second" },
        ],
        [-1, 1],
        [joined(transferRate(upPeak)), joined(transferRate(downPeak))],
        cadence,
      )}
    </>
  );
}

const degrees = (value: number | null | undefined) => (value == null ? undefined : `${Math.round(value)} °C`);
const size = (value: number | null | undefined) => (value == null ? undefined : totalSize(value));

function driveTiles(drive: ResourceDevice["drive"] | undefined): Tile[] {
  const health = drive?.is_verified === false ? t("driveFailing") : drive?.health == null ? undefined : joined(percent(drive.health));
  return [
    { label: t("totalRead"), value: size(drive?.read), hint: t("sinceStartup") },
    { label: t("totalWritten"), value: size(drive?.written), hint: t("sinceStartup") },
    { label: t("temperature"), value: degrees(drive?.temperature), level: driveHeatLevel(drive?.temperature) },
    { label: t("driveHealth"), value: health, level: driveHealthLevel(drive?.health, drive?.is_verified) },
  ];
}

function addressRow(link: ResourceDevice["link"] | undefined): Row {
  if (link?.is_hardware_address_hidden && link.factory_address) return [t("factoryAddress"), link.factory_address, t("currentAddressHidden", { port: link.port ?? link.interface })];
  return [t("hardwareAddress"), link?.hardware_address ?? undefined, link?.is_hardware_address_hidden ? t("hardwareAddressHidden") : undefined];
}

function linkRows(link: ResourceDevice["link"] | undefined): Row[] {
  const state = link?.is_active == null ? undefined : link.is_active ? t("linkUp") : t("linkDown");
  const addresses = link?.addresses.length ? link.addresses : [undefined];
  return [
    [t("networkInterface"), link ? (link.port ? `${link.port} (${link.interface})` : link.interface) : undefined],
    [t("linkState"), state === undefined ? undefined : <Reading level={link?.is_active ? "good" : "danger"}>{state}</Reading>],
    addressRow(link),
    ...addresses.map((address): Row => [address?.includes(":") ? "IPv6" : t("localAddress"), address]),
  ];
}

export function LinkDetails({ link }: { link?: ResourceDevice["link"] }) {
  return (
    <>
      <Tiles
        columns={2}
        tiles={[
          { label: t("totalSent"), value: size(link?.sent), hint: t("sinceStartup") },
          { label: t("totalReceived"), value: size(link?.received), hint: t("sinceStartup") },
        ]}
      />
      <Facts rows={linkRows(link)} />
    </>
  );
}

const milliseconds = (value: number | null) => (value === null ? undefined : `${decimalText(value)} ms`);

export function ConnectionDetails({ connection }: { connection?: Connection }) {
  if (!connection) return null;
  if (!connection.enabled) return <Facts rows={[[t("internet"), t("checksOff"), t("turnOnConnectionChecks")]]} />;
  const last = connection.checks.at(-1);
  const state = connection.problem ? undefined : last && (last.latency_ms === null ? t("offline") : t("online"));
  return (
    <>
      <Tiles
        tiles={[
          { label: t("internet"), value: state, level: state === undefined ? undefined : last?.latency_ms === null ? "danger" : "good" },
          { label: t("latency"), value: milliseconds(connection.latency_ms), level: latencyLevel(connection.latency_ms) },
          { label: t("jitter"), value: milliseconds(connection.jitter_ms), level: jitterLevel(connection.jitter_ms) },
        ]}
      />
      {connection.problem && <p className="fl-note">{connection.problem}</p>}
      <div className="resource-checks" role="img" aria-label={t("countOfTotalChecksAnswered", { count: connection.checks.filter(({ latency_ms }) => latency_ms !== null).length, total: connection.checks.length })}>
        {connection.checks.map(({ latency_ms }, index) => <i key={index} data-lost={latency_ms === null || undefined} />)}
      </div>
    </>
  );
}

type Row = [label: string, value: ReactNode, hint?: string];

function Facts({ rows }: { rows: Row[] }) {
  return (
    <dl className="resource-legend resource-rows">
      {rows.map(([label, value, hint], index) => (
        <div key={`${label}-${index}`} title={hint}>
          <dt>{label}</dt>
          <dd>{value ?? MISSING}</dd>
        </div>
      ))}
    </dl>
  );
}

interface Tile {
  label: string;
  value: string | undefined;
  level?: Level;
  hint?: string;
}

function Tiles({ tiles, columns = tiles.length }: { tiles: Tile[]; columns?: number }) {
  return (
    <dl className="resource-tiles" style={{ gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))` }}>
      {tiles.map(({ label, value, level, hint }) => (
        <div key={label} title={hint}>
          <dt>{label}</dt>
          <dd data-level={level}>
            <Mark level={level} />
            {value ?? MISSING}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Mark({ level }: { level?: Level }) {
  if (!level || level === "good") return null;
  return (
    <>
      <i className="resource-warning" />
      <span className="fl-hidden">{LEVEL_LABELS[level]} </span>
    </>
  );
}

function Reading({ level, children }: { level?: Level; children: ReactNode }) {
  return (
    <span data-level={level}>
      <Mark level={level} />
      {children}
    </span>
  );
}

function Big({ quantity, suffix, level }: { quantity?: Quantity; suffix?: string; level?: Level }) {
  return (
    <strong className="resource-big" data-level={level}>
      <Mark level={level} />
      {quantity ? quantity.value : MISSING}
      {quantity && <small>{suffix ?? quantity.unit}</small>}
    </strong>
  );
}

function Fact({ label, value, tone, level }: { label: string; value: string; tone?: string; level?: Level }) {
  return (
    <div className="resource-fact">
      <span>
        {tone && <i data-tone={tone} />}
        {label}
      </span>
      <b data-level={level}>
        <Mark level={level} />
        {value}
      </b>
    </div>
  );
}

function Apps({ metric, unit, format }: { metric: Metric; unit: string; format: (value: number) => string }) {
  const { data, failure } = useResourceApps(metric);
  const [opened, setOpened] = useState<string[]>([]);
  const list = useReorder<HTMLDivElement>(data?.apps.map(({ name }) => name).join("\n") ?? "");
  if (failure) return <FailureNotice title={t("cannotReadTheAppList")} failure={failure} />;
  const peak = data?.apps[0]?.value || 1;
  const toggle = (name: string) => setOpened(opened.includes(name) ? opened.filter((item) => item !== name) : [...opened, name]);
  return (
    <>
      <div className="resource-list-head">
        <span>
          {t("apps")}{data && !data.measuring && data.total > data.apps.length ? ` ${data.apps.length}/${data.total}` : ""}
        </span>
        {metric === "network" || metric === "disk" ? (
          <>
            <span>{metric === "disk" ? t("read") : "↑"}</span>
            <span>{metric === "disk" ? t("write") : "↓"}</span>
          </>
        ) : (
          <span>{unit}</span>
        )}
      </div>
      <div className="resource-list" data-rates={metric === "network" || metric === "disk" || undefined} ref={list}>
        {!data || data.measuring ? (
          <p className="fl-note">{t("measuring")}</p>
        ) : data.apps.length === 0 ? (
          <p className="fl-note">{t(metric === "disk" ? "noAppIsUsingTheDisk" : "noAppIsTransferringData")}</p>
        ) : (
          data.apps.map((app) => (
            <AppRow key={app.name} app={app} isReadFirst={metric === "disk"} share={app.value / peak} format={format} isOpen={opened.includes(app.name)} onToggle={() => toggle(app.name)} />
          ))
        )}
      </div>
      {data && data.unreadable > 0 && <p className="fl-note resource-unreadable">{t("countProcessesUnreadable", { count: data.unreadable })}</p>}
    </>
  );
}

function AppRow({ app, isReadFirst, share, format, isOpen, onToggle }: { app: AppUsage; isReadFirst: boolean; share: number; format: (value: number) => string; isOpen: boolean; onToggle: () => void }) {
  const hasMembers = app.processes > 1;
  const hidden = app.processes - app.members.length;
  return (
    <>
      <button type="button" className="resource-row" data-order={app.name} disabled={!hasMembers} aria-expanded={hasMembers ? isOpen : undefined} onClick={onToggle}>
        <i className="resource-share" style={{ width: `${100 * share}%` }} />
        <span className="resource-chevron">{hasMembers && "›"}</span>
        <span className="resource-name">{app.name}</span>
        {hasMembers && <small>{app.processes}</small>}
        {app.rates ? (
          <>
            <b>{joined(transferRate(isReadFirst ? app.rates.received : app.rates.sent))}</b>
            <b>{joined(transferRate(isReadFirst ? app.rates.sent : app.rates.received))}</b>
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
      {isOpen && hidden > 0 && <div className="resource-row resource-member">{t("andCountMoreProcesses", { count: hidden })}</div>}
    </>
  );
}
