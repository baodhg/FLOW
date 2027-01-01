import type { AppList, Connection, Metric, Resources, ResourceSample, Span } from "../../src/core";

type Handler = (input: Record<string, unknown>) => unknown;

const GIB = 1024 ** 3;
const TOTAL = 32 * GIB;
const TICK = 2;
const SPANS: Record<Span, { span: number; step: number }> = {
  two_minutes: { span: 120, step: 2 },
  quarter_hour: { span: 900, step: 10 },
  hour: { span: 3600, step: 30 },
  day: { span: 86400, step: 300 },
};

const wave = (at: number, period: number, low: number, high: number) => low + ((high - low) * (1 + Math.sin(at / period) * 0.6 + Math.sin(at / (period * 0.37)) * 0.4)) / 2;

function sampleAt(at: number, age: number): ResourceSample {
  const user = wave(at, 9, 12, 48);
  const system = wave(at, 13, 4, 14);
  const used = wave(at, 70, 17, 24) * GIB;
  const turn = Math.round(at / TICK) % 2;
  return {
    age_seconds: age,
    cpu: { user, system, cores: Array.from({ length: 10 }, (_, core) => Math.min(100, wave(at + core * 7, 6 + core, 5, 90))) },
    memory: { total: TOTAL, used, app: used * 0.6, wired: used * 0.22, compressed: used * 0.18, swap: { total: 3 * GIB, used: wave(at, 200, 0.5, 1.6) * GIB } },
    network: { received: wave(at, 5, 2e4, 9e5), sent: wave(at, 7, 1e4, 2e5) },
    gpu: turn === 0 ? { load: wave(at, 15, 6, 64), memory: 1.4 * GIB } : null,
    disk: turn === 1 ? { read: wave(at, 8, 0, 6e7), written: wave(at, 11, 0, 3e7) } : null,
  };
}

function resources(span: Span): Resources {
  const { span: seconds, step } = SPANS[span];
  const now = Date.now() / 1000;
  const newest = Math.floor(now / step) * step;
  const samples = Array.from({ length: seconds / step + 2 }, (_, index) => newest - seconds - step + index * step).map((at) => {
    const sample = sampleAt(at, now - at);
    return step === TICK ? sample : { ...sample, gpu: { load: wave(at, 15, 6, 64), memory: 1.4 * GIB }, disk: { read: wave(at, 8, 0, 6e7), written: wave(at, 11, 0, 3e7) } };
  });
  return {
    interval_seconds: TICK,
    refresh_seconds: 1,
    span_seconds: seconds,
    step_seconds: step,
    newest_at: newest * 1000,
    facts: { load: [3.42, 2.91, 2.4], booted_at: now - 3.2 * 86400, volume: { total: 994_662_584_320, free: 312_000_000_000 } },
    samples,
    current: sampleAt(now, 0),
    pressure: "normal",
    pressure_percent: 26,
    core_groups: [
      { kind: "efficiency", cores: [0, 1, 2, 3, 4, 5] },
      { kind: "performance", cores: [6, 7, 8, 9] },
    ],
  };
}

const NAMES = ["Example Editor", "Example Browser", "FLOW", "Example Mail", "Example Notes", "Example Music"];

function apps(metric: Metric): AppList {
  const now = Date.now() / 1000;
  const scale = { cpu: 60, memory: 4 * GIB, disk: 6e6, network: 8e5 }[metric];
  const list = NAMES.map((name, index) => {
    const value = (scale / (index + 1)) * wave(now + index * 11, 9, 0.4, 1);
    const members = Array.from({ length: (index % 3) + 1 }, (_, part) => ({ name: `${name} Helper`, pid: 400 + index * 10 + part, value: value / ((index % 3) + 1) }));
    return { name, processes: members.length, value, rates: metric === "network" || metric === "disk" ? { sent: value * 0.3, received: value * 0.7 } : null, members };
  });
  return { apps: list.sort((one, other) => other.value - one.value), total: 41, unreadable: metric === "disk" ? 212 : 0, measuring: false };
}

let measuresConnection = false;

function connection(): Connection {
  const checks = measuresConnection ? Array.from({ length: 90 }, (_, index) => ({ age_seconds: 10 * (89 - index), latency_ms: index === 40 ? null : 38 + (index % 5) })) : [];
  return { enabled: measuresConnection, target: "1.1.1.1", checks, latency_ms: checks.at(-1)?.latency_ms ?? null, jitter_ms: checks.length ? 1.6 : null, problem: null };
}

export const handlers: Record<string, Handler> = {
  resources: ({ span }) => resources(span as Span),
  resource_apps: ({ metric }) => apps(metric as Metric),
  resource_device: () => ({
    processor_temperature: 47.2,
    drive: { name: "Example SSD", read: 6.3e12, written: 5.13e12, temperature: 41, health: 100, is_verified: true },
    link: { interface: "en0", port: "Wi-Fi", is_active: true, hardware_address: "02:00:00:00:00:01", is_hardware_address_hidden: false, factory_address: "02:00:00:00:00:07", addresses: ["192.0.2.7", "2001:db8::1"], received: 11.66e9, sent: 3.02e9 },
  }),
  read_connection: () => connection(),
  set_connection_checks: ({ enabled }) => {
    measuresConnection = Boolean(enabled);
    return connection();
  },
  fit_resources: () => null,
  close_resources: () => null,
};
