import { useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { REST, amountOf, bucketsOf, cacheShare, changeFromBefore, compact, dotCounts, groupBy, niceStep, partsOf, placeOf, quotaKey, quotaScopeLabel, quotaRemaining, quotaState, rowsIn, tokenAmount } from "../agentUsage";
import type { Bucket, Group, Measure, Part, Period, Split, UsageQuota, UsageReport, UsageRow } from "../agentUsage";
import { readAgentUsage, setUsageSource, toFailure } from "../core";
import type { Failure } from "../core";
import { count, exactTime, percent, shortAge } from "../format";
import { AgentBrandIcon, Button, ClockIcon, ColumnsChartIcon, DotsChartIcon, FlowMark, IconButton, RefreshIcon, RollingNumber, SegmentedControl, SourceIcon, StatusIcon, Switch, UsageChart, WavesChartIcon, WorktreeIcon, toneOf } from "../kit";
import type { UsageShape } from "../kit";
import { skipLabel } from "../pastSessions";
import { FailureNotice } from "./FailureNotice";
import { currentLocale, labels, t } from "../language";

const PERIODS: { value: Period; label: string }[] = [
  { value: "today", get label() { return t("today"); } },
  { value: "week", get label() { return t("n7Days"); } },
  { value: "month", get label() { return t("n30Days"); } },
];
const BEFORE: Record<Period, string> = labels({ today: "sameTimeYesterday", week: "previous7Days", month: "previous30Days" });
const SHAPES: { value: UsageShape; label: string; icon: ReactNode }[] = [
  { value: "dots", get label() { return t("dots"); }, icon: <DotsChartIcon /> },
  { value: "columns", get label() { return t("bars"); }, icon: <ColumnsChartIcon /> },
  { value: "waves", get label() { return t("line"); }, icon: <WavesChartIcon /> },
];
const SPLITS: { value: Split; label: string }[] = [
  { value: "agent", label: "Agent" },
  { value: "token", get label() { return t("tokenType"); } },
  { value: "model", label: "Model" },
];
const MEASURES: { value: Measure; label: string }[] = [
  { value: "work", get label() { return t("newTokens"); } },
  { value: "all", get label() { return t("includingCacheReads"); } },
];
const WINDOWS: Record<number, string> = labels({ 300: "n5Hours", 10_080: "week" });
const MINUTE = 60_000;
const FIRST_ROWS = 8;

const share = (value: number, total: number) => (total === 0 ? "0%" : `${percent((value / total) * 100).value}%`);

function untilText(at: number, now: number): string {
  const minutes = Math.max(0, Math.round((at - now) / MINUTE));
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours}h${minutes % 60 ? ` ${minutes % 60}m` : ""}` : `${Math.floor(hours / 24)}d ${hours % 24}h`;
}

interface View {
  rows: UsageRow[];
  all: UsageRow[];
  period: Period;
  measure: Measure;
  split: Split;
  parts: Part[];
  buckets: Bucket[];
  total: number;
  now: number;
  shape: UsageShape;
  onShape: (shape: UsageShape) => void;
  onSplit: (split: Split) => void;
}

export function AgentUsage({ children }: { children: ReactNode }) {
  const [report, setReport] = useState<UsageReport>();
  const [failure, setFailure] = useState<Failure>();
  const [isReading, setReading] = useState(false);
  const [period, setPeriod] = useState<Period>("today");
  const [measure, setMeasure] = useState<Measure>("work");
  const [split, setSplit] = useState<Split>("agent");
  const [shape, setShape] = useState<UsageShape>("columns");
  const [showsSources, setShowsSources] = useState(false);

  const run = async (request: () => Promise<UsageReport>) => {
    setReading(true);
    try {
      setReport(await request());
      setFailure(undefined);
    } catch (reason) {
      setFailure(toFailure(reason));
    } finally {
      setReading(false);
    }
  };
  useEffect(() => void run(readAgentUsage), []);

  const view = useMemo((): View | undefined => {
    if (!report) return undefined;
    const now = report.read_at;
    const rows = rowsIn(report.rows, period, now);
    const parts = partsOf(rows, split, measure);
    return {
      rows,
      all: report.rows,
      period,
      measure,
      split,
      parts,
      buckets: bucketsOf(report.rows, period, parts, split, measure, now),
      total: rows.reduce((sum, row) => sum + amountOf(row, measure), 0),
      now,
      shape,
      onShape: setShape,
      onSplit: setSplit,
    };
  }, [report, period, measure, split, shape]);

  if (failure && !report) return <FailureNotice title={t("cannotReadAgentLogs")} failure={failure} />;
  if (!report || !view) {
    return (
      <p className="fl-card au-reading" role="status">
        <StatusIcon state="current" />
        {t("readingAgentLogs")}
      </p>
    );
  }
  const isOff = report.sources.every((source) => !source.enabled);

  return (
    <section className="au" aria-label={t("agentUsage")} aria-busy={isReading}>
      <div className="au-filters">
        <SegmentedControl label={t("timeRange")} options={PERIODS} value={period} onChange={setPeriod} />
        <SegmentedControl label={t("tokensCounted")} options={MEASURES} value={measure} onChange={setMeasure} />
        <span className="au-filters-end">
          <Button icon={<SourceIcon />} aria-expanded={showsSources} onClick={() => setShowsSources(!showsSources)}>
            {t("source")}
          </Button>
          <IconButton label={t("reloadLastReadTime", { time: exactTime(report.read_at) })} disabled={isReading} onClick={() => void run(readAgentUsage)}>
            <RefreshIcon />
          </IconButton>
        </span>
      </div>
      {failure && <FailureNotice title={t("cannotReloadAgentLogs")} failure={failure} />}
      {(showsSources || isOff) && <Sources report={report} onChange={(agent, enabled) => void run(() => setUsageSource(agent, enabled))} />}
      {isOff ? (
        <div className="fl-card au-empty">
          <FlowMark size="large" />
          {children}
        </div>
      ) : (
        <UsageBody view={view} quotas={<Quotas report={report} />} />
      )}
    </section>
  );
}

function UsageBody({ view, quotas }: { view: View; quotas: ReactNode }) {
  return (
    <>
      <article className="fl-card au-hero">
        <div className="au-figures">
          <Total view={view} />
          <Facts view={view} />
        </div>
        <ChartArea view={view} />
      </article>
      <div className="au-pair">
        <Places view={view} />
        {quotas}
      </div>
      <Sessions view={view} />
    </>
  );
}

function Total({ view }: { view: View }) {
  return (
    <div>
      <h2 className="au-title">{t("tokens")} {PERIODS.find(({ value }) => value === view.period)!.label.toLocaleLowerCase(currentLocale())}</h2>
      <p className="au-total" data-tip={count(view.total)}>
        <RollingNumber value={compact(view.total)} />
      </p>
      <Change rows={view.all} view={view} />
    </div>
  );
}

function Change({ rows, view }: { rows: UsageRow[]; view: View }) {
  const change = changeFromBefore(rows, view.period, view.measure, view.now);
  if (change === null) return null;
  return (
    <span className="au-change">
      <b>{`${change < 0 ? "↓" : "↑"} ${percent(Math.abs(change) * 100).value}%`}</b>
      <small>{BEFORE[view.period]}</small>
    </span>
  );
}

function Facts({ view }: { view: View }) {
  const cached = cacheShare(view.rows);
  const facts = [
    [t("output"), compact(tokenAmount(view.rows, "output"))],
    [t("inputFromCache"), cached === null ? "–" : `${percent(cached * 100, 1).value}%`],
    [t("sessions"), count(new Set(view.rows.map((row) => row.session)).size)],
  ];
  return (
    <dl className="au-facts">
      {facts.map(([label, value]) => (
        <div key={label}>
          <dt>{label}</dt>
          <dd>
            <RollingNumber value={value!} />
          </dd>
        </div>
      ))}
    </dl>
  );
}

function ChartArea({ view }: { view: View }) {
  const isToday = view.period === "today";
  const clock = new Date(view.now);
  const now = isToday ? { at: clock.getHours() + clock.getMinutes() / 60, label: clock.toLocaleTimeString(currentLocale(), { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }) } : undefined;
  return (
    <div className="au-chart">
      <div className="au-chart-head">
        <SegmentedControl label={t("groupBy")} options={SPLITS} value={view.split} onChange={view.onSplit} />
        <SegmentedControl label={t("chartType")} options={SHAPES} value={view.shape} onChange={view.onShape} iconsOnly />
      </div>
      <UsageChart label={t("tokensOverTime")} shape={view.shape} slots={view.buckets} parts={view.parts} now={now} format={compact} step={niceStep} dots={dotCounts} beforeLabel={t("yesterday")} totalLabel={t("total")} />
      <ul className="au-legend">
        {view.parts.map((part, index) => (
          <li key={part.id}>
            <i data-tone={toneOf(index, view.parts.length)} />
            {part.label}
          </li>
        ))}
        {isToday && (
          <li>
            <i data-tone="before" />
            {t("yesterday")}
          </li>
        )}
      </ul>
    </div>
  );
}

function Ticks({ view, rows, label }: { view: View; rows: UsageRow[]; label: string }) {
  const buckets = bucketsOf(rows, view.period, [{ id: REST, label }], "agent", view.measure, view.now);
  const most = Math.max(1, ...buckets.map(({ total }) => total));
  return (
    <span className="au-ticks" role="img" aria-label={label}>
      {buckets.map((bucket) => {
        const level = bucket.total / most;
        return (
          <i key={bucket.start} data-ahead={bucket.isAhead || undefined} data-tip={bucket.isAhead ? undefined : `${bucket.name}  ${compact(bucket.total)}`}>
            <u style={{ opacity: level === 0 ? 0 : 0.22 + level * 0.78 }} />
          </i>
        );
      })}
    </span>
  );
}

function useFirstRows(groups: Group[], period: Period) {
  const [openPeriod, setOpenPeriod] = useState<Period>();
  const isOpen = openPeriod === period;
  const hidden = isOpen ? 0 : Math.max(0, groups.length - FIRST_ROWS);
  return {
    shown: isOpen ? groups : groups.slice(0, FIRST_ROWS),
    more: hidden > 0 && (
      <button type="button" className="au-more" onClick={() => setOpenPeriod(period)}>
        {t("countMore", { count: count(hidden) })}
      </button>
    ),
  };
}

function PlaceName({ id }: { id: string }) {
  const [repo, branch] = id.split("\n");
  if (branch === undefined) {
    return (
      <span className="au-place" data-tip={t("folderIsNotInAnOpen")}>
        {repo && <b>{repo}</b>}
        {repo ? <small>{t("unassigned")}</small> : <b>{t("unassigned")}</b>}
      </span>
    );
  }
  return (
    <span className="au-place">
      <b data-tip-overflow="">{branch}</b>
      <small>{repo}</small>
    </span>
  );
}

function Places({ view }: { view: View }) {
  const groups = groupBy(view.rows, placeOf, view.measure);
  const { shown, more } = useFirstRows(groups, view.period);
  return (
    <article className="fl-card au-list">
      <header>
        <h2>{t("worktrees")}</h2>
        <span className="fl-count">{groups.length}</span>
      </header>
      <ul>
        {shown.map((group) => (
          <li key={group.id}>
            <WorktreeIcon />
            <PlaceName id={group.id} />
            <Ticks view={view} rows={group.rows} label={t("nameOverTime", { name: group.id.replace("\n", " ") || t("unassigned") })} />
            <span className="au-amount">
              <b>{compact(group.total)}</b>
              <small>{share(group.total, view.total)}</small>
            </span>
          </li>
        ))}
      </ul>
      {more}
    </article>
  );
}

function Quotas({ report }: { report: UsageReport }) {
  const [clock, setClock] = useState(Date.now);
  useEffect(() => {
    if (!report.quotas.length) return;
    const timer = window.setInterval(() => setClock(Date.now()), 15000);
    return () => window.clearInterval(timer);
  }, [report.quotas]);
  const agents = report.sources.filter((source) => source.enabled);
  return (
    <article className="fl-card au-list au-quotas">
      <header>
        <h2>{t("limits")}</h2>
      </header>
      {agents.map((source) => (
        <section key={source.agent}>
          <h3>
            <AgentBrandIcon family={source.agent} />
            {source.agent}
          </h3>
          <QuotaList quotas={report.quotas.filter((quota) => quota.agent === source.agent)} agent={source.agent} now={Math.max(report.read_at, clock)} />
        </section>
      ))}
    </article>
  );
}

function QuotaList({ quotas, agent, now }: { quotas: UsageQuota[]; agent: string; now: number }) {
  if (quotas.length === 0) return <p className="fl-note" data-tip={t("agentLogsDoNotRecordLimits", { agent })}>{t("noLimitsInTheLogs")}</p>;
  const keys = new Set(quotas.map(quotaKey));
  return (
    <div className="au-quota-list">
      {quotas.map((quota) => {
        const state = quotaState(quota, now);
        const duration = WINDOWS[quota.window_minutes] ?? untilText(now + quota.window_minutes * MINUTE, now);
        const scope = quotaScopeLabel(quota, keys);
        const plan = quota.plan && quota.plan.charAt(0).toUpperCase() + quota.plan.slice(1);
        const label = [duration, scope, plan].filter(Boolean).join(" · ");
        const remaining = quotaRemaining(quota, now);
        return (
          <div key={quotaKey(quota)} className="au-quota" data-state={state}>
            <span>{label}</span>
            <b data-tip={remaining === null ? undefined : t("percentLeftWhenCaptured", { percent: Number(remaining.toFixed(2)) })}>{state === "reset" ? "–" : `${quota.used_percent}%`}</b>
            <span className="au-gauge" role={state === "reset" ? undefined : "meter"} aria-label={`${agent} ${label}`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={state === "reset" ? undefined : quota.used_percent}>
              {Array.from({ length: 40 }, (_, index) => (
                <i key={index} data-on={(state !== "reset" && index < Math.round(quota.used_percent * 0.4)) || undefined} />
              ))}
            </span>
            <small data-tip={exactTime(quota.resets_at)}>{state === "reset" ? t("reset") : t("resetsInTime", { time: untilText(quota.resets_at, now) })}</small>
            <small data-tip={exactTime(quota.seen_at)}>
              <ClockIcon />
              {state === "fresh" ? shortAge(quota.seen_at, now) : t("ageOld", { age: shortAge(quota.seen_at, now) })}
            </small>
          </div>
        );
      })}
    </div>
  );
}

function Sessions({ view }: { view: View }) {
  const groups = groupBy(view.rows, (row) => row.session, view.measure);
  const most = groups[0]?.total ?? 1;
  const { shown, more } = useFirstRows(groups, view.period);
  return (
    <article className="fl-card au-list">
      <header>
        <h2>{t("sessions")}</h2>
        <span className="fl-count">{groups.length}</span>
      </header>
      <div className="au-scroll">
        <table>
          <thead>
            <tr>
              <th scope="col">Agent</th>
              <th scope="col">Worktree</th>
              <th scope="col">Model</th>
              <th scope="col">{t("tokens")}</th>
              <th scope="col">{t("output")}</th>
              <th scope="col">Cache</th>
              <th scope="col">{t("last")}</th>
            </tr>
          </thead>
          <tbody>{shown.map((group) => <SessionRow key={group.id} group={group} most={most} now={view.now} />)}</tbody>
        </table>
      </div>
      {more}
    </article>
  );
}

function SessionRow({ group, most, now }: { group: Group; most: number; now: number }) {
  const first = group.rows[0]!;
  const cached = cacheShare(group.rows);
  return (
    <tr>
      <td>
        <span className="au-agent-name">
          <AgentBrandIcon family={first.agent} />
          {first.agent}
        </span>
      </td>
      <td><PlaceName id={placeOf(first)} /></td>
      <td><code>{first.model}</code></td>
      <td>
        <span className="au-bar">
          <i style={{ width: `${(group.total / most) * 100}%` }} />
        </span>
        <b>{compact(group.total)}</b>
      </td>
      <td>{compact(tokenAmount(group.rows, "output"))}</td>
      <td>{cached === null ? "–" : `${percent(cached * 100).value}%`}</td>
      <td data-tip={exactTime(group.last)}>{shortAge(group.last, now)}</td>
    </tr>
  );
}

function Sources({ report, onChange }: { report: UsageReport; onChange: (agent: string, enabled: boolean) => void }) {
  return (
    <article className="fl-card au-list au-sources">
      <header>
        <h2>{t("logSources")}</h2>
      </header>
      <ul>
        {report.sources.map((source) => (
          <li key={source.agent}>
            <AgentBrandIcon family={source.agent} />
            <span className="au-place">
              <b id={`usage-source-${source.agent}`}>{source.agent}</b>
              <code data-tip-overflow="">{source.path}</code>
            </span>
            {source.enabled && (
              <span className="au-source-counts">
                <span>{t("files")} <b>{count(source.files)}</b></span>
                {source.duplicates > 0 && <span data-tip={t("sameFileInSeveralFoldersCounted")}>{t("duplicates")} <b>{count(source.duplicates)}</b></span>}
                {source.older_files > 0 && <span data-tip={t("noActivityFor60DaysNot")}>{t("olderThan60Days")} <b>{count(source.older_files)}</b></span>}
                {source.skipped.length > 0 && <span data-tip={source.skipped.map(({ path, reason }) => `${path}: ${skipLabel(reason)}`).join("\n")}>{t("skipped")} <b>{count(source.skipped.length)}</b></span>}
                {source.unread_lines > 0 && <span>{t("unreadableLines")} <b>{count(source.unread_lines)}</b></span>}
              </span>
            )}
            <Switch labelledBy={`usage-source-${source.agent}`} checked={source.enabled} onChange={(enabled) => onChange(source.agent, enabled)} />
          </li>
        ))}
      </ul>
    </article>
  );
}
