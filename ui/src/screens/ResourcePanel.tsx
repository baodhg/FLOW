import { useEffect, useState } from "react";
import { closeResources } from "../core";
import type { Metric } from "../core";
import { MetricTabs } from "../kit/MetricTabs";
import type { MetricTab } from "../kit/MetricTabs";
import { useTheme } from "../theme";
import { FailureNotice } from "./FailureNotice";
import { ResourceDetails, SLOTS, metricTabs } from "./ResourceDetails";
import { useResources } from "./useResources";

const LOOK = new URLSearchParams(location.search);
const PANEL_ID = "resource-details";

const isMetric = (value: string): value is Metric => value === "cpu" || value === "memory" || value === "network";
const requestedMetric = () => {
  const requested = location.hash.slice(1);
  return isMetric(requested) ? requested : undefined;
};

export function ResourcePanel() {
  const theme = useTheme(LOOK.get("theme"));
  const [metric, setMetric] = useState<Metric>(() => requestedMetric() ?? "cpu");
  const { data, failure } = useResources("two_minutes");

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") void closeResources();
    };
    const onRequest = () => {
      const requested = requestedMetric();
      if (!requested) return;
      setMetric(requested);
      history.replaceState(null, "", location.pathname + location.search);
    };
    onRequest();
    window.addEventListener("keydown", onKey);
    window.addEventListener("hashchange", onRequest);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("hashchange", onRequest);
    };
  }, []);

  const tabs = metricTabs({ samples: data?.samples ?? [] }).filter((tab): tab is MetricTab<Metric> => isMetric(tab.id));

  return (
    <main className="fl-root resources resources-page" data-theme={theme} data-motion={LOOK.get("motion") === "reduce" ? "reduce" : undefined}>
      <MetricTabs label="Chỉ số" tabs={tabs} value={metric} panelId={PANEL_ID} onChange={setMetric} />
      <section id={PANEL_ID} role="tabpanel" aria-label={tabs.find((tab) => tab.id === metric)?.label}>
        {failure ? <FailureNotice title="Chưa đọc được số đo" failure={failure} /> : data?.samples.length ? <ResourceDetails key={metric} metric={metric} data={{ ...data, samples: data.samples.slice(-SLOTS) }} /> : <p className="fl-note">Đang đo…</p>}
      </section>
    </main>
  );
}
