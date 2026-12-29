import type { CheckState, CommitCheck, PullRequests } from "./core";
import { isUnfinished } from "./pullRequest.ts";

export interface Clock {
  now: () => number;
  after: (wait: number, run: () => void) => () => void;
  isVisible: () => boolean;
  onVisible: (run: () => void) => () => void;
}

export interface Watched<T> {
  value?: T;
  failure?: unknown;
}

type Read<T> = (known: T | undefined, attempt: number) => Promise<T>;
type IsPending<T> = (value: T, attempt: number, asked: number) => boolean;

interface Entry<T> {
  stamp: string;
  read: Read<T>;
  isPending: IsPending<T>;
  shown: Watched<T>;
  listeners: Set<() => void>;
  readAt?: number;
  attempt: number;
  asked: number;
  turn: number;
  isDue: boolean;
  cancel?: () => void;
  leave?: () => void;
}

const WAITS = [30_000, 60_000, 120_000];
const STALE = 120_000;
const MAX_SETTLING = 3;
const MAX_SEARCHING = 3;
const CHUNK = 100;
const NOTHING: Watched<never> = {};

export function createWatches<T>(clock: Clock) {
  const entries = new Map<string, Entry<T>>();
  const show = (entry: Entry<T>, shown: Watched<T>) => {
    entry.shown = shown;
    for (const listener of [...entry.listeners]) listener();
  };
  const plan = (entry: Entry<T>) => {
    entry.cancel?.();
    entry.cancel = undefined;
    const { value, failure } = entry.shown;
    if (entry.listeners.size === 0 || failure !== undefined || value === undefined || !entry.isPending(value, entry.attempt, entry.asked)) return;
    const wait = WAITS[Math.min(entry.attempt, WAITS.length - 1)]!;
    entry.cancel = clock.after(wait, () => {
      if (!clock.isVisible()) return void (entry.isDue = true);
      entry.attempt++;
      entry.asked++;
      void refresh(entry);
    });
  };
  const refresh = async (entry: Entry<T>) => {
    entry.cancel?.();
    entry.cancel = undefined;
    entry.isDue = false;
    entry.readAt = clock.now();
    const turn = ++entry.turn;
    const next = await entry.read(entry.shown.value, entry.attempt).then(
      (value): Watched<T> => ({ value }),
      (failure: unknown): Watched<T> => ({ value: entry.shown.value, failure }),
    );
    if (turn !== entry.turn) return;
    entry.readAt = clock.now();
    show(entry, next);
    plan(entry);
  };
  const isStale = ({ isDue, readAt }: Entry<T>) => isDue || readAt === undefined || clock.now() - readAt >= STALE;
  return {
    of: (key: string): Watched<T> => entries.get(key)?.shown ?? NOTHING,
    watch(key: string, stamp: string, read: Read<T>, isPending: IsPending<T>, onChange: () => void): () => void {
      const entry = entries.get(key) ?? { stamp, read, isPending, shown: NOTHING, listeners: new Set<() => void>(), attempt: 0, asked: 0, turn: 0, isDue: false } as Entry<T>;
      entries.set(key, entry);
      const isNew = entry.stamp !== stamp;
      if (isNew) entry.attempt = entry.asked = 0;
      Object.assign(entry, { stamp, read, isPending });
      const listener = () => onChange();
      entry.listeners.add(listener);
      entry.leave ??= clock.onVisible(() => {
        if (!isStale(entry)) return;
        if (entry.isDue) entry.asked++;
        entry.attempt = 0;
        void refresh(entry);
      });
      if (isNew || isStale(entry)) void refresh(entry);
      else if (!entry.cancel) plan(entry);
      return () => {
        entry.listeners.delete(listener);
        if (entry.listeners.size > 0) return;
        entry.cancel?.();
        entry.cancel = undefined;
        entry.leave?.();
        entry.leave = undefined;
      };
    },
    again(isWanted: (key: string) => boolean) {
      for (const [key, entry] of entries) {
        if (entry.listeners.size === 0 || !isWanted(key)) continue;
        entry.attempt = 0;
        void refresh(entry);
      }
    },
    put(key: string, value: T) {
      const entry = entries.get(key);
      if (!entry) return;
      entry.turn++;
      entry.attempt = 0;
      entry.readAt = clock.now();
      show(entry, { value });
      plan(entry);
    },
    reset() {
      for (const [key, entry] of [...entries]) {
        entry.turn++;
        entry.attempt = entry.asked = 0;
        if (entry.listeners.size === 0) {
          entries.delete(key);
          continue;
        }
        show(entry, NOTHING);
        void refresh(entry);
      }
    },
  };
}

function isAwaitingPull({ branch, default_base, latest }: PullRequests, local: string | null): boolean {
  return !!local && branch !== default_base && latest?.head !== local;
}

export function isUnsettled(found: PullRequests | null, local: string | null, attempt: number, asked: number): boolean {
  if (!found) return false;
  const pull = found.latest;
  if (pull?.state !== "open") return asked < MAX_SEARCHING && isAwaitingPull(found, local);
  if (pull.checks.some(isUnfinished)) return true;
  const isSettling = pull.checks.length === 0 || pull.merge_state === "unknown" || (!!local && local !== pull.head);
  return isSettling && attempt < MAX_SETTLING;
}

export type CommitStates = Map<string, CheckState>;

export async function readMissingChecks(read: (commits: string[]) => Promise<CommitCheck[]>, commits: string[], known: CommitStates | undefined, attempt: number): Promise<CommitStates> {
  const isWanted = (commit: string) => {
    const state = known?.get(commit);
    return state === "running" || (attempt === 0 && state !== "passed");
  };
  const wanted = commits.filter(isWanted);
  const chunks = Array.from({ length: Math.ceil(wanted.length / CHUNK) }, (_, at) => wanted.slice(at * CHUNK, (at + 1) * CHUNK));
  const states: CommitStates = new Map(known);
  for (const chunk of chunks) for (const { commit, state } of await read(chunk)) states.set(commit, state);
  return states;
}
