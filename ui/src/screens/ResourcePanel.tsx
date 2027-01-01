import { useEffect, useRef, useState } from "react";
import { closeResources, fitResources } from "../core";
import type { Metric } from "../core";
import { useTheme } from "../theme";
import { FailureNotice } from "./FailureNotice";
import { METRIC_LABELS, ResourceDetails, SLOTS } from "./ResourceDetails";
import { useResources } from "./useResources";
import { t } from "../language";

const LOOK = new URLSearchParams(location.search);

const isMetric = (value: string): value is Metric => value === "cpu" || value === "memory" || value === "disk" || value === "network";
const requestedMetric = () => {
  const requested = location.hash.slice(1);
  return isMetric(requested) ? requested : undefined;
};

export function ResourcePanel() {
  const theme = useTheme(LOOK.get("theme"));
  const [metric, setMetric] = useState<Metric>(() => requestedMetric() ?? "cpu");
  const { data, failure } = useResources("two_minutes");
  const page = useRef<HTMLElement>(null);

  useEffect(() => {
    const element = page.current;
    if (!element) return;
    let asked = 0;
    const observer = new ResizeObserver(() => {
      const height = Math.ceil(element.getBoundingClientRect().height);
      if (height === asked) return;
      asked = height;
      void fitResources(height);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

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

  return (
    <main ref={page} className="fl-root resources resources-page" data-theme={theme} data-motion={LOOK.get("motion") === "reduce" ? "reduce" : undefined}>
      <section aria-label={METRIC_LABELS[metric]}>
        <h2 className="resource-title">{METRIC_LABELS[metric]}</h2>
        {failure ? <FailureNotice title={t("cannotReadMeasurements")} failure={failure} /> : data?.samples.length ? <ResourceDetails key={metric} metric={metric} data={{ ...data, samples: data.samples.slice(-SLOTS) }} /> : <p className="fl-note">{t("measuring")}</p>}
      </section>
    </main>
  );
}
