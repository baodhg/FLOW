import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { isListStale, restAfter } from "../changeWatch";
import { listWorktrees, readDiff, toFailure } from "../core";
import type { CompareMode, Failure, LabeledDiff, Success, WorktreeList } from "../core";
import { watchVisibleDiff } from "../sessionDiff";

export interface Answer<T> {
  data?: T;
  failure?: Failure;
  isBusy: boolean;
  reload: () => void;
}

export function useAnswer<T>(ask: (() => Promise<Success<T>>) | undefined): Answer<T> {
  const [state, setState] = useState<{ ask?: unknown; data?: T; failure?: Failure }>({});
  const [turn, setTurn] = useState(0);
  const [isBusy, setBusy] = useState(false);
  useEffect(() => {
    if (!ask) return;
    let isCurrent = true;
    setBusy(true);
    ask()
      .then(
        (answer) => ({ ask, data: answer.data }),
        (reason: unknown) => ({ ask, failure: toFailure(reason) }),
      )
      .then((next) => {
        if (!isCurrent) return;
        setState(next);
        setBusy(false);
      });
    return () => {
      isCurrent = false;
    };
  }, [ask, turn]);
  const reload = useCallback(() => setTurn((value) => value + 1), []);
  const known = state.ask === ask ? state : {};
  return useMemo(() => ({ data: known.data, failure: known.failure, isBusy, reload }), [known.data, known.failure, isBusy, reload]);
}

export function useWorktrees(folder: string | undefined): Answer<WorktreeList> {
  const ask = useCallback(() => listWorktrees(), [folder]);
  const answer = useAnswer(folder === undefined ? undefined : ask);
  const shown = useRef(answer);
  shown.current = answer;
  useEffect(() => {
    if (folder === undefined) return;
    return watchVisibleDiff(
      () => !document.hidden,
      async () => (await listWorktrees()).data,
      (found) => isListStale(found, shown.current) && shown.current.reload(),
      () => shown.current.data && shown.current.reload(),
      restAfter,
    );
  }, [folder]);
  return answer;
}

export function useDiff(worktree: string | undefined, mode: CompareMode, branch: string | undefined, version = ""): Answer<LabeledDiff> {
  const ask = useCallback(() => readDiff(worktree!, mode, branch), [worktree, mode, branch, version]);
  return useAnswer(worktree === undefined ? undefined : ask);
}
