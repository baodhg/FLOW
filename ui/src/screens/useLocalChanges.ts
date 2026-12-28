import { useCallback, useMemo, useState } from "react";
import { commitChanges, discardChanges, failureReason, readChanges, stageChanges, undoDiscard, unstageChanges } from "../core";
import type { ChangePick, LocalChanges } from "../core";
import { entriesOf } from "../localChanges";
import type { ChangeEntry } from "../localChanges";
import { useAnswer } from "./useReview";

export interface Discard {
  id: number;
  paths: string[];
}

interface Remembered {
  message: string;
  discards: Discard[];
}

const remembered = new Map<string, Remembered>();
const NOTHING: Remembered = { message: "", discards: [] };

export interface LocalChangesState {
  worktree: string;
  data?: LocalChanges;
  entries: ChangeEntry[];
  problem?: string;
  isBusy: boolean;
  message: string;
  onMessage: (message: string) => void;
  discard?: Discard;
  reload: () => void;
  stage: (picks: ChangePick[]) => Promise<boolean>;
  unstage: (picks: ChangePick[]) => Promise<boolean>;
  discardPicks: (picks: ChangePick[]) => Promise<boolean>;
  undo: () => Promise<boolean>;
  commit: () => Promise<boolean>;
}

export function useLocalChanges(worktree: string, place: string, version: unknown, onWritten?: () => void): LocalChangesState {
  const ask = useCallback(() => readChanges(worktree), [worktree, version]);
  const { data, failure, isBusy: isReading, reload } = useAnswer(ask);
  const [shown, setShown] = useState<{ worktree: string; data: LocalChanges }>();
  const [refused, setRefused] = useState<string>();
  const [isWriting, setWriting] = useState(false);
  const [, setTurn] = useState(0);
  if (data && shown?.data !== data) setShown({ worktree, data });
  const latest = data ?? (shown?.worktree === worktree && !failure ? shown.data : undefined);
  const entries = useMemo(() => (latest ? [...entriesOf("staged", latest.staged), ...entriesOf("unstaged", latest.unstaged)] : []), [latest]);
  const memory = remembered.get(place) ?? NOTHING;
  const remember = (change: Partial<Remembered>) => {
    remembered.set(place, { ...(remembered.get(place) ?? NOTHING), ...change });
    setTurn((turn) => turn + 1);
  };
  const write = async (action: () => Promise<unknown>) => {
    if (isWriting) return false;
    setWriting(true);
    setRefused(undefined);
    try {
      await action();
      return true;
    } catch (error) {
      setRefused(failureReason(error));
      return false;
    } finally {
      setWriting(false);
      reload();
      onWritten?.();
    }
  };
  return {
    worktree,
    data: latest,
    entries,
    problem: refused ?? (failure && failureReason(failure)),
    isBusy: isReading || isWriting,
    message: memory.message,
    onMessage: (message) => remember({ message }),
    discard: memory.discards.at(-1),
    reload,
    stage: (picks) => write(() => stageChanges(worktree, picks)),
    unstage: (picks) => write(() => unstageChanges(worktree, picks)),
    discardPicks: (picks) => write(async () => {
      const id = await discardChanges(worktree, picks);
      remember({ discards: [...memory.discards, { id, paths: picks.map(({ path }) => path) }] });
    }),
    undo: () => write(async () => {
      const last = memory.discards.at(-1);
      if (!last) return;
      await undoDiscard(worktree, last.id);
      remember({ discards: memory.discards.slice(0, -1) });
    }),
    commit: () => write(async () => {
      if (!latest?.staged_revision) return;
      await commitChanges(worktree, memory.message, latest.branch, latest.staged_revision);
      remember({ message: "" });
    }),
  };
}
