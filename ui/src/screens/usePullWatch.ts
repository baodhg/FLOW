import { useCallback, useSyncExternalStore } from "react";
import { pollPullRequest, readCommitChecks } from "../core";
import type { Commit, PullRequests } from "../core";
import { createWatches, isUnsettled, readMissingChecks } from "../pullWatch";
import type { Clock, CommitStates, Watched } from "../pullWatch";
import type { LocalChangesState } from "./useLocalChanges";

const clock: Clock = {
  now: Date.now,
  after: (wait, run) => {
    const timer = setTimeout(run, wait);
    return () => clearTimeout(timer);
  },
  isVisible: () => document.visibilityState === "visible",
  onVisible: (run) => {
    const listen = () => document.visibilityState === "visible" && run();
    document.addEventListener("visibilitychange", listen);
    return () => document.removeEventListener("visibilitychange", listen);
  },
};
const pulls = createWatches<PullRequests | null>(clock);
const checks = createWatches<CommitStates>(clock);
const NOTHING: Watched<never> = {};
const stay = () => undefined;
const keyOf = (worktree: string, branch: string) => JSON.stringify([worktree, branch]);

export const keepPull = (worktree: string, found: PullRequests) => pulls.put(keyOf(worktree, found.branch), found);

export const rereadPull = (worktree: string) => pulls.again((key) => (JSON.parse(key) as string[])[0] === worktree);

export function forgetWatched() {
  pulls.reset();
  checks.reset();
}

export function usePullWatch({ worktree, data, branches }: LocalChangesState): Watched<PullRequests | null> {
  const branch = branches?.push_target ? data?.branch : null;
  const head = data?.head ?? null;
  const ahead = data?.ahead ?? 0;
  const key = branch ? keyOf(worktree, branch) : undefined;
  const stamp = JSON.stringify([head, ahead, data?.upstream]);
  const subscribe = useCallback((onChange: () => void) => {
    if (!key) return stay;
    return pulls.watch(key, stamp, () => pollPullRequest(worktree), (found, attempt, asked) => isUnsettled(found, ahead ? null : head, attempt, asked), onChange);
  }, [worktree, key, stamp]);
  const shown = useSyncExternalStore(subscribe, () => (key ? pulls.of(key) : NOTHING), () => NOTHING);
  return shown.value && shown.value.branch !== branch ? NOTHING : shown;
}

export function useCommitChecks({ worktree, data }: LocalChangesState, commits: Commit[]): Watched<CommitStates> {
  const stamp = JSON.stringify([data?.ahead, data?.upstream, commits.map(({ id }) => id)]);
  const subscribe = useCallback((onChange: () => void) => {
    if (commits.length === 0) return stay;
    const read = (known: CommitStates | undefined, attempt: number) => readMissingChecks((chunk) => readCommitChecks(worktree, chunk), commits.map(({ id }) => id), known, attempt);
    return checks.watch(worktree, stamp, read, (states) => [...states.values()].includes("running"), onChange);
  }, [worktree, stamp]);
  return useSyncExternalStore(subscribe, () => checks.of(worktree), () => NOTHING);
}
