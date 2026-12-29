import { readChangesRevision } from "./core.ts";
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
