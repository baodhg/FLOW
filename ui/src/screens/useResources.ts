import { useEffect, useRef, useState } from "react";
import { readConnection, readModelState, readResourceApps, readResourceDevice, readResources, toFailure } from "../core";
import type { AppList, Connection, Failure, Metric, ResourceDevice, Resources, Span } from "../core";
import { nextCheck } from "../modelState";
import type { ModelState } from "../modelState";
import { pageClock, pollWhileVisible } from "../polling";

const APPS_INTERVAL = 5000;
const FIRST_RATE_INTERVAL = 1500;

export interface Answer<T> {
  data?: T;
  failure?: Failure;
}

export function usePolling<T>(read: () => Promise<T>, nextDelay: (data?: T) => number, key: string): Answer<T> {
  const [state, setState] = useState<Answer<T> & { key: string }>({ key });
  useEffect(() => pollWhileVisible({
    clock: pageClock,
    read,
    receive: (data) => setState({ key, data }),
    fail: (reason) => setState({ key, failure: toFailure(reason) }),
    nextDelay,
  }), [key]);
  return state.key === key ? state : {};
}

export function useResources(span: Span): Answer<Resources> {
  const answer = usePolling<Resources>(() => readResources(span), (data) => (data?.samples.length ? data.refresh_seconds : 0.5) * 1000, span);
  const shown = useRef<Answer<Resources>>({});
  if (answer.data || answer.failure) shown.current = answer;
  return shown.current;
}

export const useResourceApps = (metric: Metric) =>
  usePolling<AppList>(() => readResourceApps(metric), (data) => (data?.measuring ? FIRST_RATE_INTERVAL : APPS_INTERVAL), metric);

export const useResourceDevice = (metric: Metric) => usePolling<ResourceDevice>(() => readResourceDevice(metric), () => APPS_INTERVAL, metric);

export const useConnection = () => usePolling<Connection>(readConnection, () => APPS_INTERVAL, "connection");

export const useModelState = (server: string) => usePolling<ModelState>(() => readModelState(server), nextCheck, server);
