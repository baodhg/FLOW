import { readChangesRevision } from "./core.ts";
import type { LocalChanges, WorktreeList } from "./core.ts";
import { watchVisibleDiff } from "./sessionDiff.ts";

type Start = (worktree: string, receive: (revision: string) => void) => () => void;

export function shareWatch(start: Start) {
  const open = new Map<string, { listeners: Set<() => void>; stop: () => void }>();
  const begin = (worktree: string) => {
    const listeners = new Set<() => void>();
    let last: string | undefined;
    const stop = start(worktree, (revision) => {
      const isChanged = last !== undefined && last !== revision;
      last = revision;
      if (isChanged) listeners.forEach((listener) => listener());
    });
    const watch = { listeners, stop };
    open.set(worktree, watch);
    return watch;
  };
  return (worktree: string, listener: () => void) => {
    const watch = open.get(worktree) ?? begin(worktree);
    watch.listeners.add(listener);
    return () => {
      watch.listeners.delete(listener);
      if (watch.listeners.size > 0 || open.get(worktree) !== watch) return;
      watch.stop();
      open.delete(worktree);
    };
  };
}

export const watchChanges = shareWatch((worktree, receive) => watchVisibleDiff(() => !document.hidden, () => readChangesRevision(worktree), receive, () => receive("unreadable")));

const UNSETTLED_REST = 2000;

export function rereadUnsettled({ data, isBusy }: { data?: Pick<LocalChanges, "is_settled">; isBusy: boolean }, isVisible: () => boolean, reload: () => void): (() => void) | undefined {
  if (!data || data.is_settled || isBusy) return undefined;
  const timer = setInterval(() => isVisible() && reload(), UNSETTLED_REST);
  return () => clearInterval(timer);
}

const SHORTEST_REST = 3000;
const REST_PER_READ = 20;

export const restAfter = (spent: number): number => Math.max(SHORTEST_REST, spent * REST_PER_READ);

export const isListStale = (found: WorktreeList, { data, isBusy }: { data?: WorktreeList; isBusy: boolean }): boolean => !isBusy && JSON.stringify(found) !== JSON.stringify(data);
