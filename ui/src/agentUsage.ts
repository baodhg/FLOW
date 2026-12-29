import type { SkippedTranscript } from "./core.ts";
import { currentLocale, t } from "./language.ts";

export type Period = "today" | "week" | "month";
export type Measure = "work" | "all";
export type Split = "agent" | "token" | "model";

export interface UsageTokens {
  fresh: number;
  cache_read: number;
  cache_write: number | null;
  output: number;
  thinking: number | null;
}

export interface UsageRow extends UsageTokens {
  at: number;
  agent: string;
  model: string;
  repo: string | null;
  branch: string | null;
  folder: string | null;
  session: string;
}

export interface UsageSource {
  agent: string;
  provider: string;
  path: string;
  enabled: boolean;
  files: number;
  duplicates: number;
  older_files: number;
  unread_lines: number;
  skipped: SkippedTranscript[];
}

export interface UsageQuota {
  scope?: string;
  plan?: string | null;
  agent: string;
  window_minutes: number;
  used_percent: number;
  resets_at: number;
  seen_at: number;
}

export interface UsageReport {
  read_at: number;
  rows: UsageRow[];
  sources: UsageSource[];
  quotas: UsageQuota[];
}

export interface UsageCommands {
  read_agent_usage: { input: undefined; output: UsageReport };
  set_usage_source: { input: { agent: string; enabled: boolean }; output: UsageReport };
}

export interface Part {
  id: string;
  label: string;
}

export interface Bucket {
  start: number;
  label: string;
  name: string;
  values: number[];
  total: number;
  before: number | null;
  isAhead: boolean;
}

export const HOUR = 3_600_000;
const MAX_PARTS = 4;
export const REST = "rest";

const TOKEN_PARTS: (Part & { read: (row: UsageTokens) => number })[] = [
  { id: "fresh", get label() { return t("newInput"); }, read: (row) => row.fresh },
  { id: "cache_write", get label() { return t("cacheWrite"); }, read: (row) => row.cache_write ?? 0 },
  { id: "output", get label() { return t("output"); }, read: (row) => row.output },
  { id: "cache_read", get label() { return t("cacheRead"); }, read: (row) => row.cache_read },
];

const sum = (values: number[]) => values.reduce((total, value) => total + value, 0);

export const workOf = (row: UsageTokens) => row.fresh + (row.cache_write ?? 0) + row.output;
export const amountOf = (row: UsageTokens, measure: Measure) => workOf(row) + (measure === "all" ? row.cache_read : 0);
export const tokenParts = (measure: Measure): Part[] => TOKEN_PARTS.filter(({ id }) => measure === "all" || id !== "cache_read").map(({ id, label }) => ({ id, label }));
export const tokenAmount = (rows: UsageTokens[], part: string) => sum(rows.map(TOKEN_PARTS.find(({ id }) => id === part)!.read));

export function startOfDay(at: number): number {
  return new Date(at).setHours(0, 0, 0, 0);
}

function daysBefore(day: number, amount: number): number {
  const date = new Date(day);
  date.setDate(date.getDate() - amount);
  return date.getTime();
}

const daysIn: Record<Period, number> = { today: 1, week: 7, month: 30 };

export const periodStart = (period: Period, now: number) => daysBefore(startOfDay(now), daysIn[period] - 1);

export const rowsIn = (rows: UsageRow[], period: Period, now: number) => {
  const from = periodStart(period, now);
  return rows.filter(({ at }) => at >= from && at <= now);
};

export function changeFromBefore(rows: UsageRow[], period: Period, measure: Measure, now: number): number | null {
  const from = periodStart(period, now);
  const shift = (at: number) => daysBefore(at, daysIn[period]);
  const before = sum(rows.filter(({ at }) => at >= shift(from) && at <= shift(now)).map((row) => amountOf(row, measure)));
  if (before === 0) return null;
  return sum(rowsIn(rows, period, now).map((row) => amountOf(row, measure))) / before - 1;
}

export function partsOf(rows: UsageRow[], split: Split, measure: Measure): Part[] {
  if (split === "token") return tokenParts(measure);
  const totals = new Map<string, number>();
  for (const row of rows) totals.set(row[split], (totals.get(row[split]) ?? 0) + amountOf(row, measure));
  const names = split === "agent" ? [...totals.keys()].sort() : [...totals].sort((left, right) => right[1] - left[1]).map(([name]) => name);
  if (names.length <= MAX_PARTS) return names.map((id) => ({ id, label: id }));
  return [...names.slice(0, MAX_PARTS - 1).map((id) => ({ id, label: id })), { id: REST, label: t("otherCount", { count: names.length - MAX_PARTS + 1 }) }];
}

function valuesOf(rows: UsageRow[], parts: Part[], split: Split, measure: Measure): number[] {
  if (split === "token") return parts.map(({ id }) => tokenAmount(rows, id));
  const known = new Set(parts.map(({ id }) => id));
  return parts.map(({ id }) => sum(rows.filter((row) => (known.has(row[split]) ? row[split] === id : id === REST)).map((row) => amountOf(row, measure))));
}

const two = (value: number) => String(value).padStart(2, "0");

export function dayText(at: number): string {
  const date = new Date(at);
  return `${two(date.getDate())}/${two(date.getMonth() + 1)}`;
}

export function bucketsOf(rows: UsageRow[], period: Period, parts: Part[], split: Split, measure: Measure, now: number): Bucket[] {
  const first = periodStart(period, now);
  const isHourly = period === "today";
  const starts = Array.from({ length: isHourly ? 24 : daysIn[period] }, (_, index) => (isHourly ? new Date(first).setHours(index) : daysBefore(first, -index)));
  const totalBetween = (from: number, to: number) => sum(rows.filter(({ at }) => at >= from && at < to).map((row) => amountOf(row, measure)));
  return starts.map((start, index) => {
    const end = starts[index + 1] ?? (isHourly ? start + HOUR : daysBefore(start, -1));
    const values = valuesOf(rows.filter(({ at }) => at >= start && at < end && at <= now), parts, split, measure);
    const date = new Date(start);
    const day = dayText(start);
    return {
      start,
      label: isHourly ? two(date.getHours()) : day,
      name: isHourly ? `${two(date.getHours())}:00` : day,
      values,
      total: sum(values),
      before: isHourly ? totalBetween(daysBefore(start, 1), daysBefore(end, 1)) : null,
      isAhead: start > now,
    };
  });
}

export interface Group {
  id: string;
  rows: UsageRow[];
  total: number;
  last: number;
}

export function groupBy(rows: UsageRow[], keyOf: (row: UsageRow) => string, measure: Measure): Group[] {
  const groups = new Map<string, UsageRow[]>();
  for (const row of rows) groups.set(keyOf(row), [...(groups.get(keyOf(row)) ?? []), row]);
  return [...groups]
    .map(([id, own]) => ({ id, rows: own, total: sum(own.map((row) => amountOf(row, measure))), last: Math.max(...own.map(({ at }) => at)) }))
    .sort((left, right) => right.total - left.total);
}

export const placeOf = ({ repo, branch, folder }: UsageRow) => (repo ? `${repo}\n${branch ?? ""}` : (folder ?? ""));

export function cacheShare(rows: UsageTokens[]): number | null {
  const read = sum(rows.map((row) => row.cache_read));
  const input = read + sum(rows.map((row) => row.fresh + (row.cache_write ?? 0)));
  return input === 0 ? null : read / input;
}

export type QuotaState = "fresh" | "old" | "reset";

export const quotaState = ({ resets_at, seen_at }: UsageQuota, now: number): QuotaState => (resets_at <= now ? "reset" : seen_at > now || now - seen_at > 10 * 60_000 ? "old" : "fresh");

export function compact(value: number): string {
  const steps: [number, string][] = [[1e9, "B"], [1e6, "M"], [1e3, "K"]];
  for (const [index, [size, unit]] of steps.entries()) {
    const digits = value / size < 99.95 ? 1 : 0;
    const shown = Number((value / size).toFixed(digits));
    if (shown < 1) continue;
    if (shown >= 1000 && index > 0) return `1${steps[index - 1]![1]}`;
    return `${shown.toLocaleString(currentLocale(), { maximumFractionDigits: 1 })}${unit}`;
  }
  return Math.round(value).toLocaleString(currentLocale());
}

export function niceStep(most: number, count: number): number {
  const rough = Math.max(most / count, 1);
  const size = 10 ** Math.floor(Math.log10(rough));
  return [1, 2, 2.5, 5, 10].map((factor) => factor * size).find((step) => step >= rough - 1e-9)!;
}

export function dotCounts(values: number[], unit: number): number[] {
  let below = 0;
  let drawn = 0;
  const total = sum(values);
  return values.map((value) => {
    below += value;
    const upTo = below === total && total > 0 ? Math.max(1, Math.round(below / unit)) : Math.round(below / unit);
    const own = upTo - drawn;
    drawn = upTo;
    return own;
  });
}

export const quotaKey = (q: UsageQuota) => JSON.stringify([q.agent, q.scope ?? "default", q.plan ?? null, q.window_minutes]);

export function quotaScopeLabel(quota: UsageQuota, keys: ReadonlySet<string>) {
  const { scope } = quota;
  if (scope === "default") return undefined;
  if (scope === "codex") return "Codex";
  if (scope !== "codex_spark" && scope !== "codex-spark") return scope;
  const alternate = scope === "codex_spark" ? "codex-spark" : "codex_spark";
  const otherKey = quotaKey({ ...quota, scope: alternate });
  return keys.has(otherKey) ? scope : "Spark";
}

export function quotaRemaining(q: UsageQuota, now: number): number | null {
  if (quotaState(q, now) !== "fresh" || !(q.used_percent >= 0 && q.used_percent <= 100)) return null;
  return 100 - q.used_percent;
}
