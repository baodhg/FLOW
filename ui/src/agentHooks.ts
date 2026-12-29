import { useEffect, useSyncExternalStore } from "react";
import { failureReason, listAgentHooks, setAgentHook } from "./core";
import type { AgentHookStatus } from "./core";

interface Known {
  items?: AgentHookStatus[];
  problem?: string;
}

let known: Known = {};
const watchers = new Set<() => void>();
const watch = (notify: () => void) => {
  watchers.add(notify);
  return () => void watchers.delete(notify);
};
const settle = (answer: Promise<AgentHookStatus[]>) =>
  answer.then((items): Known => ({ items }), (error: unknown): Known => ({ ...known, problem: failureReason(error) })).then((next) => {
    known = next;
    for (const notify of watchers) notify();
  });
const read = () => known;

export const updateAgentHook = (agent: AgentHookStatus["agent"], isInstalled: boolean) => settle(setAgentHook(agent, isInstalled));

export function useAgentHooks({ isWanted = true, checksVersions = false }): Known {
  useEffect(() => {
    if (isWanted) void settle(listAgentHooks(checksVersions));
  }, [isWanted, checksVersions]);
  return useSyncExternalStore(watch, read, read);
}
