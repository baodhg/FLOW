import { useEffect, useRef, useState } from "react";
import { readModelState, readResourceApps, readResources, toFailure } from "../core";
import type { AppList, Failure, Metric, Resources, Span } from "../core";
import { nextCheck } from "../modelState";
import type { ModelState } from "../modelState";

const APPS_INTERVAL = 5000;
const FIRST_RATE_INTERVAL = 1500;

export interface Answer<T> {
  data?: T;
  failure?: Failure;
}

function usePolling<T>(read: () => Promise<T>, nextDelay: (data?: T) => number, key: string): Answer<T> {
  const [state, setState] = useState<Answer<T> & { key: string }>({ key });
  useEffect(() => {
    let timer = 0;
    let isActive = true;
    const poll = async () => {
      let data: T | undefined;
      try {
        data = await read();
        if (isActive) setState({ key, data });
      } catch (reason) {
        if (isActive) setState({ key, failure: toFailure(reason) });
      }
      if (isActive) timer = window.setTimeout(() => void poll(), nextDelay(data));
    };
    void poll();
    return () => {
      isActive = false;
      clearTimeout(timer);
    };
  }, [key]);
  return state.key === key ? state : {};
}

export function useResources(span: Span): Answer<Resources> {
  const answer = usePolling<Resources>(() => readResources(span), (data) => (data?.samples.length ? data.interval_seconds : 0.5) * 1000, span);
  const shown = useRef<Answer<Resources>>({});
  if (answer.data || answer.failure) shown.current = answer;
  return shown.current;
}

export const useResourceApps = (metric: Metric) =>
  usePolling<AppList>(() => readResourceApps(metric), (data) => (data?.measuring ? FIRST_RATE_INTERVAL : APPS_INTERVAL), metric);

export const useModelState = (server: string) => usePolling<ModelState>(() => readModelState(server), nextCheck, server);
